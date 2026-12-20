use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::VaultError;

pub const SALT_LEN: usize = 16;
pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 24;

const KEY_CHECK_PLAINTEXT: &[u8] = b"AEGIS-VAULT-KEY-CHECK-V1";
pub const AAD_KEY_CHECK: &[u8] = b"aegis-vault:key-check:v1";
pub const AAD_INDEX: &[u8] = b"aegis-vault:index:v1";

// Reasonable Argon2id bounds to reject tampered metadata (e.g., OOM DoS).
const MIN_MEMORY_KIB: u32 = 8 * 1024; // 8 MiB
const MAX_MEMORY_KIB: u32 = 1024 * 1024; // 1 GiB
const MIN_ITERATIONS: u32 = 1;
const MAX_ITERATIONS: u32 = 20;
const MIN_PARALLELISM: u32 = 1;
const MAX_PARALLELISM: u32 = 16;

/// Derived 256-bit Master Key.
///
/// Enforces strict memory hygiene:
/// - Automatically zeroized on drop (`ZeroizeOnDrop`).
/// - Intentionally does not implement `Serialize`, `Deserialize`, or `Clone`.
/// - Redacts its contents in `Debug` output.
/// - Raw key bytes are private to this module.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SecretKey([u8; KEY_LEN]);

impl SecretKey {
    fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey([REDACTED])")
    }
}

/// Wrapper for plaintext passphrases so heap buffers are wiped on drop.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct SecretPassphrase(String);

impl SecretPassphrase {
    pub fn new(raw: String) -> Result<Self, VaultError> {
        if raw.is_empty() {
            let mut empty = raw;
            empty.zeroize();
            return Err(VaultError::EmptyPassphrase);
        }
        Ok(Self(raw))
    }

    fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl fmt::Debug for SecretPassphrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretPassphrase([REDACTED])")
    }
}

/// Argon2id parameters stored in plaintext `vault.meta.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Argon2Params {
    pub algorithm: Argon2Algorithm,
    pub version: u32,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Argon2Algorithm {
    Argon2id,
}

impl Default for Argon2Params {
    fn default() -> Self {
        // OWASP-aligned baseline: 64 MiB RAM, 3 iterations, 1 lane.
        Self {
            algorithm: Argon2Algorithm::Argon2id,
            version: Version::V0x13 as u32,
            memory_kib: 64 * 1024,
            iterations: 3,
            parallelism: 1,
        }
    }
}

impl Argon2Params {
    pub fn validate(&self) -> Result<Params, VaultError> {
        if self.version != Version::V0x13 as u32 {
            return Err(VaultError::CorruptedVault("unsupported KDF version"));
        }
        if !(MIN_MEMORY_KIB..=MAX_MEMORY_KIB).contains(&self.memory_kib)
            || !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&self.iterations)
            || !(MIN_PARALLELISM..=MAX_PARALLELISM).contains(&self.parallelism)
        {
            return Err(VaultError::CorruptedVault("KDF parameters out of safe bounds"));
        }
        Params::new(
            self.memory_kib,
            self.iterations,
            self.parallelism,
            Some(KEY_LEN),
        )
        .map_err(|_| VaultError::CorruptedVault("invalid KDF parameters"))
    }
}

/// Authenticated encrypted payload serialized as base64 fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedBlob {
    pub nonce: String,
    pub ciphertext: String,
}

/// Generate a cryptographically secure random 16-byte salt using `OsRng`.
pub fn generate_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

/// Derive a 32-byte `SecretKey` from a passphrase and salt using Argon2id.
pub fn derive_key(
    passphrase: &SecretPassphrase,
    salt: &[u8; SALT_LEN],
    params: &Argon2Params,
) -> Result<SecretKey, VaultError> {
    let argon_params = params.validate()?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

    let mut derived = [0u8; KEY_LEN];
    if argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut derived)
        .is_err()
    {
        derived.zeroize();
        return Err(VaultError::Crypto("key derivation failed"));
    }

    let key = SecretKey::from_bytes(derived);
    // Wipe the stack copy immediately after moving into SecretKey.
    derived.zeroize();
    Ok(key)
}

/// Encrypt plaintext using XChaCha20-Poly1305 with a fresh 24-byte random nonce.
#[allow(dead_code)]
pub fn encrypt(key: &SecretKey, plaintext: &[u8]) -> Result<EncryptedBlob, VaultError> {
    encrypt_with_aad(key, plaintext, &[])
}

