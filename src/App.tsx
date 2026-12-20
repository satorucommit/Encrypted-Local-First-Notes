import { useCallback, useEffect, useRef, useState } from "react";
import { Loader2, Plus, ShieldCheck } from "lucide-react";
import { LockScreen } from "./components/LockScreen";
import { NoteEditor } from "./components/NoteEditor";
import { Sidebar } from "./components/Sidebar";
import {
  createVault,
  deleteNote,
  getNote,
  lockVault,
  onVaultLocked,
  parseVaultError,
  saveNote,
  unlockVault,
  vaultExists,
} from "./lib/tauri";
import type { NoteSummary, SyncStatus } from "./types/vault";

const AUTOSAVE_DEBOUNCE_MS = 800;

export default function App() {
  const [checkingVault, setCheckingVault] = useState(true);
  const [exists, setExists] = useState(false);
  const [isUnlocked, setIsUnlocked] = useState(false);
  const [lockReason, setLockReason] = useState<"idle_timeout" | "manual" | null>(
    null
  );
  const [authBusy, setAuthBusy] = useState(false);
  const [authError, setAuthError] = useState<string | null>(null);

  // Decrypted in-memory state — wiped immediately on `vault://locked`.
  const [notes, setNotes] = useState<NoteSummary[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [activeId, setActiveId] = useState<string | null>(null);
  const [draftTitle, setDraftTitle] = useState("");
  const [draftContent, setDraftContent] = useState("");
  const [syncStatus, setSyncStatus] = useState<SyncStatus>("idle");
  const [editorError, setEditorError] = useState<string | null>(null);
  const [loadingNote, setLoadingNote] = useState(false);

  const autosaveTimerRef = useRef<number | null>(null);
  const isDirtyRef = useRef(false);
  const latestDraftRef = useRef<{
    id: string | null;
    title: string;
    content: string;
  }>({ id: null, title: "", content: "" });

  const clearAutosaveTimer = useCallback(() => {
    if (autosaveTimerRef.current !== null) {
      window.clearTimeout(autosaveTimerRef.current);
      autosaveTimerRef.current = null;
    }
  }, []);

  /** Immediately wipe all sensitive React state holding decrypted note data. */
  const wipeSensitiveState = useCallback(
    (reason: "idle_timeout" | "manual") => {
      clearAutosaveTimer();
      isDirtyRef.current = false;
      latestDraftRef.current = { id: null, title: "", content: "" };
      setIsUnlocked(false);
      setLockReason(reason);
      setNotes([]);
      setSearchQuery("");
      setActiveId(null);
      setDraftTitle("");
      setDraftContent("");
      setSyncStatus("idle");
      setEditorError(null);
      setLoadingNote(false);
      setAuthError(null);
    },
    [clearAutosaveTimer]
  );

  // Initial check + subscribe to `vault://locked` emitted by Rust backend.
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    (async () => {
      try {
        const present = await vaultExists();
        if (active) setExists(present);
      } catch (err) {
        if (active) setAuthError(parseVaultError(err).message);
      } finally {
        if (active) setCheckingVault(false);
      }
    })();

    onVaultLocked((payload) => {
      if (active) {
        wipeSensitiveState(payload.reason);
      }
    }).then((fn) => {
      if (active) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    return () => {
      active = false;
      clearAutosaveTimer();
      if (unlisten) unlisten();
    };
  }, [clearAutosaveTimer, wipeSensitiveState]);

  const persistCurrentDraft = useCallback(async () => {
    clearAutosaveTimer();
    const { id, title, content } = latestDraftRef.current;
    if (!id) return;
    if (!isDirtyRef.current) return;

    setSyncStatus("saving");
    setEditorError(null);
    try {
      const summary = await saveNote({ id, title, content });
      // Verify the vault was not locked while IPC was in flight.
      isDirtyRef.current = false;
      setSyncStatus("saved");
      setNotes((prev) => {
        const next = prev.filter((n) => n.id !== summary.id);
        next.unshift(summary);
        next.sort((a, b) => b.updatedAt - a.updatedAt);
        return next;
      });
    } catch (err) {
      const parsed = parseVaultError(err);
      if (parsed.code === "VaultLocked") {
        wipeSensitiveState("idle_timeout");
        return;
      }
      setSyncStatus("error");
      setEditorError(parsed.message);
    }
  }, [clearAutosaveTimer, wipeSensitiveState]);

  const scheduleAutosave = useCallback(() => {
    clearAutosaveTimer();
    isDirtyRef.current = true;
    setSyncStatus("dirty");
    autosaveTimerRef.current = window.setTimeout(() => {
      void persistCurrentDraft();
    }, AUTOSAVE_DEBOUNCE_MS);
  }, [clearAutosaveTimer, persistCurrentDraft]);

  const handleAuthSubmit = useCallback(
    async (passphrase: string) => {
      setAuthBusy(true);
      setAuthError(null);
      try {
        if (!exists) {
          await createVault(passphrase);
          setExists(true);
          setNotes([]);
        } else {
          const summaries = await unlockVault(passphrase);
          setNotes(summaries);
        }
        setLockReason(null);
        setIsUnlocked(true);
      } catch (err) {
        setAuthError(parseVaultError(err).message);
      } finally {
        setAuthBusy(false);
      }
    },
    [exists]
  );

  const handleSelectNote = useCallback(
    async (id: string) => {
      if (id === activeId) return;
      if (isDirtyRef.current) {
        await persistCurrentDraft();
      }
      setLoadingNote(true);
      setEditorError(null);
      try {
        const note = await getNote(id);
        setActiveId(note.id);
        setDraftTitle(note.title);
        setDraftContent(note.content);
        latestDraftRef.current = {
          id: note.id,
          title: note.title,
          content: note.content,
        };
        isDirtyRef.current = false;
        setSyncStatus("saved");
      } catch (err) {
        const parsed = parseVaultError(err);
        if (parsed.code === "VaultLocked") {
          wipeSensitiveState("idle_timeout");
          return;
        }
        setEditorError(parsed.message);
      } finally {
        setLoadingNote(false);
      }
    },
    [activeId, persistCurrentDraft, wipeSensitiveState]
  );

  const handleNewNote = useCallback(async () => {
    if (isDirtyRef.current) {
      await persistCurrentDraft();
    }
    setEditorError(null);
    setSyncStatus("saving");
    try {
      const summary = await saveNote({
        id: null,
        title: "Untitled Note",
        content: "",
      });
      setNotes((prev) => [summary, ...prev]);
      setActiveId(summary.id);
      setDraftTitle(summary.title);
      setDraftContent("");
      latestDraftRef.current = {
        id: summary.id,
        title: summary.title,
        content: "",
      };
      isDirtyRef.current = false;
      setSyncStatus("saved");
    } catch (err) {
      const parsed = parseVaultError(err);
      if (parsed.code === "VaultLocked") {
        wipeSensitiveState("idle_timeout");
        return;
      }
      setSyncStatus("error");
      setEditorError(parsed.message);
    }
  }, [persistCurrentDraft, wipeSensitiveState]);

  const handleDeleteNote = useCallback(
    async (id: string) => {
      clearAutosaveTimer();
      try {
        await deleteNote(id);
        setNotes((prev) => prev.filter((n) => n.id !== id));
        if (activeId === id) {
          isDirtyRef.current = false;
          latestDraftRef.current = { id: null, title: "", content: "" };
          setActiveId(null);
          setDraftTitle("");
          setDraftContent("");
          setSyncStatus("idle");
        }
      } catch (err) {
        const parsed = parseVaultError(err);
        if (parsed.code === "VaultLocked") {
          wipeSensitiveState("idle_timeout");
          return;
        }
        setEditorError(parsed.message);
      }
    },
    [activeId, clearAutosaveTimer, wipeSensitiveState]
  );

  const handleLock = useCallback(async () => {
    clearAutosaveTimer();
    try {
      await lockVault();
    } finally {
      wipeSensitiveState("manual");
    }
  }, [clearAutosaveTimer, wipeSensitiveState]);

  const handleTitleChange = useCallback(
    (title: string) => {
      setDraftTitle(title);
      latestDraftRef.current = { ...latestDraftRef.current, title };
      scheduleAutosave();
    },
    [scheduleAutosave]
  );

  const handleContentChange = useCallback(
    (content: string) => {
      setDraftContent(content);
      latestDraftRef.current = { ...latestDraftRef.current, content };
      scheduleAutosave();
    },
    [scheduleAutosave]
  );

  if (checkingVault) {
    return (
      <div className="flex h-full items-center justify-center bg-zinc-950 text-zinc-400">
        <Loader2 className="mr-2.5 h-4 w-4 animate-spin text-emerald-500" />
        <span className="text-sm">Opening local vault…</span>
      </div>
    );
  }

  if (!isUnlocked) {
    return (
      <LockScreen
        mode={exists ? "unlock" : "create"}
        lockReason={lockReason}
        error={authError}
        isBusy={authBusy}
        onSubmit={handleAuthSubmit}
        onClearError={() => setAuthError(null)}
      />
    );
  }

  return (
    <div className="flex h-full w-full overflow-hidden bg-zinc-950 text-zinc-100">
      <Sidebar
        notes={notes}
        selectedId={activeId}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        onSelectNote={(id) => void handleSelectNote(id)}
        onNewNote={() => void handleNewNote()}
        onDeleteNote={(id) => void handleDeleteNote(id)}
        onLock={() => void handleLock()}
      />

      {loadingNote ? (
        <div className="flex flex-1 items-center justify-center bg-zinc-900/35 text-zinc-400">
          <Loader2 className="mr-2.5 h-4 w-4 animate-spin text-emerald-500" />
          <span className="text-sm">Decrypting note…</span>
        </div>
      ) : activeId ? (
        <NoteEditor
          title={draftTitle}
          content={draftContent}
          syncStatus={syncStatus}
          errorMessage={editorError}
          onTitleChange={handleTitleChange}
          onContentChange={handleContentChange}
          onForceSave={() => void persistCurrentDraft()}
        />
      ) : (
        <main className="flex flex-1 flex-col items-center justify-center bg-zinc-900/35 px-8 text-center">
          <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-800 bg-zinc-900 text-emerald-400">
            <ShieldCheck className="h-6 w-6" strokeWidth={1.75} />
          </div>
          <h2 className="text-base font-semibold text-zinc-100">
            Your vault is unlocked
          </h2>
          <p className="mt-1.5 max-w-sm text-sm text-zinc-500">
            Select an encrypted note from the sidebar or create a new one. All
            keys stay strictly inside the Rust backend.
          </p>
          <button
            type="button"
            onClick={() => void handleNewNote()}
            className="mt-5 flex items-center gap-2 rounded-lg bg-emerald-600 px-4 py-2 text-xs font-medium text-white transition hover:bg-emerald-500"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={2.25} />
            Create Note
          </button>
        </main>
      )}
    </div>
  );
}
