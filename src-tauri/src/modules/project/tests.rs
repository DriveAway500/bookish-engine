use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tempfile::TempDir;
use tokio::sync::broadcast;

use super::*;
use crate::modules::export::{ExportOrdering, ExportSource};
use crate::modules::git::{Git2Backend, GitBackend};
use crate::modules::store::{DomainEvent, ExternalKind, Resolution};

fn cfg() -> ProjectConfig {
    ProjectConfig {
        persist: PersistOptions {
            verify_on_write: true,
            max_retries: 1,
            debounce: Duration::from_millis(40),
            max_wait: Duration::from_millis(300),
        },
        reconcile_interval: Duration::from_secs(60),
        resync_interval: Duration::from_millis(100),
        status_debounce: Duration::from_millis(50),
    }
}

fn p(s: &str) -> ProjectPath {
    ProjectPath::new(s).expect("path")
}

fn author() -> Author {
    Author {
        name: "Ana".into(),
        email: "ana@example.com".into(),
    }
}

async fn open(dir: &Path) -> Arc<Project> {
    Project::open(dir, Arc::new(Git2Backend::new()), cfg())
        .await
        .expect("open")
}

async fn wait_event(
    rx: &mut broadcast::Receiver<DomainEvent>,
    secs: u64,
    pred: impl Fn(&DomainEvent) -> bool,
) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, rx.recv()).await {
            Ok(Ok(ev)) if pred(&ev) => return true,
            Ok(Ok(_)) | Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
            _ => return false,
        }
    }
}

fn write_disk(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(path, content).expect("write");
}