/// Decrypt an `EncryptedBlob` using XChaCha20-Poly1305.
/// Returns a `Zeroizing<Vec<u8>>` so plaintext is wiped on drop.
#[allow(dead_code)]
pub fn decrypt(key: &SecretKey, blob: &EncryptedBlob) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    decrypt_with_aad(key, blob, &[])
}

/// Encrypt plaintext with Associated Authenticated Data (AAD) bound to context.
pub fn encrypt_with_aad(
    key: &SecretKey,
    plaintext: &[u8],
    aad: &[u8],
) -> Result<EncryptedBlob, VaultError> {
    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);

    let payload = Payload {
        msg: plaintext,
        aad,
    };

    let ciphertext = cipher
        .encrypt(nonce, payload)
        .map_err(|_| VaultError::Crypto("encryption failed"))?;

    Ok(EncryptedBlob {
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    })
}

/// Decrypt an `EncryptedBlob` verifying its Associated Authenticated Data (AAD).
pub fn decrypt_with_aad(
    key: &SecretKey,
    blob: &EncryptedBlob,
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let nonce_bytes = BASE64
        .decode(&blob.nonce)
        .map_err(|_| VaultError::CorruptedVault("invalid nonce encoding"))?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err(VaultError::CorruptedVault("invalid nonce length"));
    }

    let ciphertext = BASE64
        .decode(&blob.ciphertext)
        .map_err(|_| VaultError::CorruptedVault("invalid ciphertext encoding"))?;

    let cipher = XChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = XNonce::from_slice(&nonce_bytes);

    let payload = Payload {
        msg: &ciphertext,
        aad,
    };

    let plaintext = cipher
        .decrypt(nonce, payload)
        .map_err(|_| VaultError::Crypto("decryption authentication failed"))?;

    Ok(Zeroizing::new(plaintext))
}

/// Create an encrypted key-check token stored in `vault.meta.json`.
/// Allows verifying a derived key without exposing any key hash or leaking data.
pub fn create_key_check(key: &SecretKey) -> Result<EncryptedBlob, VaultError> {
    encrypt_with_aad(key, KEY_CHECK_PLAINTEXT, AAD_KEY_CHECK)
}

/// Verify a derived key against the stored encrypted key-check token.
pub fn verify_key_check(key: &SecretKey, blob: &EncryptedBlob) -> Result<(), VaultError> {
    let decrypted = decrypt_with_aad(key, blob, AAD_KEY_CHECK)
        .map_err(|_| VaultError::InvalidPassphrase)?;

    if decrypted.as_slice() != KEY_CHECK_PLAINTEXT {
        return Err(VaultError::InvalidPassphrase);
    }
    Ok(())
}

/// Encode a salt array to base64 for metadata persistence.
pub fn encode_salt(salt: &[u8; SALT_LEN]) -> String {
    BASE64.encode(salt)
}

/// Decode a base64 salt string from metadata persistence.
pub fn decode_salt(encoded: &str) -> Result<[u8; SALT_LEN], VaultError> {
    let decoded = BASE64
        .decode(encoded)
        .map_err(|_| VaultError::CorruptedVault("invalid salt encoding"))?;
    decoded
        .try_into()
        .map_err(|_| VaultError::CorruptedVault("invalid salt length"))
}

