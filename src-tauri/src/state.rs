use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;

use crate::crypto::SecretKey;
use crate::error::VaultError;

/// Default idle duration before the background worker automatically locks the vault.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Thread-safe in-memory vault lock state.
///
/// When transitioning from `Unlocked` back to `Locked`, the `SecretKey` is
/// dropped and immediately zeroized by `ZeroizeOnDrop`.
pub enum VaultState {
    Locked,
    Unlocked {
        key: SecretKey,
        last_activity: Instant,
        vault_path: PathBuf,
    },
}

impl VaultState {
    /// Immediately lock the vault, dropping and zeroizing the master key if present.
    pub fn lock(&mut self) -> bool {
        let was_unlocked = matches!(self, VaultState::Unlocked { .. });
        *self = VaultState::Locked;
        was_unlocked
    }
}

/// Application state managed by Tauri. Never serialized or exposed to the frontend.
#[derive(Clone)]
pub struct AppState {
    vault_path: PathBuf,
    state: Arc<RwLock<VaultState>>,
    idle_timeout: Duration,
}

impl AppState {
    pub fn new(vault_path: PathBuf, idle_timeout: Duration) -> Self {
        Self {
            vault_path,
            state: Arc::new(RwLock::new(VaultState::Locked)),
            idle_timeout,
        }
    }

    pub fn vault_path(&self) -> PathBuf {
        self.vault_path.clone()
    }

    /// Transition the vault into the `Unlocked` state with the freshly derived key.
    pub async fn unlock(&self, key: SecretKey) {
        let mut guard = self.state.write().await;
        *guard = VaultState::Unlocked {
            key,
            last_activity: Instant::now(),
            vault_path: self.vault_path.clone(),
        };
    }

    /// Immediately transition to `Locked`, zeroizing the in-memory key.
    /// Returns `true` if the vault was previously unlocked.
    pub async fn lock(&self) -> bool {
        let mut guard = self.state.write().await;
        guard.lock()
    }

    /// Blocking lock helper for synchronous teardown hooks (e.g., app exit).
    pub fn lock_blocking(&self) {
        if let Ok(mut guard) = self.state.try_write() {
            guard.lock();
        }
    }

    /// Check whether the vault is unlocked and has exceeded `idle_timeout`.
    /// If so, immediately locks (zeroizing the key) and returns `true`.
    pub async fn lock_if_idle(&self) -> bool {
        let mut guard = self.state.write().await;
        let should_lock = match &*guard {
            VaultState::Unlocked { last_activity, .. } => {
                last_activity.elapsed() >= self.idle_timeout
            }
            VaultState::Locked => false,
        };
        if should_lock {
            guard.lock();
            true
        } else {
            false
        }
    }

    /// Run a closure with the active `SecretKey` and `vault_path`, verifying the
    /// vault is unlocked and atomically refreshing `last_activity`.
    pub async fn with_unlocked<F, R>(&self, op: F) -> Result<R, VaultError>
    where
        F: FnOnce(&PathBuf, &SecretKey) -> Result<R, VaultError>,
    {
        let mut guard = self.state.write().await;
        match &mut *guard {
            VaultState::Unlocked {
                key,
                last_activity,
                vault_path,
            } => {
                *last_activity = Instant::now();
                op(vault_path, key)
            }
            VaultState::Locked => Err(VaultError::VaultLocked),
        }
    }
}