#[tokio::test(flavor = "multi_thread")]
async fn open_empty_dir_initializes_git_and_reports_info() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    let info = project.info().await.expect("info");
    assert_eq!(info.branch.as_deref(), Some("main"));
    assert!(info.tree.is_empty());
    assert_eq!(
        info.dirty,
        DirtySummary {
            pending_writes: 0,
            in_flight: 0
        }
    );
    assert!(dir.path().join(".git").is_dir());
    assert_eq!(
        info.name,
        dir.path().file_name().expect("n").to_string_lossy()
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn open_rejects_non_directories() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("f.md");
    std::fs::write(&file, "x").expect("w");
    let git: Arc<dyn GitBackend> = Arc::new(Git2Backend::new());
    assert!(matches!(
        Project::open(&file, git.clone(), cfg()).await,
        Err(MosaicError::NotAProject { .. })
    ));
    assert!(matches!(
        Project::open(&dir.path().join("missing"), git, cfg()).await,
        Err(MosaicError::NotAProject { .. })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn open_loads_markdown_and_canvas_and_lists_everything() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "a.md", "# A");
    write_disk(dir.path(), "chars/john.md", "john");
    write_disk(dir.path(), "image.png", "not loaded");
    let mut meta = crate::modules::canvas::CanvasMeta::new(p("chars"));
    meta.pieces.insert(
        p("chars/john.md"),
        crate::modules::canvas::PieceLayout {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            collapsed: false,
            ignored: false,
        },
    );
    write_disk(
        dir.path(),
        ".mosaicplus/canvases/chars/.canvas.json",
        &String::from_utf8(meta.to_json().expect("j")).expect("u"),
    );
    let project = open(dir.path()).await;
    let st = project.state();
    assert_eq!(st.read_file(&p("a.md")).as_deref(), Some("# A"));
    assert!(
        st.read_file(&p("image.png")).is_none(),
        "non-markdown files are not loaded"
    );
    assert!(st.tree().iter().any(|d| d.path == p("image.png")));
    assert!(
        st.tree()
            .iter()
            .all(|d| !d.path.starts_with(&p(".mosaicplus"))),
        "the app folder is not part of the author's tree"
    );
    assert_eq!(st.load_canvas(&p("chars")).expect("canvas").pieces.len(), 1);
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn write_flush_persists_and_updates_counters_and_uncommitted() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    let mut rx = project.subscribe();
    let st = project.state();
    st.create_file(&p("a.md")).expect("create");
    st.write_file(&p("a.md"), "hello world".into())
        .expect("write");
    assert_eq!(st.dirty_summary().pending_writes, 1);
    project.flush().await.expect("flush");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
        "hello world"
    );
    assert_eq!(
        st.dirty_summary(),
        DirtySummary {
            pending_writes: 0,
            in_flight: 0
        }
    );
    assert!(
        wait_event(
            &mut rx,
            5,
            |e| matches!(e, DomainEvent::UncommittedChanged { count } if *count >= 1)
        )
        .await,
        "git status refresh should report the new file"
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn commit_flushes_pending_edits_first() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut config = cfg();
    config.persist.debounce = Duration::from_secs(30);
    config.persist.max_wait = Duration::from_secs(60);
    let project = Project::open(dir.path(), Arc::new(Git2Backend::new()), config)
        .await
        .expect("open");
    project.state().create_file(&p("a.md")).expect("create");
    project
        .state()
        .write_file(&p("a.md"), "pending in memory".into())
        .expect("write");
    assert!(
        !dir.path().join("a.md").exists()
            || std::fs::read_to_string(dir.path().join("a.md"))
                .expect("r")
                .is_empty()
    );
    let c = project.commit("first", &author()).await.expect("commit");
    let repo = git2::Repository::open(dir.path()).expect("repo");
    let tree = repo
        .find_commit(git2::Oid::from_str(&c.id.0).expect("oid"))
        .expect("c")
        .tree()
        .expect("t");
    let blob = repo
        .find_blob(tree.get_path(Path::new("a.md")).expect("entry").id())
        .expect("blob");
    assert_eq!(blob.content(), b"pending in memory");
    assert_eq!(project.status().await.expect("s").total(), 0);
    assert_eq!(project.log(10, 0).await.expect("log").len(), 1);
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn external_edit_is_picked_up_by_the_watcher() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "a.md", "original");
    let project = open(dir.path()).await;
    let mut rx = project.subscribe();
    tokio::time::sleep(Duration::from_millis(400)).await; // let the watcher settle
    write_disk(dir.path(), "a.md", "edited elsewhere");
    assert!(
        wait_event(&mut rx, 5, |e| matches!(e,
            DomainEvent::ExternalChange { path, kind: ExternalKind::Modified } if *path == p("a.md")))
        .await
    );
    assert_eq!(
        project.state().read_file(&p("a.md")).as_deref(),
        Some("edited elsewhere")
    );
    write_disk(dir.path(), "b.md", "brand new");
    assert!(
        wait_event(&mut rx, 5, |e| matches!(e,
            DomainEvent::ExternalChange { path, kind: ExternalKind::Created } if *path == p("b.md")))
        .await
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn external_edit_during_unsaved_work_becomes_a_resolvable_conflict() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "a.md", "base");
    let mut config = cfg();
    config.persist.debounce = Duration::from_secs(30);
    config.persist.max_wait = Duration::from_secs(60);
    let project = Project::open(dir.path(), Arc::new(Git2Backend::new()), config)
        .await
        .expect("open");
    let mut rx = project.subscribe();
    let st = project.state().clone();
    st.write_file(&p("a.md"), "my unsaved edit".into())
        .expect("write");
    tokio::time::sleep(Duration::from_millis(400)).await;
    write_disk(dir.path(), "a.md", "their edit");
    // The write is queued (in_flight) so the watcher ignores it; the flush
    // detects the drift and reports a conflict without overwriting anything.
    let flushed = project.flush().await;
    assert!(matches!(flushed, Err(MosaicError::Conflict { .. })));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
        "their edit"
    );
    assert!(wait_event(&mut rx, 3, |e| matches!(e, DomainEvent::Conflict { .. })).await);
    assert!(st.file_snapshot(&p("a.md")).expect("s").conflicted);
    st.resolve_conflict(&p("a.md"), Resolution::KeepMine)
        .expect("keep mine");
    project.flush().await.expect("flush after resolution");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
        "my unsaved edit"
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn close_flushes_pending_writes() {
    let dir = tempfile::tempdir().expect("tmp");
    let mut config = cfg();
    config.persist.debounce = Duration::from_secs(30);
    config.persist.max_wait = Duration::from_secs(60);
    let project = Project::open(dir.path(), Arc::new(Git2Backend::new()), config)
        .await
        .expect("open");
    project.state().create_file(&p("a.md")).expect("create");
    project
        .state()
        .write_file(&p("a.md"), "saved on close".into())
        .expect("write");
    project.close().await.expect("close");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
        "saved on close"
    );
    assert!(matches!(
        project.flush().await,
        Err(MosaicError::NoProjectOpen)
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn restore_updates_memory_and_keeps_head() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    let st = project.state().clone();
    st.create_file(&p("a.md")).expect("create");
    st.write_file(&p("a.md"), "version one".into()).expect("w");
    let c1 = project.commit("one", &author()).await.expect("c1");
    st.write_file(&p("a.md"), "version two".into()).expect("w");
    let c2 = project.commit("two", &author()).await.expect("c2");
    st.write_file(&p("a.md"), "work in progress".into())
        .expect("w");

    project.restore(&c1.id).await.expect("restore");
    assert_eq!(st.read_file(&p("a.md")).as_deref(), Some("version one"));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("a.md")).expect("r"),
        "version one"
    );
    assert_eq!(project.log(10, 0).await.expect("log")[0].id, c2.id);
    assert_eq!(st.dirty_summary().pending_writes, 0);
    assert!(
        project.status().await.expect("s").total() > 0,
        "restore leaves uncommitted changes"
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn checkout_parallel_returns_a_separate_folder() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    project.state().create_file(&p("a.md")).expect("create");
    project
        .state()
        .write_file(&p("a.md"), "v1".into())
        .expect("w");
    let c1 = project.commit("one", &author()).await.expect("c1");
    project
        .state()
        .write_file(&p("a.md"), "v2".into())
        .expect("w");
    let dest = project.checkout_parallel(&c1.id).await.expect("checkout");
    assert_eq!(std::fs::read_to_string(dest.join("a.md")).expect("r"), "v1");
    assert_eq!(project.state().read_file(&p("a.md")).as_deref(), Some("v2"));
    assert_eq!(
        dest.parent(),
        dir.path().parent(),
        "sibling of the project root"
    );
    assert!(dest.file_name().is_some_and(|n| n
        .to_string_lossy()
        .ends_with(&format!("(version {})", &c1.id.0[..7]))));
    assert_eq!(
        project.checkout_parallel(&c1.id).await.expect("again"),
        dest
    );
    let _ = std::fs::remove_dir_all(&dest);
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn pull_updates_memory_after_fast_forward() {
    let remote = tempfile::tempdir().expect("remote");
    git2::Repository::init_opts(
        remote.path(),
        git2::RepositoryInitOptions::new()
            .bare(true)
            .initial_head("main"),
    )
    .expect("bare");
    let url = remote.path().to_string_lossy().into_owned();

    let a_dir = tempfile::tempdir().expect("a");
    let a = open(a_dir.path()).await;
    git2::Repository::open(a_dir.path())
        .expect("o")
        .remote("origin", &url)
        .expect("remote");
    a.state().create_file(&p("note.md")).expect("create");
    a.state().write_file(&p("note.md"), "v1".into()).expect("w");
    a.commit("one", &author()).await.expect("c1");
    a.push("origin").await.expect("push");

    let parent = tempfile::tempdir().expect("parent");
    let b_dir = parent.path().join("b");
    Git2Backend::new()
        .clone_repo(&url, &b_dir, GitAuth::None)
        .expect("clone");
    let b = open(&b_dir).await;
    assert_eq!(b.state().read_file(&p("note.md")).as_deref(), Some("v1"));

    a.state().write_file(&p("note.md"), "v2".into()).expect("w");
    a.commit("two", &author()).await.expect("c2");
    let pushed = a.push("origin").await.expect("push2");
    assert_eq!(pushed.commits_pushed, 1);

    let report = b.pull("origin").await.expect("pull");
    assert!(report.updated && report.conflicts.is_empty());
    assert_eq!(report.commits_pulled, 1);
    assert_eq!(b.state().read_file(&p("note.md")).as_deref(), Some("v2"));
    a.close().await.expect("close a");
    b.close().await.expect("close b");
}

#[tokio::test(flavor = "multi_thread")]
async fn export_reads_unsaved_memory_through_the_project() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    project.state().create_file(&p("a.md")).expect("create");
    project
        .state()
        .write_file(&p("a.md"), "# Only in memory".into())
        .expect("w");
    let out = dir.path().join("out.md");
    let opts = ExportOptions {
        source: ExportSource::ExplicitOrder(vec![p("a.md")]),
        format: ExportFormat::Markdown,
        ordering: ExportOrdering::Connections,
        include_toc: false,
        number_chapters: false,
        output: out.clone(),
    };
    let report = project
        .export(opts, ExportFormat::Markdown)
        .await
        .expect("export");
    assert_eq!(report.documents, 1);
    assert!(std::fs::read_to_string(&out)
        .expect("r")
        .contains("Only in memory"));
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn app_enforces_single_project_and_tracks_recents() {
    let recent_dir = tempfile::tempdir().expect("recent");
    let recent = Arc::new(RecentProjects::new(recent_dir.path().join("recent.json")));
    let app = App::new(
        Arc::new(|| Arc::new(Git2Backend::new()) as Arc<dyn GitBackend>),
        recent.clone(),
        cfg(),
    );
    assert!(matches!(
        app.current().await,
        Err(MosaicError::NoProjectOpen)
    ));

    let one = tempfile::tempdir().expect("one");
    let two = tempfile::tempdir().expect("two");
    let (first, _) = app.open(one.path()).await.expect("open one");
    first.state().create_file(&p("a.md")).expect("create");
    first
        .state()
        .write_file(&p("a.md"), "kept".into())
        .expect("w");
    let (_second, info) = app.open(two.path()).await.expect("open two");
    assert_eq!(
        std::fs::read_to_string(one.path().join("a.md")).expect("r"),
        "kept",
        "switching flushes"
    );
    assert!(
        matches!(first.flush().await, Err(MosaicError::NoProjectOpen)),
        "previous is closed"
    );
    assert_eq!(app.current().await.expect("cur").root(), _second.root());
    let list = recent.list();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, info.name, "most recent first");

    app.close(false).await.expect("close");
    assert!(matches!(
        app.current().await,
        Err(MosaicError::NoProjectOpen)
    ));
    app.close(false).await.expect("closing twice is fine");
}

