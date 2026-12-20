# Aegis Vault — Encrypted Notes & Vault

A cross-platform, local-first **Encrypted Notes & Vault Desktop Application** built with **Tauri 2** (Rust backend + React, TypeScript, and Tailwind CSS frontend).

All key derivation, authenticated encryption, decryption, and key storage execute **exclusively inside the Rust backend**. The webview frontend never receives, handles, or persists the master key or any raw cryptographic material.

---

## Features

- **End-to-End Local Encryption:** Note bodies, note titles, and timestamps are encrypted at rest with **XChaCha20-Poly1305** using a random 24-byte nonce per write.
- **Strong Key Derivation:** Master keys are derived from your passphrase with **Argon2id** (`64 MiB` memory, `3` iterations, `1` lane) and a random 16-byte per-vault salt (`OsRng`).
- **Automatic Memory Zeroization:** Derived keys and passphrase buffers wrap `zeroize::ZeroizeOnDrop` so sensitive bytes are wiped immediately when locking or exiting.
- **Atomic Crash-Safe Writes:** Encrypted files are written to a unique sibling `.tmp` file, flushed with `sync_all()`, and atomically renamed into place.
- **Auto-Lock Background Worker:** A `tokio` worker checks idle time every 10 seconds and automatically locks the vault after 5 minutes of inactivity, emitting `vault://locked` so the frontend immediately clears all in-memory note state.
- **Minimalist Dark-Mode UI:** Clean Lock/Setup screen, searchable note sidebar with inline delete confirmation, Markdown editor with safe React-node preview, and 800ms debounced autosave (`Ctrl+S` / `Cmd+S` to save immediately).

---

## Architecture & Security Model

```text
┌──────────────────────────────────────────────────────────┐
│  React / TypeScript Frontend (WebView)                   │
│  • No fs capability   • No crypto   • No key storage     │
│  • Strict CSP         • Wipes React state on lock event  │
└───────────────────────────┬──────────────────────────────┘
                            │ Typed Tauri IPC + vault://locked
┌───────────────────────────▼──────────────────────────────┐
│  Rust Backend (src-tauri/)                               │
│  • VaultState: Arc<RwLock<Locked | Unlocked>>            │
│  • Argon2id KDF (spawn_blocking) + safe param bounds     │
│  • XChaCha20-Poly1305 AEAD with context-specific AAD     │
│  • SecretKey & SecretPassphrase (ZeroizeOnDrop)          │
│  • Tokio 10s idle-timeout auto-lock worker               │
│  • Atomic disk persistence (.tmp → sync_all → rename)    │
└──────────────────────────────────────────────────────────┘
```

### Cryptographic Details

| Layer | Implementation |
| --- | --- |
| **KDF** | Argon2id (`v0x13`), 16-byte CSPRNG salt (`OsRng`), 64 MiB RAM, 3 iterations, 1 lane |
| **AEAD Cipher** | XChaCha20-Poly1305 with a fresh 24-byte random nonce per encryption |
| **Key Verification** | Encrypted key-check token in `vault.meta.json` (`InvalidPassphrase` on mismatch) |
| **AAD Binding** | `aegis-vault:key-check:v1`, `aegis-vault:index:v1`, `aegis-vault:note:v1:<uuid>` |
| **Memory Hygiene** | `SecretKey` (non-`Clone`, non-`Serialize`, redacted `Debug`, `ZeroizeOnDrop`), `Zeroizing<Vec<u8>>` for plaintext buffers |
| **Input & Path Safety** | Strict UUID validation on note IDs, Argon2 parameter bounds validation, sanitized `VaultError` serialization |
| **Tauri Capabilities** | Least-privilege `core:default` and `core:event:default` only (no frontend `fs` access) |

### On-Disk Vault Format

Stored inside the platform's Tauri `app_data_dir()/vault/`:

```text
vault/
├── vault.meta.json       # Plaintext header: version, salt, Argon2id params, encrypted key_check
├── index.enc.json        # Encrypted Vec<NoteSummary> (titles, previews, timestamps)
└── notes/
    └── <uuid>.enc.json   # Encrypted Note payload (AAD-bound to <uuid>)
```

---

## IPC Commands

