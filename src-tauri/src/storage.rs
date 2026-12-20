use std::fs::{self, OpenOptions};
#[cfg(unix)]
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto::{
    self, Argon2Params, EncryptedBlob, SecretKey, SecretPassphrase, AAD_INDEX,
};
use crate::error::VaultError;
use crate::models::{Note, NoteInput, NoteSummary};

const META_FILE: &str = "vault.meta.json";
const INDEX_FILE: &str = "index.enc.json";
const NOTES_DIR: &str = "notes";
const VAULT_FORMAT_VERSION: u32 = 1;

/// Plaintext header persisted alongside the encrypted vault files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultMetadata {
    pub version: u32,
    pub salt: String,
    pub kdf: Argon2Params,
    pub key_check: EncryptedBlob,
    pub created_at: i64,
}

fn meta_path(vault_dir: &Path) -> PathBuf {
    vault_dir.join(META_FILE)
}

fn index_path(vault_dir: &Path) -> PathBuf {
    vault_dir.join(INDEX_FILE)
}

fn notes_dir(vault_dir: &Path) -> PathBuf {
    vault_dir.join(NOTES_DIR)
}

fn note_path(vault_dir: &Path, id: &str) -> Result<PathBuf, VaultError> {
    let valid_id = validate_note_id(id)?;
    Ok(notes_dir(vault_dir).join(format!("{valid_id}.enc.json")))
}

/// Strictly validate that a note ID is a canonical UUID v4 string to eliminate
/// any possibility of path traversal.
pub fn validate_note_id(id: &str) -> Result<String, VaultError> {
    let parsed = Uuid::parse_str(id).map_err(|_| VaultError::InvalidNoteId)?;
    Ok(parsed.to_string())
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Write `bytes` to `target` atomically:
/// 1. Ensure parent directory exists.
/// 2. Write to a unique `.tmp` sibling file.
/// 3. Flush and `sync_all()` to durable storage.
/// 4. Close the file handle and atomically rename over `target`.
/// 5. Best-effort cleanup of `.tmp` on failure.
pub fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let parent = target
        .parent()
        .ok_or(VaultError::Io("invalid target storage location"))?;
    fs::create_dir_all(parent).map_err(|_| VaultError::Io("failed to create storage directory"))?;

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or(VaultError::Io("invalid storage file name"))?;
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

    let write_result = (|| -> Result<(), VaultError> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        let mut file = opts
            .open(&tmp_path)
            .map_err(|_| VaultError::Io("failed to create temporary file"))?;

        file.write_all(bytes)
            .map_err(|_| VaultError::Io("failed to write temporary file"))?;
        file.sync_all()
            .map_err(|_| VaultError::Io("failed to flush temporary file to disk"))?;
        drop(file);

        fs::rename(&tmp_path, target)
            .map_err(|_| VaultError::Io("failed to finalize atomic write"))?;

        #[cfg(unix)]
        {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }

        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }

    write_result
}