/// Build the AAD byte string binding an encrypted note file to its note ID.
pub fn note_aad(note_id: &str) -> Vec<u8> {
    format!("aegis-vault:note:v1:{note_id}").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_test_params() -> Argon2Params {
        Argon2Params {
            algorithm: Argon2Algorithm::Argon2id,
            version: Version::V0x13 as u32,
            memory_kib: MIN_MEMORY_KIB,
            iterations: 1,
            parallelism: 1,
        }
    }

    #[test]
    fn round_trip_encrypt_decrypt() {
        let salt = generate_salt();
        let passphrase = SecretPassphrase::new("correct-horse-battery-staple".into()).unwrap();
        let key = derive_key(&passphrase, &salt, &fast_test_params()).unwrap();

        let messages: &[&[u8]] = &[
            b"",
            b"short secret",
            b"# Markdown Heading\n\nSome **encrypted** local-first note content with unicode: \xf0\x9f\x94\x92",
        ];

        for msg in messages {
            let blob = encrypt(&key, msg).unwrap();
            let decrypted = decrypt(&key, &blob).unwrap();
            assert_eq!(decrypted.as_slice(), *msg);
        }
    }

    #[test]
    fn wrong_passphrase_rejected_cleanly() {
        let salt = generate_salt();
        let params = fast_test_params();
        let right = SecretPassphrase::new("strong-vault-passphrase".into()).unwrap();
        let wrong = SecretPassphrase::new("wrong-vault-passphrase".into()).unwrap();

        let right_key = derive_key(&right, &salt, &params).unwrap();
        let wrong_key = derive_key(&wrong, &salt, &params).unwrap();

        let key_check = create_key_check(&right_key).unwrap();
        assert!(verify_key_check(&right_key, &key_check).is_ok());

        let err = verify_key_check(&wrong_key, &key_check).unwrap_err();
        assert!(matches!(err, VaultError::InvalidPassphrase));
    }

    #[test]
    fn tampered_ciphertext_and_nonce_rejected() {
        let salt = generate_salt();
        let passphrase = SecretPassphrase::new("tamper-test-pass".into()).unwrap();
        let key = derive_key(&passphrase, &salt, &fast_test_params()).unwrap();

        let blob = encrypt_with_aad(&key, b"sensitive note payload", &note_aad("note-1")).unwrap();

        // Flip one bit in the ciphertext
        let mut ct = BASE64.decode(&blob.ciphertext).unwrap();
        ct[0] ^= 0x01;
        let tampered_ct = EncryptedBlob {
            nonce: blob.nonce.clone(),
            ciphertext: BASE64.encode(&ct),
        };
        assert!(decrypt_with_aad(&key, &tampered_ct, &note_aad("note-1")).is_err());

        // Flip one bit in the nonce
        let mut nonce = BASE64.decode(&blob.nonce).unwrap();
        nonce[0] ^= 0x80;
        let tampered_nonce = EncryptedBlob {
            nonce: BASE64.encode(&nonce),
            ciphertext: blob.ciphertext.clone(),
        };
        assert!(decrypt_with_aad(&key, &tampered_nonce, &note_aad("note-1")).is_err());

        // Wrong AAD (e.g., ciphertext swapped from note-1 to note-2)
        assert!(decrypt_with_aad(&key, &blob, &note_aad("note-2")).is_err());
    }

    #[test]
    fn nonces_and_salts_are_unique() {
        let s1 = generate_salt();
        let s2 = generate_salt();
        assert_ne!(s1, s2);

        let pass = SecretPassphrase::new("nonce-uniqueness".into()).unwrap();
        let key = derive_key(&pass, &s1, &fast_test_params()).unwrap();

        let b1 = encrypt(&key, b"identical plaintext").unwrap();
        let b2 = encrypt(&key, b"identical plaintext").unwrap();
        assert_ne!(b1.nonce, b2.nonce);
        assert_ne!(b1.ciphertext, b2.ciphertext);
    }

    #[test]
    fn default_production_argon2_params_work() {
        let params = Argon2Params::default();
        assert!(params.validate().is_ok());

        let salt = generate_salt();
        let pass = SecretPassphrase::new("prod-kdf-check".into()).unwrap();
        let key = derive_key(&pass, &salt, &params).unwrap();
        let check = create_key_check(&key).unwrap();
        assert!(verify_key_check(&key, &check).is_ok());
    }

    #[test]
    fn rejects_out_of_bounds_argon2_params() {
        let mut bad = Argon2Params::default();
        bad.memory_kib = 1024; // Too low
        assert!(bad.validate().is_err());

        bad.memory_kib = 2 * 1024 * 1024; // Too high (OOM DoS guard)
        assert!(bad.validate().is_err());

        bad = Argon2Params::default();
        bad.version = 16;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn secret_key_debug_redacted_and_zeroizes() {
        let mut key = SecretKey::from_bytes([0xAA; KEY_LEN]);
        let dbg = format!("{key:?}");
        assert_eq!(dbg, "SecretKey([REDACTED])");
        assert!(!dbg.contains("aa"));
        assert!(!dbg.contains("AA"));

        key.zeroize();
        assert_eq!(key.as_bytes(), &[0u8; KEY_LEN]);
    }
}
