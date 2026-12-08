use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::command::{
    PersistCallback, PersistCommand, PersistError, PersistErrorKind, PersistOptions,
};
use super::io::{FileIo, RealFs};
use crate::modules::error::{ConflictKind, MosaicError, MosaicResult};
use crate::modules::fs::Blake3Hash;
use crate::modules::paths::ProjectPath;

type Ack = oneshot::Sender<MosaicResult<()>>;

const RETRY_BACKOFF: Duration = Duration::from_millis(50);

enum Control {
    Flush(Ack),
    Shutdown(Ack),
}

struct Pending {
    snapshot: Arc<String>,
    hash: Blake3Hash,
    expected: Option<Blake3Hash>,
    first_seen: Instant,
    last_seen: Instant,
    seq: u64,
}

enum Check {
    Write,
    UpToDate,
    Drift,
}

/// Handle to the background persistence task.
pub struct PersistWorker {
    ctl: mpsc::UnboundedSender<Control>,
    task: Option<JoinHandle<()>>,
}

impl PersistWorker {
    /// Starts the worker. It owns `rx`; see [`PersistCommand`] for semantics.
    pub fn spawn(
        root: PathBuf,
        rx: mpsc::Receiver<PersistCommand>,
        callback: Arc<dyn PersistCallback>,
        opts: PersistOptions,
    ) -> Self {
        Self::spawn_with_io(root, rx, callback, opts, Arc::new(RealFs))
    }

    pub(crate) fn spawn_with_io(
        root: PathBuf,
        rx: mpsc::Receiver<PersistCommand>,
        callback: Arc<dyn PersistCallback>,
        opts: PersistOptions,
        io: Arc<dyn FileIo>,
    ) -> Self {
        let (ctl, ctl_rx) = mpsc::unbounded_channel();
        let state = State {
            root,
            io,
            callback,
            opts,
            pending: HashMap::new(),
            next_seq: 0,
            last_written: HashMap::new(),
            first_error: None,
        };
        let task = tokio::spawn(state.run(rx, ctl_rx));
        Self {
            ctl,
            task: Some(task),
        }
    }

    /// Writes everything queued so far and returns the first error since the
    /// previous flush (or `Ok`).
    pub async fn flush(&self) -> MosaicResult<()> {
        let (tx, rx) = oneshot::channel();
        self.ctl
            .send(Control::Flush(tx))
            .map_err(|_| MosaicError::internal("persist worker is not running"))?;
        rx.await
            .map_err(|_| MosaicError::internal("persist worker stopped during flush"))?
    }

    /// Final flush, then stops the task and waits for it.
    pub async fn shutdown(mut self) -> MosaicResult<()> {
        let (tx, rx) = oneshot::channel();
        let result = match self.ctl.send(Control::Shutdown(tx)) {
            Ok(()) => rx
                .await
                .map_err(|_| MosaicError::internal("persist worker stopped during shutdown"))?,
            Err(_) => Err(MosaicError::internal("persist worker is not running")),
        };
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        result
    }
}

struct State {
    root: PathBuf,
    io: Arc<dyn FileIo>,
    callback: Arc<dyn PersistCallback>,
    opts: PersistOptions,
    pending: HashMap<ProjectPath, Pending>,
    next_seq: u64,
    last_written: HashMap<ProjectPath, Blake3Hash>,
    first_error: Option<MosaicError>,
}

impl State {
    fn due(&self, p: &Pending) -> Instant {
        (p.last_seen + self.opts.debounce).min(p.first_seen + self.opts.max_wait)
    }

    fn next_due(&self) -> Option<Instant> {
        self.pending.values().map(|p| self.due(p)).min()
    }

    async fn blocking<T, F>(&self, f: F) -> MosaicResult<T>
    where
        T: Send + 'static,
        F: FnOnce(Arc<dyn FileIo>) -> T + Send + 'static,
    {
        let io = self.io.clone();
        tokio::task::spawn_blocking(move || f(io))
            .await
            .map_err(|e| MosaicError::internal(format!("blocking task failed: {e}")))
    }