fn atomic_write_json<T: Serialize>(target: &Path, value: &T) -> Result<(), VaultError> {
    let bytes = Zeroizing::new(
        serde_json::to_vec_pretty(value)
            .map_err(|_| VaultError::Internal("failed to serialize vault data"))?,
    );
    atomic_write_bytes(target, &bytes)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, VaultError> {
    let bytes = fs::read(path).map_err(|_| VaultError::Io("failed to read vault file"))?;
    serde_json::from_slice(&bytes)
        .map_err(|_| VaultError::CorruptedVault("malformed vault file format"))
}

/// Returns `true` if a vault metadata header exists in `vault_dir`.
pub fn vault_exists(vault_dir: &Path) -> bool {
    meta_path(vault_dir).is_file()
}

/// Initialize a new encrypted vault on disk and return its derived key and empty index.
pub fn create_vault(
    vault_dir: &Path,
    passphrase: SecretPassphrase,
) -> Result<(SecretKey, Vec<NoteSummary>), VaultError> {
    create_vault_with_params(vault_dir, passphrase, Argon2Params::default())
}

pub fn create_vault_with_params(
    vault_dir: &Path,
    passphrase: SecretPassphrase,
    params: Argon2Params,
) -> Result<(SecretKey, Vec<NoteSummary>), VaultError> {
    if vault_exists(vault_dir) {
        return Err(VaultError::VaultAlreadyExists);
    }

    fs::create_dir_all(notes_dir(vault_dir))
        .map_err(|_| VaultError::Io("failed to initialize vault directory"))?;

    let salt = crypto::generate_salt();
    let key = crypto::derive_key(&passphrase, &salt, &params)?;
    drop(passphrase);

    let key_check = crypto::create_key_check(&key)?;
    let metadata = VaultMetadata {
        version: VAULT_FORMAT_VERSION,
        salt: crypto::encode_salt(&salt),
        kdf: params,
        key_check,
        created_at: now_millis(),
    };

    let empty_index: Vec<NoteSummary> = Vec::new();
    save_index(vault_dir, &key, &empty_index)?;
    atomic_write_json(&meta_path(vault_dir), &metadata)?;

    Ok((key, empty_index))
}

/// Derive the master key from `passphrase`, verify the key-check token,
/// and decrypt the vault index.
pub fn unlock_vault(
    vault_dir: &Path,
    passphrase: SecretPassphrase,
) -> Result<(SecretKey, Vec<NoteSummary>), VaultError> {
    if !vault_exists(vault_dir) {
        return Err(VaultError::VaultNotFound);
    }

    let metadata: VaultMetadata = read_json(&meta_path(vault_dir))?;
    if metadata.version != VAULT_FORMAT_VERSION {
        return Err(VaultError::CorruptedVault("unsupported vault format version"));
    }

    let salt = crypto::decode_salt(&metadata.salt)?;
    let key = crypto::derive_key(&passphrase, &salt, &metadata.kdf)?;
    drop(passphrase);

    crypto::verify_key_check(&key, &metadata.key_check)?;
    let index = load_index(vault_dir, &key)?;
    Ok((key, index))
}

/// Load and decrypt the vault index, sorted by most recently updated first.
pub fn load_index(vault_dir: &Path, key: &SecretKey) -> Result<Vec<NoteSummary>, VaultError> {
    let path = index_path(vault_dir);
    if !path.is_file() {
        return Err(VaultError::CorruptedVault("missing vault index"));
    }

    let blob: EncryptedBlob = read_json(&path)?;
    let plaintext = crypto::decrypt_with_aad(key, &blob, AAD_INDEX)
        .map_err(|_| VaultError::CorruptedVault("failed to authenticate vault index"))?;

    let mut summaries: Vec<NoteSummary> = serde_json::from_slice(&plaintext)
        .map_err(|_| VaultError::CorruptedVault("invalid vault index payload"))?;
    summaries.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(summaries)
}

/// Encrypt and atomically persist the vault index.
fn save_index(
    vault_dir: &Path,
    key: &SecretKey,
    summaries: &[NoteSummary],
) -> Result<(), VaultError> {
    let plaintext = Zeroizing::new(
        serde_json::to_vec(summaries)
            .map_err(|_| VaultError::Internal("failed to serialize vault index"))?,
    );
    let blob = crypto::encrypt_with_aad(key, &plaintext, AAD_INDEX)?;
    atomic_write_json(&index_path(vault_dir), &blob)
}

/// Decrypt and return a single note by ID.
pub fn read_note(vault_dir: &Path, key: &SecretKey, id: &str) -> Result<Note, VaultError> {
    let valid_id = validate_note_id(id)?;
    let path = note_path(vault_dir, &valid_id)?;
    if !path.is_file() {
        return Err(VaultError::NoteNotFound);
    }

    let blob: EncryptedBlob = read_json(&path)?;
    let aad = crypto::note_aad(&valid_id);
    let plaintext = crypto::decrypt_with_aad(key, &blob, &aad)
        .map_err(|_| VaultError::CorruptedVault("failed to authenticate note payload"))?;

    let note: Note = serde_json::from_slice(&plaintext)
        .map_err(|_| VaultError::CorruptedVault("invalid note payload"))?;
    if note.id != valid_id {
        return Err(VaultError::CorruptedVault("note identifier mismatch"));
    }
    Ok(note)
}

/// Encrypt and atomically save a note (creating a new UUID v4 when `input.id` is `None`),
/// then atomically update the encrypted vault index.
pub fn save_note(
    vault_dir: &Path,
    key: &SecretKey,
    input: NoteInput,
) -> Result<NoteSummary, VaultError> {
    let now = now_millis();

    let (id, created_at) = match input.id.as_deref().filter(|s| !s.is_empty()) {
        Some(raw_id) => {
            let valid_id = validate_note_id(raw_id)?;
            let existing_created = read_note(vault_dir, key, &valid_id)
                .map(|n| n.created_at)
                .unwrap_or(now);
            (valid_id, existing_created)
        }
        None => (Uuid::new_v4().to_string(), now),
    };

    let clean_title = input.title.trim();
    let title = if clean_title.is_empty() {
        "Untitled Note".to_string()
    } else {
        clean_title.to_string()
    };

    let note = Note {
        id: id.clone(),
        title,
        content: input.content,
        created_at,
        updated_at: now,
    };

    let summary = note.to_summary();
    let plaintext = Zeroizing::new(
        serde_json::to_vec(&note)
            .map_err(|_| VaultError::Internal("failed to serialize note"))?,
    );
    let aad = crypto::note_aad(&id);
    let blob = crypto::encrypt_with_aad(key, &plaintext, &aad)?;
    atomic_write_json(&note_path(vault_dir, &id)?, &blob)?;

    let mut index = load_index(vault_dir, key)?;
    if let Some(pos) = index.iter().position(|item| item.id == id) {
        index[pos] = summary.clone();
    } else {
        index.push(summary.clone());
    }
    index.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    save_index(vault_dir, key, &index)?;

    Ok(summary)
}

/// Remove a note from the encrypted index and delete its encrypted file from disk.
pub fn delete_note(vault_dir: &Path, key: &SecretKey, id: &str) -> Result<(), VaultError> {
    let valid_id = validate_note_id(id)?;
    let mut index = load_index(vault_dir, key)?;
    let original_len = index.len();
    index.retain(|item| item.id != valid_id);

    let path = note_path(vault_dir, &valid_id)?;
    if index.len() == original_len && !path.is_file() {
        return Err(VaultError::NoteNotFound);
    }

    save_index(vault_dir, key, &index)?;
    if path.is_file() {
        fs::remove_file(&path).map_err(|_| VaultError::Io("failed to delete note file"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::Argon2Algorithm;
    use argon2::Version;
    use tempfile::TempDir;

    fn test_kdf_params() -> Argon2Params {
        Argon2Params {
            algorithm: Argon2Algorithm::Argon2id,
            version: Version::V0x13 as u32,
            memory_kib: 8 * 1024,
            iterations: 1,
            parallelism: 1,
        }
    }

    #[test]
    fn full_vault_crud_lifecycle() {
        let dir = TempDir::new().unwrap();
        let vault_dir = dir.path().join("vault");
        assert!(!vault_exists(&vault_dir));

        let pass = SecretPassphrase::new("vault-master-pass".into()).unwrap();
        let (key, initial) = create_vault_with_params(&vault_dir, pass, test_kdf_params()).unwrap();
        assert!(vault_exists(&vault_dir));
        assert!(initial.is_empty());

        // Creating again must fail
        let dup_pass = SecretPassphrase::new("another-pass".into()).unwrap();
        assert!(matches!(
            create_vault_with_params(&vault_dir, dup_pass, test_kdf_params()),
            Err(VaultError::VaultAlreadyExists)
        ));

        // Create a note
        let summary = save_note(
            &vault_dir,
            &key,
            NoteInput {
                id: None,
                title: "Architecture".into(),
                content: "# Encrypted Vault\nSecret body text".into(),
            },
        )
        .unwrap();
        assert_eq!(summary.title, "Architecture");

        // Ensure raw plaintext never appears in any file on disk
        for entry in fs::read_dir(notes_dir(&vault_dir)).unwrap() {
            let content = fs::read_to_string(entry.unwrap().path()).unwrap();
            assert!(!content.contains("Secret body text"));
            assert!(!content.contains("Architecture"));
        }
        let index_raw = fs::read_to_string(index_path(&vault_dir)).unwrap();
        assert!(!index_raw.contains("Architecture"));

        // Lock & unlock with wrong passphrase fails cleanly
        let wrong_pass = SecretPassphrase::new("nope".into()).unwrap();
        assert!(matches!(
            unlock_vault(&vault_dir, wrong_pass),
            Err(VaultError::InvalidPassphrase)
        ));

        // Unlock with right passphrase recovers index and note
        let right_pass = SecretPassphrase::new("vault-master-pass".into()).unwrap();
        let (rekey, index) = unlock_vault(&vault_dir, right_pass).unwrap();
        assert_eq!(index.len(), 1);
        assert_eq!(index[0].id, summary.id);

        let loaded = read_note(&vault_dir, &rekey, &summary.id).unwrap();
        assert_eq!(loaded.content, "# Encrypted Vault\nSecret body text");

        // Update existing note preserves created_at
        let updated = save_note(
            &vault_dir,
            &rekey,
            NoteInput {
                id: Some(summary.id.clone()),
                title: "Architecture v2".into(),
                content: "Updated content".into(),
            },
        )
        .unwrap();
        assert_eq!(updated.id, summary.id);
        assert_eq!(updated.created_at, summary.created_at);

        // Delete note
        delete_note(&vault_dir, &rekey, &summary.id).unwrap();
        assert!(matches!(
            read_note(&vault_dir, &rekey, &summary.id),
            Err(VaultError::NoteNotFound)
        ));
        assert!(load_index(&vault_dir, &rekey).unwrap().is_empty());
    }

    #[test]
    fn rejects_path_traversal_note_id() {
        assert!(matches!(
            validate_note_id("../vault.meta.json"),
            Err(VaultError::InvalidNoteId)
        ));
        assert!(matches!(
            validate_note_id("..\\..\\windows\\system32"),
            Err(VaultError::InvalidNoteId)
        ));
    }

    #[test]
    fn rejects_ciphertext_swap_between_notes() {
        let dir = TempDir::new().unwrap();
        let vault_dir = dir.path().join("vault");
        let pass = SecretPassphrase::new("swap-guard".into()).unwrap();
        let (key, _) = create_vault_with_params(&vault_dir, pass, test_kdf_params()).unwrap();

        let n1 = save_note(
            &vault_dir,
            &key,
            NoteInput {
                id: None,
                title: "Note 1".into(),
                content: "One".into(),
            },
        )
        .unwrap();
        let n2 = save_note(
            &vault_dir,
            &key,
            NoteInput {
                id: None,
                title: "Note 2".into(),
                content: "Two".into(),
            },
        )
        .unwrap();

        // Overwrite note 2 ciphertext with note 1 ciphertext
        let n1_bytes = fs::read(note_path(&vault_dir, &n1.id).unwrap()).unwrap();
        fs::write(note_path(&vault_dir, &n2.id).unwrap(), n1_bytes).unwrap();

        // AAD verification must catch the swap
        assert!(matches!(
            read_note(&vault_dir, &key, &n2.id),
            Err(VaultError::CorruptedVault(_))
        ));
    }

    #[test]
    fn atomic_write_leaves_no_tmp_files() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("nested").join("data.json");
        atomic_write_bytes(&target, b"first").unwrap();
        atomic_write_bytes(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");

        let entries: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["data.json"]);
    }
}
