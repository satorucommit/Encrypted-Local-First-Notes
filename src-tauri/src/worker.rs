use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::models::VaultLockedPayload;
use crate::state::AppState;

/// Event emitted to the frontend whenever the vault transitions to `Locked`.
pub const EVENT_VAULT_LOCKED: &str = "vault://locked";

/// Interval at which the background worker checks `last_activity`.
const CHECK_INTERVAL: Duration = Duration::from_secs(10);

/// Spawn the asynchronous idle-timeout auto-lock worker on Tauri's runtime.
///
/// Every 10 seconds it checks `VaultState::last_activity`. If idle time exceeds
/// the configured timeout, the state transitions to `Locked` (triggering
/// `ZeroizeOnDrop` on `SecretKey`) and `vault://locked` is emitted.
pub fn spawn_auto_lock_worker(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(CHECK_INTERVAL);
        // Consume the immediate initial tick so the first check happens after CHECK_INTERVAL.
        ticker.tick().await;

        loop {
            ticker.tick().await;
            if state.lock_if_idle().await {
                let _ = app.emit(
                    EVENT_VAULT_LOCKED,
                    VaultLockedPayload {
                        reason: "idle_timeout",
                    },
                );
            }
        }
    });
}