    fn report(&mut self, path: Option<ProjectPath>, kind: PersistErrorKind, err: MosaicError) {
        self.callback.on_error(PersistError {
            path,
            kind,
            message: err.to_string(),
        });
        if self.first_error.is_none() {
            self.first_error = Some(err);
        }
    }

    async fn run(
        mut self,
        mut rx: mpsc::Receiver<PersistCommand>,
        mut ctl: mpsc::UnboundedReceiver<Control>,
    ) {
        let mut rx_open = true;
        loop {
            let sleep = self.next_due();
            tokio::select! {
                biased;
                msg = ctl.recv() => match msg {
                    Some(Control::Flush(ack)) => {
                        let mut acks = vec![ack];
                        self.drain(&mut rx, &mut acks).await;
                        self.process_all().await;
                        self.answer(acks);
                    }
                    Some(Control::Shutdown(ack)) => {
                        let mut acks = vec![ack];
                        self.drain(&mut rx, &mut acks).await;
                        self.process_all().await;
                        self.answer(acks);
                        return;
                    }
                    None => {
                        self.cancel_pending();
                        return;
                    }
                },
                cmd = rx.recv(), if rx_open => match cmd {
                    Some(cmd) => {
                        let mut acks = Vec::new();
                        self.handle(cmd, &mut acks).await;
                        if !acks.is_empty() {
                            self.drain(&mut rx, &mut acks).await;
                            self.process_all().await;
                            self.answer(acks);
                        }
                    }
                    None => {
                        rx_open = false;
                        self.process_all().await;
                    }
                },
                _ = tokio::time::sleep_until(sleep.unwrap_or_else(Instant::now)), if sleep.is_some() => {
                    self.process_due().await;
                }
            }
        }
    }

    fn answer(&mut self, acks: Vec<Ack>) {
        let result = match self.first_error.take() {
            Some(e) => Err(e),
            None => Ok(()),
        };
        for ack in acks {
            let _ = ack.send(result.clone());
        }
    }

    fn cancel_pending(&mut self) {
        let mut paths: Vec<(u64, ProjectPath)> = self
            .pending
            .iter()
            .map(|(p, v)| (v.seq, p.clone()))
            .collect();
        paths.sort();
        for (_, path) in paths {
            self.callback.on_error(PersistError {
                path: Some(path),
                kind: PersistErrorKind::Cancelled,
                message: "persist worker dropped with a write pending".into(),
            });
        }
        self.pending.clear();
    }

    /// Handles everything already queued, in order, without waiting.
    async fn drain(&mut self, rx: &mut mpsc::Receiver<PersistCommand>, acks: &mut Vec<Ack>) {
        while let Ok(cmd) = rx.try_recv() {
            self.handle(cmd, acks).await;
        }
    }

