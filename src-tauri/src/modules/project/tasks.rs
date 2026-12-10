use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, Notify};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use super::ProjectConfig;
use crate::modules::fs::FsEvent;
use crate::modules::git::{GitBackend, StatusCache};
use crate::modules::store::ProjectState;

const STATUS_TICK: Duration = Duration::from_secs(10);

pub(super) fn spawn_all(
    state: Arc<ProjectState>,
    git: Arc<dyn GitBackend>,
    cache: Arc<StatusCache>,
    notify: Arc<Notify>,
    fs_rx: mpsc::Receiver<FsEvent>,
    cancel: CancellationToken,
    cfg: &ProjectConfig,
) -> Vec<JoinHandle<()>> {
    vec![
        tokio::spawn(fs_loop(
            state.clone(),
            fs_rx,
            notify.clone(),
            cancel.clone(),
        )),
        tokio::spawn(reconcile_loop(
            state.clone(),
            cfg.reconcile_interval,
            cancel.clone(),
        )),
        tokio::spawn(resync_loop(
            state.clone(),
            cfg.resync_interval,
            cancel.clone(),
        )),
        tokio::spawn(status_loop(
            state,
            git,
            cache,
            notify,
            cfg.status_debounce,
            cancel,
        )),
    ]
}

async fn fs_loop(
    state: Arc<ProjectState>,
    mut rx: mpsc::Receiver<FsEvent>,
    notify: Arc<Notify>,
    cancel: CancellationToken,
) {
    loop {
        let ev = tokio::select! {
            _ = cancel.cancelled() => return,
            ev = rx.recv() => match ev { Some(e) => e, None => return },
        };
        let st = state.clone();
        let res = tokio::task::spawn_blocking(move || match ev {
            FsEvent::Bulk => st.reconcile().map(|_| ()),
            other => st.on_fs_event(other),
        })
        .await;
        match res {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tracing::warn!("filesystem event failed: {e}"),
            Err(e) => tracing::warn!("filesystem task failed: {e}"),
        }
        notify.notify_one();
    }
}

async fn reconcile_loop(state: Arc<ProjectState>, every: Duration, cancel: CancellationToken) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tick.tick().await; // the first tick fires immediately
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return,
            _ = tick.tick() => {}
        }
        if state.dirty_summary().in_flight > 0 {
            continue; // never race our own writes
        }
        let st = state.clone();
        match tokio::task::spawn_blocking(move || st.reconcile()).await {
            Ok(Ok(_)) => {}
            Ok(Err(e)) => tracing::warn!("periodic reconcile failed: {e}"),
            Err(e) => tracing::warn!("reconcile task failed: {e}"),
        }
    }
}

async fn resync_loop(state: Arc<ProjectState>, every: Duration, cancel: CancellationToken) {
    let mut tick = tokio::time::interval(every);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return,
            _ = tick.tick() => state.resync_persist_queue(),
        }
    }
}

async fn status_loop(
    state: Arc<ProjectState>,
    git: Arc<dyn GitBackend>,
    cache: Arc<StatusCache>,
    notify: Arc<Notify>,
    debounce: Duration,
    cancel: CancellationToken,
) {
    let mut tick = tokio::time::interval(STATUS_TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tick.tick().await;
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return,
            _ = notify.notified() => {}
            _ = tick.tick() => {
                // Safety net: refresh only if something invalidated the cache.
                if cache.get().is_some() {
                    continue;
                }
            }
        }
        tokio::select! {
            _ = cancel.cancelled() => return,
            _ = tokio::time::sleep(debounce) => {}
        }
        let (g, c) = (git.clone(), cache.clone());
        match tokio::task::spawn_blocking(move || c.refresh_with_change(g.as_ref())).await {
            Ok(Ok((s, changed))) => state.set_uncommitted_status(s.total(), changed),
            Ok(Err(e)) => tracing::warn!("git status failed: {e}"),
            Err(e) => tracing::warn!("git status task failed: {e}"),
        }
    }
}
