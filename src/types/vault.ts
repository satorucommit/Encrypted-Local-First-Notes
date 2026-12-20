export interface NoteSummary {
  id: string;
  title: string;
  preview: string;
  createdAt: number;
  updatedAt: number;
}

export interface Note {
  id: string;
  title: string;
  content: string;
  createdAt: number;
  updatedAt: number;
}

export interface NoteInput {
  id: string | null;
  title: string;
  content: string;
}

export type VaultErrorCode =
  | "VaultAlreadyExists"
  | "VaultNotFound"
  | "VaultLocked"
  | "InvalidPassphrase"
  | "EmptyPassphrase"
  | "NoteNotFound"
  | "InvalidNoteId"
  | "CorruptedVault"
  | "Crypto"
  | "Io"
  | "Internal";

export interface VaultError {
  code: VaultErrorCode;
  message: string;
}

export interface VaultLockedPayload {
  reason: "idle_timeout" | "manual";
}

export type SyncStatus = "idle" | "dirty" | "saving" | "saved" | "error";
