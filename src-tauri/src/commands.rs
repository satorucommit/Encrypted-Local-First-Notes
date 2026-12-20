use tauri::{AppHandle, Emitter, State};

use crate::crypto::SecretPassphrase;
use crate::error::VaultError;
use crate::models::{Note, NoteInput, NoteSummary, VaultLockedPayload};
use crate::state::AppState;
use crate::storage;
use crate::worker::EVENT_VAULT_LOCKED;

/// Check whether an encrypted vault already exists on disk.
#[tauri::command]
pub async fn vault_exists(state: State<'_, AppState>) -> Result<bool, VaultError> {
    let vault_path = state.vault_path();
    tokio::task::spawn_blocking(move || storage::vault_exists(&vault_path))
        .await
        .map_err(|_| VaultError::Internal("background check failed"))
}

/// Create a new encrypted vault protected by `passphrase` and unlock it in memory.
#[tauri::command]
pub async fn create_vault(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<(), VaultError> {
    let secret = SecretPassphrase::new(passphrase)?;
    let vault_path = state.vault_path();

    let (key, _index) =
        tokio::task::spawn_blocking(move || storage::create_vault(&vault_path, secret))
            .await
            .map_err(|_| VaultError::Internal("vault creation task failed"))??;

    state.unlock(key).await;
    Ok(())
}

/// Derive the master key from `passphrase`, verify it, unlock the vault,
/// and return the decrypted list of note summaries.
#[tauri::command]
pub async fn unlock_vault(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<Vec<NoteSummary>, VaultError> {
    let secret = SecretPassphrase::new(passphrase)?;
    let vault_path = state.vault_path();

    let (key, summaries) =
        tokio::task::spawn_blocking(move || storage::unlock_vault(&vault_path, secret))
            .await
            .map_err(|_| VaultError::Internal("vault unlock task failed"))??;

    state.unlock(key).await;
    Ok(summaries)
}

/// Immediately lock the vault, zeroizing the master key from memory, and notify the UI.
#[tauri::command]
pub async fn lock_vault(app: AppHandle, state: State<'_, AppState>) -> Result<(), VaultError> {
    state.lock().await;
    let _ = app.emit(
        EVENT_VAULT_LOCKED,
        VaultLockedPayload { reason: "manual" },
    );
    Ok(())
}

/// Decrypt and return a single note by ID. Updates `last_activity`.
#[tauri::command]
pub async fn get_note(state: State<'_, AppState>, id: String) -> Result<Note, VaultError> {
    state
        .with_unlocked(|vault_path, key| storage::read_note(vault_path, key, &id))
        .await
}

/// Encrypt and atomically save a note. Updates `last_activity`.
#[tauri::command]
pub async fn save_note(
    state: State<'_, AppState>,
    note: NoteInput,
) -> Result<NoteSummary, VaultError> {
    state
        .with_unlocked(|vault_path, key| storage::save_note(vault_path, key, note))
        .await
}

/// Delete a note from disk and the encrypted index. Updates `last_activity`.
#[tauri::command]
pub async fn delete_note(state: State<'_, AppState>, id: String) -> Result<(), VaultError> {
    state
        .with_unlocked(|vault_path, key| storage::delete_note(vault_path, key, &id))
        .await
}