#[tokio::test(flavor = "multi_thread")]
async fn app_create_refuses_existing_repo() {
    let recent_dir = tempfile::tempdir().expect("recent");
    let recent = Arc::new(RecentProjects::new(recent_dir.path().join("recent.json")));
    let app = App::new(
        Arc::new(|| Arc::new(Git2Backend::new()) as Arc<dyn GitBackend>),
        recent,
        cfg(),
    );
    let parent: TempDir = tempfile::tempdir().expect("parent");
    let target = parent.path().join("new-book");
    let (project, info) = app.create(&target).await.expect("create");
    assert_eq!(info.name, "new-book");
    assert_eq!(info.branch.as_deref(), Some("main"));
    drop(project);
    app.close(true).await.expect("close");
    assert!(matches!(
        app.create(&target).await,
        Err(MosaicError::AlreadyExists { .. })
    ));
}

#[test]
fn recent_list_is_mru_capped_and_tolerates_corruption() {
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("sub/recent.json");
    let r = RecentProjects::new(file.clone());
    assert!(r.list().is_empty());
    for i in 0..25 {
        r.touch(Path::new(&format!("/projects/p{i}")), &format!("p{i}"))
            .expect("touch");
    }
    let l = r.list();
    assert_eq!(l.len(), 20);
    assert_eq!(l[0].path, "/projects/p24");
    r.touch(Path::new("/projects/p10"), "p10").expect("touch");
    assert_eq!(r.list()[0].path, "/projects/p10");
    assert_eq!(
        r.list()
            .iter()
            .filter(|e| e.path == "/projects/p10")
            .count(),
        1
    );
    r.remove("/projects/p10").expect("remove");
    assert!(!r.list().iter().any(|e| e.path == "/projects/p10"));
    r.remove("/not/there").expect("removing unknown is fine");
    std::fs::write(&file, "{ this is not json").expect("corrupt");
    assert!(r.list().is_empty());
    r.touch(Path::new("/projects/new"), "new")
        .expect("recovers");
    assert_eq!(r.list().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn book_json_round_trips_through_the_project() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(
        dir.path(),
        ".mosaicplus/book.json",
        r#"{"version":1,"readingOrder":[]}"#,
    );
    let project = open(dir.path()).await;
    let st = project.state().clone();
    assert_eq!(
        st.read_file(&p(".mosaicplus/book.json")).as_deref(),
        Some(r#"{"version":1,"readingOrder":[]}"#)
    );
    st.write_file(
        &p(".mosaicplus/book.json"),
        r#"{"version":1,"readingOrder":["a.md"]}"#.into(),
    )
    .expect("write");
    project.flush().await.expect("flush");
    assert!(read_to_string(dir.path(), ".mosaicplus/book.json").contains("a.md"));
    project.close().await.expect("close");

    // no book.json yet: NOT_FOUND on read, then create + write works
    let fresh = tempfile::tempdir().expect("fresh");
    let project = open(fresh.path()).await;
    assert!(project
        .state()
        .read_file(&p(".mosaicplus/book.json"))
        .is_none());
    project
        .state()
        .create_file(&p(".mosaicplus/book.json"))
        .expect("create");
    project
        .state()
        .write_file(&p(".mosaicplus/book.json"), "{}".into())
        .expect("write");
    project.flush().await.expect("flush");
    assert_eq!(read_to_string(fresh.path(), ".mosaicplus/book.json"), "{}");
    project.close().await.expect("close");
}

fn read_to_string(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).expect("read")
}

#[tokio::test(flavor = "multi_thread")]
async fn forced_close_works_when_a_conflict_blocks_the_normal_one() {
    let recent_dir = tempfile::tempdir().expect("recent");
    let recent = Arc::new(RecentProjects::new(recent_dir.path().join("recent.json")));
    let mut slow = cfg();
    slow.persist.debounce = Duration::from_secs(30);
    slow.persist.max_wait = Duration::from_secs(60);
    let app = App::new(
        Arc::new(|| Arc::new(Git2Backend::new()) as Arc<dyn GitBackend>),
        recent,
        slow,
    );
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "a.md", "base");
    let (project, _) = app.open(dir.path()).await.expect("open");
    project
        .state()
        .write_file(&p("a.md"), "mine".into())
        .expect("write");
    tokio::time::sleep(Duration::from_millis(300)).await;
    write_disk(dir.path(), "a.md", "theirs");
    // The normal close flushes first, hits the drift and refuses to close.
    assert!(matches!(
        app.close(false).await,
        Err(MosaicError::Conflict { .. })
    ));
    assert!(app.current().await.is_ok(), "project is still open");
    // Forcing closes it and leaves the external version on disk.
    app.close(true).await.expect("force close");
    assert!(matches!(
        app.current().await,
        Err(MosaicError::NoProjectOpen)
    ));
    assert_eq!(read_to_string(dir.path(), "a.md"), "theirs");
    drop(project);
}