    async fn handle(&mut self, cmd: PersistCommand, acks: &mut Vec<Ack>) {
        match cmd {
            PersistCommand::Write {
                path,
                snapshot,
                content_hash,
                expected_disk_hash,
            } => {
                let now = Instant::now();
                match self.pending.get_mut(&path) {
                    Some(p) => {
                        // Keep the OLDEST expected hash; replace the payload.
                        p.snapshot = snapshot;
                        p.hash = content_hash;
                        p.last_seen = now;
                    }
                    None => {
                        let seq = self.next_seq;
                        self.next_seq += 1;
                        self.pending.insert(
                            path,
                            Pending {
                                snapshot,
                                hash: content_hash,
                                expected: expected_disk_hash,
                                first_seen: now,
                                last_seen: now,
                                seq,
                            },
                        );
                    }
                }
            }
            PersistCommand::WriteNew { path, bytes } => {
                self.process_all().await;
                let abs = path.resolve(&self.root);
                let root = self.root.clone();
                let res = self
                    .blocking(move |io| {
                        io.ensure_within_root(&root, &abs)?;
                        if io.exists(&abs) {
                            return Err(MosaicError::AlreadyExists { path: abs });
                        }
                        io.write_atomic(&abs, &bytes)
                    })
                    .await
                    .and_then(|r| r);
                if let Err(e) = res {
                    self.report(Some(path), PersistErrorKind::OperationFailed, e);
                }
            }
            PersistCommand::CreateDir { path } => {
                self.process_all().await;
                let abs = path.resolve(&self.root);
                let root = self.root.clone();
                let res = self
                    .blocking(move |io| {
                        io.ensure_within_root(&root, &abs)?;
                        io.create_dir(&abs)
                    })
                    .await
                    .and_then(|r| r);
                if let Err(e) = res {
                    self.report(Some(path), PersistErrorKind::OperationFailed, e);
                }
            }
            PersistCommand::Rename { from, to } => {
                self.process_all().await;
                let (fa, ta) = (from.resolve(&self.root), to.resolve(&self.root));
                let root = self.root.clone();
                let res = self
                    .blocking(move |io| {
                        io.ensure_within_root(&root, &fa)?;
                        io.ensure_within_root(&root, &ta)?;
                        io.rename_path(&fa, &ta)
                    })
                    .await
                    .and_then(|r| r);
                match res {
                    Ok(()) => self.rekey_last_written(&from, &to),
                    Err(e) => self.report(Some(from), PersistErrorKind::OperationFailed, e),
                }
            }
            PersistCommand::Delete { path } => {
                // The write is pointless: drop it before the barrier.
                self.pending.retain(|k, _| !k.starts_with(&path));
                self.last_written.retain(|k, _| !k.starts_with(&path));
                self.process_all().await;
                let abs = path.resolve(&self.root);
                let root = self.root.clone();
                let res = self
                    .blocking(move |io| {
                        io.ensure_within_root(&root, &abs)?;
                        io.remove_path(&abs)
                    })
                    .await
                    .and_then(|r| r);
                if let Err(e) = res {
                    self.report(Some(path), PersistErrorKind::OperationFailed, e);
                }
            }
            PersistCommand::Flush { ack } => acks.push(ack),
        }
    }

    fn rekey_last_written(&mut self, from: &ProjectPath, to: &ProjectPath) {
        let moved: Vec<(ProjectPath, Blake3Hash)> = self
            .last_written
            .iter()
            .filter(|(k, _)| k.starts_with(from))
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        for (old, hash) in moved {
            self.last_written.remove(&old);
            if let Some(rest) = old.strip_prefix(from) {
                self.last_written.insert(to.join(&rest), hash);
            }
        }
    }

    async fn process_all(&mut self) {
        let mut items: Vec<(ProjectPath, Pending)> = self.pending.drain().collect();
        items.sort_by_key(|(_, p)| p.seq);
        for (path, p) in items {
            self.run_write(path, p).await;
        }
    }

    async fn process_due(&mut self) {
        let now = Instant::now();
        let mut due: Vec<(u64, ProjectPath)> = self
            .pending
            .iter()
            .filter(|(_, p)| self.due(p) <= now)
            .map(|(k, p)| (p.seq, k.clone()))
            .collect();
        due.sort();
        for (_, path) in due {
            if let Some(p) = self.pending.remove(&path) {
                self.run_write(path, p).await;
            }
        }
    }

