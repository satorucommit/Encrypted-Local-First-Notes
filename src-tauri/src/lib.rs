pub mod commands;
pub mod crypto;
pub mod error;
pub mod models;
pub mod state;
pub mod storage;
pub mod worker;

use tauri::{Manager, RunEvent};

use crate::state::{AppState, DEFAULT_IDLE_TIMEOUT};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve application data directory");
            let vault_dir = data_dir.join("vault");

            let app_state = AppState::new(vault_dir, DEFAULT_IDLE_TIMEOUT);
            app.manage(app_state.clone());

            worker::spawn_auto_lock_worker(app.handle().clone(), app_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault_exists,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::get_note,
            commands::save_note,
            commands::delete_note,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if matches!(event, RunEvent::Exit | RunEvent::ExitRequested { .. }) {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.lock_blocking();
            }
        }
    });
}