#[tokio::test(flavor = "multi_thread")]
async fn file_at_reads_old_versions_through_the_project() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    project.state().create_file(&p("a.md")).expect("create");
    project
        .state()
        .write_file(&p("a.md"), "v1".into())
        .expect("w");
    let c1 = project.commit("one", &author()).await.expect("c1");
    project
        .state()
        .write_file(&p("a.md"), "v2".into())
        .expect("w");
    project.commit("two", &author()).await.expect("c2");
    assert_eq!(
        project.file_at(&c1.id, &p("a.md")).await.expect("old"),
        "v1"
    );
    assert_eq!(project.state().read_file(&p("a.md")).as_deref(), Some("v2"));
    let log = project.log(5, 0).await.expect("log");
    assert_eq!(log[0].parents, vec![c1.id.clone()]);
    assert!(log[1].parents.is_empty());
    project.close().await.expect("close");
}

// ---- the `.mosaicplus/` layout on disk ------------------------------------------

fn json_files(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, out);
            } else if path.extension().is_some_and(|e| e == "json") {
                out.push(
                    path.strip_prefix(root)
                        .expect("inside")
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn layout_of(piece: &str) -> crate::modules::canvas::PieceLayout {
    let _ = piece;
    crate::modules::canvas::PieceLayout {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
        collapsed: false,
        ignored: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn app_json_files_live_only_in_the_hidden_app_folder() {
    let dir = tempfile::tempdir().expect("tmp");
    let project = open(dir.path()).await;
    let st = project.state().clone();
    st.create_dir(&p("novel")).expect("dir");
    st.create_file(&p("novel/one.md")).expect("file");
    st.create_file(&p("intro.md")).expect("file");

    let mut inner = crate::modules::canvas::CanvasMeta::new(p("novel"));
    inner.pieces.insert(p("novel/one.md"), layout_of("one"));
    st.save_canvas(&p("novel"), inner)
        .expect("save novel canvas");

    // the project root gets a canvas too
    let mut root = crate::modules::canvas::CanvasMeta::new(ProjectPath::root());
    root.pieces.insert(p("novel"), layout_of("novel"));
    root.pieces.insert(p("intro.md"), layout_of("intro"));
    st.save_canvas(&ProjectPath::root(), root)
        .expect("save root canvas");

    st.create_file(&crate::modules::paths::layout::book_file())
        .expect("book");
    st.write_file(&crate::modules::paths::layout::book_file(), "{}".into())
        .expect("write book");
    project.flush().await.expect("flush");

    assert_eq!(
        json_files(dir.path()),
        [
            ".mosaicplus/book.json",
            ".mosaicplus/canvases/.canvas.json",
            ".mosaicplus/canvases/novel/.canvas.json",
        ],
        "nothing but the app folder holds JSON, and the author's folders stay clean"
    );
    assert!(!dir.path().join("novel/novel.json").exists());
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn canvases_including_the_root_survive_reopening_the_project() {
    let dir = tempfile::tempdir().expect("tmp");
    {
        let project = open(dir.path()).await;
        let st = project.state().clone();
        st.create_file(&p("a.md")).expect("file");
        let mut root = crate::modules::canvas::CanvasMeta::new(ProjectPath::root());
        root.pieces.insert(p("a.md"), layout_of("a"));
        st.save_canvas(&ProjectPath::root(), root).expect("save");
        project.close().await.expect("close flushes");
    }
    let project = open(dir.path()).await;
    let loaded = project
        .state()
        .load_canvas(&ProjectPath::root())
        .expect("root canvas loads after reopening");
    assert!(loaded.pieces.contains_key(&p("a.md")));
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn renaming_or_deleting_a_folder_moves_or_removes_its_canvas_on_disk() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "old/x.md", "x");
    write_disk(dir.path(), "gone/y.md", "y");
    let project = open(dir.path()).await;
    let st = project.state().clone();
    for (folder, piece) in [("old", "old/x.md"), ("gone", "gone/y.md")] {
        let mut meta = crate::modules::canvas::CanvasMeta::new(p(folder));
        meta.pieces.insert(p(piece), layout_of(piece));
        st.save_canvas(&p(folder), meta).expect("save");
    }
    project.flush().await.expect("flush");
    assert!(dir
        .path()
        .join(".mosaicplus/canvases/old/.canvas.json")
        .is_file());

    st.rename(&p("old"), &p("new")).expect("rename");
    st.delete(&p("gone")).expect("delete");
    project.flush().await.expect("flush");

    assert_eq!(
        json_files(dir.path()),
        [".mosaicplus/canvases/new/.canvas.json"],
        "the canvas followed the rename and the deleted folder's canvas is gone"
    );
    assert!(st
        .load_canvas(&p("new"))
        .expect("load")
        .pieces
        .contains_key(&p("new/x.md")));
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn exporting_from_the_project_root_uses_the_root_canvas() {
    let dir = tempfile::tempdir().expect("tmp");
    write_disk(dir.path(), "b.md", "# B\n");
    write_disk(dir.path(), "a.md", "# A\n");
    let project = open(dir.path()).await;
    let st = project.state().clone();
    let mut root = crate::modules::canvas::CanvasMeta::new(ProjectPath::root());
    root.pieces.insert(p("a.md"), layout_of("a"));
    root.pieces.insert(p("b.md"), layout_of("b"));
    root.connections.push(crate::modules::canvas::Connection {
        id: 1,
        from: p("b.md"),
        to: p("a.md"),
        label: String::new(),
    });
    st.save_canvas(&ProjectPath::root(), root).expect("save");
    let report = crate::modules::export::resolve_reading_flow(&st, &ProjectPath::root())
        .expect("reading order for the root");
    let names: Vec<_> = report.paths.iter().map(|p| p.to_string()).collect();
    assert_eq!(
        names,
        ["b.md", "a.md"],
        "the arrow b → a decides, not the file names"
    );
    project.close().await.expect("close");
}

// ---- import of external images and Markdown ---------------------------------------

fn png(color: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(color));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

fn animated_gif() -> Vec<u8> {
    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, Rgba, RgbaImage};
    let mut buf = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut buf);
        for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
            let f = RgbaImage::from_pixel(3, 3, Rgba(color));
            enc.encode_frame(Frame::from_parts(
                f,
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            ))
            .expect("frame");
        }
    }
    buf
}

fn write_bytes(dir: &Path, rel: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, bytes).expect("write");
    path
}

