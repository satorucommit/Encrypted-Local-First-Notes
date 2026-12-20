use serde::Serialize;
use thiserror::Error;

/// Structured, IPC-safe errors returned to the frontend.
///
/// Never include raw filesystem paths, key material, or passphrase fragments
/// inside error messages.
#[derive(Debug, Error)]
pub enum VaultError {
    #[error("A vault already exists on this device.")]
    VaultAlreadyExists,

    #[error("No vault was found. Create a new vault to get started.")]
    VaultNotFound,

    #[error("Vault is locked. Unlock it with your passphrase to continue.")]
    VaultLocked,

    #[error("Invalid passphrase. Please check your passphrase and try again.")]
    InvalidPassphrase,

    #[error("Passphrase cannot be empty.")]
    EmptyPassphrase,

    #[error("The requested note could not be found.")]
    NoteNotFound,

    #[error("Invalid note identifier.")]
    InvalidNoteId,

    #[error("Vault data appears corrupted or tampered with: {0}")]
    CorruptedVault(&'static str),

    #[error("Cryptographic operation failed: {0}")]
    Crypto(&'static str),

    #[error("Storage operation failed: {0}")]
    Io(&'static str),

    #[error("Internal vault error: {0}")]
    Internal(&'static str),
}

impl VaultError {
    pub fn code(&self) -> &'static str {
        match self {
            VaultError::VaultAlreadyExists => "VaultAlreadyExists",
            VaultError::VaultNotFound => "VaultNotFound",
            VaultError::VaultLocked => "VaultLocked",
            VaultError::InvalidPassphrase => "InvalidPassphrase",
            VaultError::EmptyPassphrase => "EmptyPassphrase",
            VaultError::NoteNotFound => "NoteNotFound",
            VaultError::InvalidNoteId => "InvalidNoteId",
            VaultError::CorruptedVault(_) => "CorruptedVault",
            VaultError::Crypto(_) => "Crypto",
            VaultError::Io(_) => "Io",
            VaultError::Internal(_) => "Internal",
        }
    }
}

#[derive(Serialize)]
struct SerializedVaultError<'a> {
    code: &'a str,
    message: String,
}

impl Serialize for VaultError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        SerializedVaultError {
            code: self.code(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}
