import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Note,
  NoteInput,
  NoteSummary,
  VaultError,
  VaultLockedPayload,
} from "../types/vault";

export const VAULT_LOCKED_EVENT = "vault://locked";

/** Normalize any rejected IPC error into a structured `VaultError`. */
export function parseVaultError(err: unknown): VaultError {
  if (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    typeof (err as VaultError).code === "string" &&
    typeof (err as VaultError).message === "string"
  ) {
    return err as VaultError;
  }
  return {
    code: "Internal",
    message: err instanceof Error ? err.message : "An unexpected error occurred.",
  };
}

export async function vaultExists(): Promise<boolean> {
  try {
    return await invoke<boolean>("vault_exists");
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function createVault(passphrase: string): Promise<void> {
  try {
    await invoke<void>("create_vault", { passphrase });
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function unlockVault(passphrase: string): Promise<NoteSummary[]> {
  try {
    return await invoke<NoteSummary[]>("unlock_vault", { passphrase });
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function lockVault(): Promise<void> {
  try {
    await invoke<void>("lock_vault");
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function getNote(id: string): Promise<Note> {
  try {
    return await invoke<Note>("get_note", { id });
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function saveNote(note: NoteInput): Promise<NoteSummary> {
  try {
    return await invoke<NoteSummary>("save_note", { note });
  } catch (err) {
    throw parseVaultError(err);
  }
}

export async function deleteNote(id: string): Promise<void> {
  try {
    await invoke<void>("delete_note", { id });
  } catch (err) {
    throw parseVaultError(err);
  }
}

export function onVaultLocked(
  handler: (payload: VaultLockedPayload) => void
): Promise<UnlistenFn> {
  return listen<VaultLockedPayload>(VAULT_LOCKED_EVENT, (event) => {
    handler(event.payload ?? { reason: "idle_timeout" });
  });
}