    async fn run_write(&mut self, path: ProjectPath, p: Pending) {
        let abs = path.resolve(&self.root);
        let root = self.root.clone();
        let expected = self.last_written.get(&path).copied().or(p.expected);
        let verify = self.opts.verify_on_write;
        let content_hash = p.hash;

        let check = {
            let abs = abs.clone();
            self.blocking(move |io| -> MosaicResult<Check> {
                io.ensure_within_root(&root, &abs)?;
                if !verify || !io.exists(&abs) {
                    return Ok(Check::Write);
                }
                let disk = io.hash_file(&abs)?;
                if disk == content_hash {
                    return Ok(Check::UpToDate);
                }
                match expected {
                    Some(e) if e == disk => Ok(Check::Write),
                    _ => Ok(Check::Drift),
                }
            })
            .await
            .and_then(|r| r)
        };

        match check {
            Err(e) => {
                self.report(Some(path), PersistErrorKind::WriteFailed, e);
                return;
            }
            Ok(Check::Drift) => {
                self.last_written.remove(&path);
                let err = MosaicError::Conflict {
                    path: path.as_path().to_path_buf(),
                    kind: ConflictKind::DirtyVsExternal,
                };
                self.report(Some(path), PersistErrorKind::DriftDetected, err);
                return;
            }
            Ok(Check::UpToDate) => {
                self.last_written.insert(path.clone(), content_hash);
                self.callback.on_saved(path, content_hash);
                return;
            }
            Ok(Check::Write) => {}
        }

        let mut attempt = 0u32;
        loop {
            let (snap, target) = (p.snapshot.clone(), abs.clone());
            let res = self
                .blocking(move |io| io.write_atomic(&target, snap.as_bytes()))
                .await
                .and_then(|r| r);
            match res {
                Ok(()) => {
                    self.last_written.insert(path.clone(), content_hash);
                    self.callback.on_saved(path, content_hash);
                    return;
                }
                Err(e) if attempt >= self.opts.max_retries => {
                    self.report(Some(path), PersistErrorKind::WriteFailed, e);
                    return;
                }
                Err(_) => {
                    attempt += 1;
                    tokio::time::sleep(RETRY_BACKOFF).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use parking_lot::Mutex;

    use super::*;
    use crate::modules::fs::hash_bytes;

    #[derive(Default)]
    struct Rec {
        saved: Mutex<Vec<(ProjectPath, Blake3Hash)>>,
        errors: Mutex<Vec<PersistError>>,
    }
    impl PersistCallback for Rec {
        fn on_saved(&self, path: ProjectPath, hash: Blake3Hash) {
            self.saved.lock().push((path, hash));
        }
        fn on_error(&self, error: PersistError) {
            self.errors.lock().push(error);
        }
    }

    struct TestIo {
        inner: RealFs,
        writes: Mutex<Vec<String>>,
        fail_writes: AtomicUsize,
        attempts: AtomicUsize,
    }
    impl TestIo {
        fn new(fail: usize) -> Arc<Self> {
            Arc::new(Self {
                inner: RealFs,
                writes: Mutex::new(Vec::new()),
                fail_writes: AtomicUsize::new(fail),
                attempts: AtomicUsize::new(0),
            })
        }
    }
    impl FileIo for TestIo {
        fn write_atomic(&self, path: &Path, content: &[u8]) -> MosaicResult<()> {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            if self.fail_writes.load(Ordering::SeqCst) > 0 {
                self.fail_writes.fetch_sub(1, Ordering::SeqCst);
                return Err(MosaicError::internal("injected failure"));
            }
            self.writes.lock().push(path.to_string_lossy().into_owned());
            self.inner.write_atomic(path, content)
        }
        fn hash_file(&self, path: &Path) -> MosaicResult<Blake3Hash> {
            self.inner.hash_file(path)
        }
        fn exists(&self, path: &Path) -> bool {
            self.inner.exists(path)
        }
        fn create_dir(&self, path: &Path) -> MosaicResult<()> {
            self.inner.create_dir(path)
        }
        fn rename_path(&self, from: &Path, to: &Path) -> MosaicResult<()> {
            self.inner.rename_path(from, to)
        }
        fn remove_path(&self, path: &Path) -> MosaicResult<()> {
            // No OS trash in tests.
            if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            }
            .map_err(|e| MosaicError::io_from(Some(path.into()), e))
        }
        fn ensure_within_root(&self, root: &Path, target: &Path) -> MosaicResult<()> {
            self.inner.ensure_within_root(root, target)
        }
    }

    struct Fixture {
        dir: tempfile::TempDir,
        tx: mpsc::Sender<PersistCommand>,
        worker: PersistWorker,
        rec: Arc<Rec>,
        io: Arc<TestIo>,
    }

    fn opts(debounce_ms: u64, max_wait_ms: u64) -> PersistOptions {
        PersistOptions {
            verify_on_write: true,
            max_retries: 2,
            debounce: Duration::from_millis(debounce_ms),
            max_wait: Duration::from_millis(max_wait_ms),
        }
    }

    fn fixture(o: PersistOptions, fail: usize) -> Fixture {
        let dir = tempfile::tempdir().expect("tmp");
        let (tx, rx) = mpsc::channel(64);
        let rec = Arc::new(Rec::default());
        let io = TestIo::new(fail);
        let worker =
            PersistWorker::spawn_with_io(dir.path().to_path_buf(), rx, rec.clone(), o, io.clone());
        Fixture {
            dir,
            tx,
            worker,
            rec,
            io,
        }
    }

    fn p(s: &str) -> ProjectPath {
        ProjectPath::new(s).expect("path")
    }

    fn write(path: &str, content: &str, expected: Option<Blake3Hash>) -> PersistCommand {
        PersistCommand::Write {
            path: p(path),
            snapshot: Arc::new(content.to_string()),
            content_hash: hash_bytes(content.as_bytes()),
            expected_disk_hash: expected,
        }
    }

    #[tokio::test]
    async fn three_writes_one_disk_write_with_latest_content() {
        let f = fixture(opts(50, 500), 0);
        for c in ["one", "two", "three"] {
            f.tx.send(write("a.md", c, None)).await.expect("send");
        }
        f.worker.flush().await.expect("flush");
        assert_eq!(f.io.writes.lock().len(), 1);
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("a.md")).expect("r"),
            "three"
        );
        assert_eq!(f.rec.saved.lock().len(), 1);
    }

    #[tokio::test]
    async fn debounce_delays_and_max_wait_bounds() {
        let f = fixture(opts(200, 500), 0);
        f.tx.send(write("a.md", "x", None)).await.expect("send");
        tokio::time::sleep(Duration::from_millis(40)).await;
        assert!(
            !f.dir.path().join("a.md").exists(),
            "must wait for the debounce"
        );
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(f.dir.path().join("a.md").exists(), "debounce elapsed");

        // Continuous edits cannot postpone past max_wait.
        let f = fixture(opts(300, 500), 0);
        for i in 0..10 {
            f.tx.send(write("b.md", &format!("v{i}"), None))
                .await
                .expect("send");
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
        assert!(
            !f.io.writes.lock().is_empty(),
            "max_wait must force a write"
        );
        f.worker.flush().await.expect("flush");
    }

    #[tokio::test]
    async fn flush_resolves_only_after_completion() {
        let f = fixture(opts(30_000, 60_000), 0);
        f.tx.send(write("a.md", "hello", None)).await.expect("send");
        f.worker.flush().await.expect("flush");
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("a.md")).expect("r"),
            "hello"
        );
    }

