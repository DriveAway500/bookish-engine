pub mod modules;

#[cfg(feature = "tauri-app")]
use modules::ipc::{register_commands, spawn_event_bridge, AppState};

/// Starts the Tauri application. The React/TypeScript frontend is supplied by
/// the containing application and is intentionally not part of this crate.
#[cfg(feature = "tauri-app")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::Manager;

    let (events_tx, events_rx) = tokio::sync::broadcast::channel(256);
    let app_state = AppState::new(events_tx);

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())  
        .manage(app_state);
    let builder = register_commands(builder);

    builder
        .setup(move |app| {
            spawn_event_bridge(app.handle().clone(), events_rx);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                api.prevent_exit();
                let state = app.state::<AppState>();
                let project = state.take_project();
                drop(state);
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(handle) = project {
                        if tokio::time::timeout(
                            std::time::Duration::from_secs(5),
                            handle.close(),
                        ).await.is_err() {
                            eprintln!("MosaicPlus shutdown timed out; exiting with pending background work");
                        }
                    }
                    app.exit(0);
                });
            }
        });
}