| Command | Signature | Description |
| --- | --- | --- |
| `vault_exists` | `() -> Result<bool, VaultError>` | Checks whether a vault header exists on disk |
| `create_vault` | `(passphrase: String) -> Result<(), VaultError>` | Generates salt, derives key, creates encrypted vault, and unlocks |
| `unlock_vault` | `(passphrase: String) -> Result<Vec<NoteSummary>, VaultError>` | Derives key, verifies key-check token, returns decrypted index |
| `lock_vault` | `() -> Result<(), VaultError>` | Transitions to `Locked` (zeroizing key) and emits `vault://locked` |
| `get_note` | `(id: String) -> Result<Note, VaultError>` | Decrypts a single note and updates `last_activity` |
| `save_note` | `(note: NoteInput) -> Result<NoteSummary, VaultError>` | Encrypts and atomically saves note + index; updates `last_activity` |
| `delete_note` | `(id: String) -> Result<(), VaultError>` | Removes note from encrypted index and deletes its file |

**Backend Event:** `vault://locked` with payload `{ reason: "idle_timeout" | "manual" }`.

---

## Project Structure

```text
local-first-notes/
├── index.html
├── package.json
├── tsconfig.json
├── vite.config.ts
├── src/
│   ├── main.tsx
│   ├── index.css
│   ├── App.tsx                  # Auth flow, workspace state, vault://locked wipe handler
│   ├── types/vault.ts           # TypeScript mirrors of IPC structs & VaultError
│   ├── lib/tauri.ts             # Typed invoke / listen wrappers
│   └── components/
│       ├── LockScreen.tsx       # Create / Unlock vault screen
│       ├── Sidebar.tsx          # Searchable note list, New Note, delete confirm, Lock
│       └── NoteEditor.tsx       # Markdown editor, safe preview, debounced autosave
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json          # Strict CSP, withGlobalTauri: false
    ├── capabilities/default.json
    ├── app-icon.svg
    └── src/
        ├── main.rs
        ├── lib.rs               # App setup, managed state, worker spawn, exit lock hook
        ├── error.rs             # Structured IPC-safe VaultError enum
        ├── crypto.rs            # Argon2id, XChaCha20-Poly1305, AAD, ZeroizeOnDrop
        ├── models.rs            # Note, NoteSummary, NoteInput, VaultLockedPayload
        ├── storage.rs           # Atomic persistence & vault CRUD operations
        ├── state.rs             # Thread-safe VaultState & idle timeout tracking
        ├── commands.rs          # Tauri IPC handlers
        └── worker.rs            # Tokio auto-lock background worker
```

---

## Getting Started

### Prerequisites

- **Rust** (stable toolchain, 1.77+ recommended)
- **Node.js** 18+ and **npm**
- **Tauri 2 platform prerequisites** (e.g., WebView2 & MSVC Build Tools on Windows; WebKitGTK on Linux; Xcode CLT on macOS)

### Install & Run

```bash
# Install frontend dependencies and Tauri CLI
npm install

# Launch the desktop app in development mode
npm run tauri dev
```

### Build & Test

```bash
# Run Rust cryptographic & storage unit tests
cargo test --lib --manifest-path src-tauri/Cargo.toml

# Type-check and build the frontend bundle
npm run build

# Verify all Rust targets compile cleanly
cargo check --all-targets --manifest-path src-tauri/Cargo.toml

# Build a distributable desktop installer
npm run tauri build
```

---

## Tech Stack

- **Desktop:** [Tauri 2](https://v2.tauri.app/)
- **Backend:** Rust, `argon2`, `chacha20poly1305`, `zeroize`, `rand`, `serde`, `serde_json`, `tokio`, `thiserror`, `uuid`, `base64`
- **Frontend:** React 19, TypeScript, Vite, Tailwind CSS v4, `lucide-react`

---

## Caveats

- **No passphrase recovery:** By design, there is no backdoor, reset flow, or cloud backup. Forgetting your master passphrase makes the encrypted vault permanently unrecoverable.
- **No OS swap/cold-boot hardening beyond zeroization:** `SecretKey` and plaintext buffers are zeroized on drop in userspace, but the app does not currently call `mlock` / `VirtualLock`.
- **Single local vault:** The app manages one vault per device under the application data directory.