    #[tokio::test]
    async fn drift_leaves_file_untouched_and_reports() {
        let f = fixture(opts(10, 50), 0);
        let target = f.dir.path().join("a.md");
        std::fs::write(&target, "A").expect("w");
        let expected = hash_bytes(b"A");
        std::fs::write(&target, "EXTERNAL").expect("w");
        f.tx.send(write("a.md", "MINE", Some(expected)))
            .await
            .expect("send");
        let res = f.worker.flush().await;
        assert!(matches!(res, Err(MosaicError::Conflict { .. })));
        assert_eq!(std::fs::read_to_string(&target).expect("r"), "EXTERNAL");
        let errs = f.rec.errors.lock();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].kind, PersistErrorKind::DriftDetected);
    }

    #[tokio::test]
    async fn existing_file_with_none_expected_is_drift() {
        let f = fixture(opts(10, 50), 0);
        std::fs::write(f.dir.path().join("a.md"), "there").expect("w");
        f.tx.send(write("a.md", "new", None)).await.expect("send");
        assert!(f.worker.flush().await.is_err());
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("a.md")).expect("r"),
            "there"
        );
    }

    #[tokio::test]
    async fn consecutive_writes_do_not_false_positive() {
        let f = fixture(opts(10, 50), 0);
        f.tx.send(write("a.md", "v1", None)).await.expect("send");
        f.worker.flush().await.expect("first");
        // Stale expected hash (None) — the worker must trust its own last write.
        f.tx.send(write("a.md", "v2", None)).await.expect("send");
        f.worker.flush().await.expect("second must not be drift");
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("a.md")).expect("r"),
            "v2"
        );
        assert!(f.rec.errors.lock().is_empty());
    }

    #[tokio::test]
    async fn disk_already_has_the_content_is_not_drift() {
        let f = fixture(opts(10, 50), 0);
        std::fs::write(f.dir.path().join("a.md"), "same").expect("w");
        f.tx.send(write("a.md", "same", None)).await.expect("send");
        f.worker.flush().await.expect("flush");
        assert!(f.io.writes.lock().is_empty());
        assert_eq!(f.rec.saved.lock().len(), 1);
    }

    #[tokio::test]
    async fn write_then_rename_keeps_order() {
        let f = fixture(opts(30_000, 60_000), 0);
        f.tx.send(write("a.md", "content", None))
            .await
            .expect("send");
        f.tx.send(PersistCommand::Rename {
            from: p("a.md"),
            to: p("b.md"),
        })
        .await
        .expect("send");
        f.worker.flush().await.expect("flush");
        assert!(!f.dir.path().join("a.md").exists());
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("b.md")).expect("r"),
            "content"
        );
    }

    #[tokio::test]
    async fn write_then_delete_drops_the_write() {
        let f = fixture(opts(30_000, 60_000), 0);
        std::fs::write(f.dir.path().join("a.md"), "old").expect("w");
        f.tx.send(write("a.md", "new", Some(hash_bytes(b"old"))))
            .await
            .expect("send");
        f.tx.send(PersistCommand::Delete { path: p("a.md") })
            .await
            .expect("send");
        f.worker.flush().await.expect("flush");
        assert!(f.io.writes.lock().is_empty());
        assert!(!f.dir.path().join("a.md").exists());
    }

    #[tokio::test]
    async fn rename_failure_is_operation_failed() {
        let f = fixture(opts(10, 50), 0);
        std::fs::write(f.dir.path().join("a.md"), "1").expect("w");
        std::fs::write(f.dir.path().join("b.md"), "2").expect("w");
        f.tx.send(PersistCommand::Rename {
            from: p("a.md"),
            to: p("b.md"),
        })
        .await
        .expect("send");
        assert!(f.worker.flush().await.is_err());
        assert_eq!(
            f.rec.errors.lock()[0].kind,
            PersistErrorKind::OperationFailed
        );
        assert_eq!(
            std::fs::read_to_string(f.dir.path().join("b.md")).expect("r"),
            "2"
        );
    }

    #[tokio::test]
    async fn write_new_writes_bytes_in_order_and_never_overwrites() {
        let f = fixture(opts(10, 50), 0);
        f.tx.send(PersistCommand::CreateDir { path: p("book") })
            .await
            .expect("send");
        let bytes = Arc::new(vec![0x89, b'P', b'N', b'G', 0, 255]);
        f.tx.send(PersistCommand::WriteNew {
            path: p("book/pic.png"),
            bytes: bytes.clone(),
        })
        .await
        .expect("send");
        f.worker.flush().await.expect("flush");
        assert_eq!(
            std::fs::read(f.dir.path().join("book/pic.png")).expect("r"),
            *bytes
        );

        // The same path again is an error and the file is untouched.
        f.tx.send(PersistCommand::WriteNew {
            path: p("book/pic.png"),
            bytes: Arc::new(vec![1, 2, 3]),
        })
        .await
        .expect("send");
        assert!(f.worker.flush().await.is_err());
        assert_eq!(
            std::fs::read(f.dir.path().join("book/pic.png")).expect("r"),
            *bytes
        );
        assert_eq!(
            f.rec.errors.lock()[0].kind,
            PersistErrorKind::OperationFailed
        );
    }

    #[tokio::test]
    async fn create_dir_command_creates_folder() {
        let f = fixture(opts(10, 50), 0);
        f.tx.send(PersistCommand::CreateDir {
            path: p("book/ch1"),
        })
        .await
        .expect("send");
        f.worker.flush().await.expect("flush");
        assert!(f.dir.path().join("book/ch1").is_dir());
    }

    #[tokio::test]
    async fn retries_then_write_failed() {
        let f = fixture(opts(10, 50), usize::MAX);
        f.tx.send(write("a.md", "x", None)).await.expect("send");
        let res = f.worker.flush().await;
        assert!(res.is_err());
        assert_eq!(f.io.attempts.load(Ordering::SeqCst), 3, "1 try + 2 retries");
        assert_eq!(f.rec.errors.lock()[0].kind, PersistErrorKind::WriteFailed);
        // A later flush starts clean.
        f.worker.flush().await.expect("error was consumed");
    }

    #[tokio::test]
    async fn transient_failure_is_retried() {
        let f = fixture(opts(10, 50), 1);
        f.tx.send(write("a.md", "x", None)).await.expect("send");
        f.worker.flush().await.expect("retry succeeds");
        assert!(f.rec.errors.lock().is_empty());
    }

    #[tokio::test]
    async fn shutdown_waits_for_pending_writes() {
        let f = fixture(opts(30_000, 60_000), 0);
        f.tx.send(write("a.md", "bye", None)).await.expect("send");
        let dir = f.dir.path().to_path_buf();
        f.worker.shutdown().await.expect("shutdown");
        assert_eq!(std::fs::read_to_string(dir.join("a.md")).expect("r"), "bye");
    }

    #[tokio::test]
    async fn dropping_without_shutdown_reports_cancelled() {
        let f = fixture(opts(30_000, 60_000), 0);
        f.tx.send(write("a.md", "lost", None)).await.expect("send");
        tokio::time::sleep(Duration::from_millis(50)).await;
        let (dir, rec) = (f.dir.path().to_path_buf(), f.rec.clone());
        drop(f.worker);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!dir.join("a.md").exists());
        assert_eq!(rec.errors.lock()[0].kind, PersistErrorKind::Cancelled);
    }

    #[tokio::test]
    async fn flush_command_through_the_channel_works() {
        let f = fixture(opts(30_000, 60_000), 0);
        f.tx.send(write("a.md", "via-channel", None))
            .await
            .expect("send");
        let (ack, rx) = oneshot::channel();
        f.tx.send(PersistCommand::Flush { ack })
            .await
            .expect("send");
        rx.await.expect("ack").expect("ok");
        assert!(f.dir.path().join("a.md").exists());
    }

    #[tokio::test]
    async fn traversal_outside_root_is_refused() {
        let f = fixture(opts(10, 50), 0);
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().expect("o");
            std::os::unix::fs::symlink(outside.path(), f.dir.path().join("link")).expect("ln");
            f.tx.send(write("link/x.md", "evil", None))
                .await
                .expect("send");
            assert!(f.worker.flush().await.is_err());
            assert!(!outside.path().join("x.md").exists());
        }
    }
}