fn names_of(report: &ImportReport) -> Vec<String> {
    report.imported.iter().map(|f| f.path.to_string()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_images_copies_them_into_the_project_and_survives_a_restart() {
    let proj = tempfile::tempdir().expect("p");
    let ext = tempfile::tempdir().expect("e");
    write_disk(proj.path(), "book/a.md", "a");
    let project = open(proj.path()).await;
    let sources = vec![
        write_bytes(ext.path(), "one.png", &png([1, 2, 3, 255])),
        write_bytes(
            ext.path(),
            "My Photo (1).JPG",
            &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3],
        ),
        write_bytes(ext.path(), "anim.gif", &animated_gif()),
        write_bytes(ext.path(), "logo.svg", b"<svg/>"),
        write_bytes(ext.path(), "fake.png", b"not really a png"),
        PathBuf::from("relative.png"),
    ];
    let report = project
        .import_images(&p("book"), sources.clone())
        .await
        .expect("import");
    assert_eq!(
        names_of(&report),
        ["book/one.png", "book/My-Photo-1.jpg", "book/anim.png"],
        "GIF is stored as PNG; names are safe; extensions follow the content"
    );
    assert!(report.imported.iter().all(|f| f.kind == ImportKind::Image));
    assert_eq!(report.skipped.len(), 3, "{:?}", report.skipped);
    assert!(report.skipped.iter().all(|s| !s.reason.is_empty()));

    // A second import never overwrites: the names are made unique.
    let again = project
        .import_images(&p("book"), sources[..1].to_vec())
        .await
        .expect("again");
    assert_eq!(names_of(&again), ["book/one-2.png"]);

    project.flush().await.expect("flush");
    assert_eq!(
        std::fs::read(proj.path().join("book/one.png")).expect("one"),
        png([1, 2, 3, 255])
    );
    let gif_png = std::fs::read(proj.path().join("book/anim.png")).expect("anim");
    let px = image::load_from_memory(&gif_png)
        .expect("decode")
        .to_rgba8();
    assert_eq!(px.get_pixel(0, 0).0, [255, 0, 0, 255], "static first frame");
    assert!(!proj.path().join("book/anim.gif").exists());
    assert!(
        ext.path().join("one.png").exists(),
        "the source is untouched"
    );
    project.close().await.expect("close");

    let reopened = open(proj.path()).await;
    let tree = reopened.info().await.expect("info").tree;
    for name in [
        "book/one.png",
        "book/one-2.png",
        "book/anim.png",
        "book/My-Photo-1.jpg",
    ] {
        assert!(
            tree.iter().any(|e| e.path.to_string() == name),
            "{name} after restart"
        );
    }
    reopened.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_into_a_missing_or_hidden_folder_is_refused() {
    let proj = tempfile::tempdir().expect("p");
    let project = open(proj.path()).await;
    assert!(project.import_images(&p("nope"), vec![]).await.is_err());
    assert!(project
        .import_images(&p(".mosaicplus"), vec![])
        .await
        .is_err());
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_markdown_preserves_the_text_byte_for_byte() {
    let proj = tempfile::tempdir().expect("p");
    let ext = tempfile::tempdir().expect("e");
    write_disk(proj.path(), "notes.md", "mine");
    let project = open(proj.path()).await;
    let text = "\u{feff}# Título\r\n\r\ntexto com **ênfase**, `code`, [link](https://x.test) e ![remote](https://x.test/a.png)\r\n\r\n```rust\r\nfn main() {}\r\n```\r\n\r\n| a | b |\r\n|---|---|\r\n| 1 | 2 |\r\n";
    let a = write_bytes(ext.path(), "notes.md", text.as_bytes());
    let bad = write_bytes(ext.path(), "latin1.md", &[b'c', b'a', b'f', 0xE9]);
    let txt = write_bytes(ext.path(), "readme.txt", b"x");
    let report = project
        .import_markdown(&ProjectPath::root(), vec![a, bad, txt])
        .await
        .expect("import");
    assert_eq!(
        names_of(&report),
        ["notes-2.md"],
        "never overwrites notes.md"
    );
    assert_eq!(report.skipped.len(), 2);
    assert_eq!(report.rewritten_references, 0);
    project.flush().await.expect("flush");
    assert_eq!(
        std::fs::read_to_string(proj.path().join("notes-2.md")).expect("r"),
        text
    );
    assert_eq!(
        std::fs::read_to_string(proj.path().join("notes.md")).expect("r"),
        "mine"
    );
    project.close().await.expect("close");
    let reopened = open(proj.path()).await;
    assert_eq!(
        reopened.state().read_file(&p("notes-2.md")).as_deref(),
        Some(text)
    );
    reopened.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn importing_markdown_brings_its_local_images_and_keeps_other_references() {
    let proj = tempfile::tempdir().expect("p");
    let ext = tempfile::tempdir().expect("e");
    write_disk(proj.path(), "book/x.md", "x");
    write_bytes(ext.path(), "docs/img/shot one.png", &png([1, 1, 1, 255]));
    write_bytes(ext.path(), "shared/top.png", &png([2, 2, 2, 255]));
    write_bytes(ext.path(), "docs/same.png", &png([3, 3, 3, 255]));
    write_bytes(ext.path(), "docs/clash.png", &png([4, 4, 4, 255]));
    write_disk(proj.path(), "book/clash.png", "already here");
    let md = "![a](img/shot%20one.png) ![b](../shared/top.png \"t\") ![c](same.png) ![d](same.png)\n\n![e](clash.png) ![f](https://x.test/r.png) ![g](missing.png)\n\n```\n![h](code.png)\n```\n";
    let src = write_bytes(ext.path(), "docs/chapter.md", md.as_bytes());
    let project = open(proj.path()).await;
    let report = project
        .import_markdown(&p("book"), vec![src])
        .await
        .expect("import");

    let assets: Vec<String> = report
        .imported
        .iter()
        .filter(|f| f.kind == ImportKind::Asset)
        .map(|f| f.path.to_string())
        .collect();
    assert_eq!(
        assets,
        [
            "book/shot-one.png",
            "book/top.png",
            "book/same.png",
            "book/clash-2.png"
        ],
        "same.png is copied once"
    );
    assert!(report
        .imported
        .iter()
        .any(|f| f.kind == ImportKind::Markdown && f.path == p("book/chapter.md")));
    assert_eq!(report.unresolved.len(), 1);
    assert_eq!(report.unresolved[0].reference, "missing.png");
    assert_eq!(
        report.rewritten_references, 3,
        "same.png keeps its name; the two moved ones and clash change"
    );

    let doc = project
        .state()
        .read_file(&p("book/chapter.md"))
        .expect("doc");
    assert_eq!(
        doc,
        "![a](shot-one.png) ![b](top.png \"t\") ![c](same.png) ![d](same.png)\n\n![e](clash-2.png) ![f](https://x.test/r.png) ![g](missing.png)\n\n```\n![h](code.png)\n```\n"
    );
    project.flush().await.expect("flush");
    assert_eq!(
        std::fs::read(proj.path().join("book/clash.png")).expect("c"),
        b"already here",
        "existing asset untouched"
    );
    assert_eq!(
        std::fs::read(proj.path().join("book/clash-2.png")).expect("c2"),
        png([4, 4, 4, 255])
    );
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn imported_gif_references_become_static_pngs() {
    let proj = tempfile::tempdir().expect("p");
    let ext = tempfile::tempdir().expect("e");
    write_bytes(ext.path(), "loop.gif", &animated_gif());
    let src = write_bytes(ext.path(), "a.md", b"![l](loop.gif)\n");
    let project = open(proj.path()).await;
    let report = project
        .import_markdown(&ProjectPath::root(), vec![src])
        .await
        .expect("import");
    assert_eq!(report.rewritten_references, 1);
    assert_eq!(
        project.state().read_file(&p("a.md")).as_deref(),
        Some("![l](loop.png)\n")
    );
    project.flush().await.expect("flush");
    assert!(std::fs::read(proj.path().join("loop.png"))
        .expect("png")
        .starts_with(b"\x89PNG"));
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn assets_are_served_statically_and_only_for_images() {
    let proj = tempfile::tempdir().expect("p");
    write_bytes(proj.path(), "a.gif", &animated_gif());
    write_bytes(proj.path(), "b.png", &png([9, 9, 9, 255]));
    write_disk(proj.path(), "c.md", "x");
    let project = open(proj.path()).await;
    let gif = project.read_asset(&p("a.gif")).await.expect("gif");
    assert_eq!(gif.mime, "image/png");
    assert!(gif.bytes.starts_with(b"\x89PNG"));
    assert_eq!(
        project.read_asset(&p("b.png")).await.expect("png").mime,
        "image/png"
    );
    assert!(project.read_asset(&p("c.md")).await.is_err());
    assert!(project.read_asset(&p("missing.png")).await.is_err());
    project.close().await.expect("close");
}

#[tokio::test(flavor = "multi_thread")]
async fn imported_markdown_images_flow_through_export_once_when_ignored_as_items() {
    use crate::modules::export::ExportFormat;
    let proj = tempfile::tempdir().expect("p");
    let ext = tempfile::tempdir().expect("e");
    write_bytes(ext.path(), "pic.png", &png([7, 7, 7, 255]));
    let src = write_bytes(ext.path(), "doc.md", b"Hello\n\n![p](pic.png)\n");
    let project = open(proj.path()).await;
    project
        .import_markdown(&ProjectPath::root(), vec![src])
        .await
        .expect("import");
    // What the app does after importing: the asset is a canvas item, ignored.
    let mut meta = crate::modules::canvas::CanvasMeta::new(ProjectPath::root());
    for (name, ignored) in [("doc.md", false), ("pic.png", true)] {
        let mut l = layout_of(name);
        l.ignored = ignored;
        meta.pieces.insert(p(name), l);
    }
    project
        .state()
        .save_canvas(&ProjectPath::root(), meta)
        .expect("canvas");
    let out_dir = tempfile::tempdir().expect("o");
    let out = out_dir.path().join("out.md");
    let report = project
        .export(
            ExportOptions {
                source: ExportSource::Folder(ProjectPath::root()),
                format: ExportFormat::Markdown,
                ordering: ExportOrdering::ReadingFlow,
                include_toc: false,
                number_chapters: false,
                output: out.clone(),
            },
            ExportFormat::Markdown,
        )
        .await
        .expect("export");
    assert_eq!(report.assets, 1);
    assert_eq!(
        std::fs::read_to_string(&out).expect("md"),
        "Hello\n\n![p](pic.png)\n"
    );
    assert_eq!(
        std::fs::read(out_dir.path().join("pic.png")).expect("png"),
        png([7, 7, 7, 255])
    );
    project.close().await.expect("close");
}
