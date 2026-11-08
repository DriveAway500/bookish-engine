#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! MosaicPlus backend: composition root. Domain logic lives in [`modules`];
//! only `modules::ipc` (and this file) depend on Tauri.

pub mod modules;

#[cfg(feature = "tauri-app")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(feature = "tauri-app")]
use std::sync::Arc;
#[cfg(feature = "tauri-app")]
use std::time::Duration;

#[cfg(feature = "tauri-app")]
use tauri::{Manager, RunEvent};

#[cfg(feature = "tauri-app")]
use modules::ipc::{new_app_state, register_commands};

#[cfg(feature = "tauri-app")]
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// Builds and runs the Tauri application.
#[cfg(feature = "tauri-app")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shutting_down = Arc::new(AtomicBool::new(false));
    let exit_allowed = Arc::new(AtomicBool::new(false));

    let builder = register_commands(
        tauri::Builder::default()
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_opener::init()),
    )
    .setup(|app| {
        let config_dir = app.path().app_config_dir()?;
        app.manage(new_app_state(config_dir));
        Ok(())
    });

    let app = match builder.build(tauri::generate_context!()) {
        Ok(app) => app,
        Err(e) => {
            eprintln!("mosaicplus: failed to build the application: {e}");
            std::process::exit(1);
        }
    };

    app.run(move |app_handle, event| {
        if let RunEvent::ExitRequested { code, api, .. } = event {
            // Our own `app.exit(0)` below must pass through (no exit loop).
            if code.is_some() || exit_allowed.load(Ordering::SeqCst) {
                return;
            }
            api.prevent_exit();
            if shutting_down.swap(true, Ordering::SeqCst) {
                return; // shutdown already in progress
            }
            let app = app_handle.clone();
            let exit_allowed = exit_allowed.clone();
            tauri::async_runtime::spawn(async move {
                // Clone the Arc first: `State<'_>` borrows `app` and must not live across awaits.
                let state = app.state::<Arc<modules::project::App>>().inner().clone();
                match tokio::time::timeout(SHUTDOWN_TIMEOUT, state.close(true)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("mosaicplus: error closing project: {e}"),
                    Err(_) => eprintln!(
                        "mosaicplus: shutdown timed out after {SHUTDOWN_TIMEOUT:?}; exiting anyway"
                    ),
                }
                exit_allowed.store(true, Ordering::SeqCst);
                app.exit(0);
            });
        }
    });
}
