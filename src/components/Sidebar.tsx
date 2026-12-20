import { useState } from "react";
import {
  Lock,
  Plus,
  Search,
  Shield,
  Trash2,
  X,
} from "lucide-react";
import type { NoteSummary } from "../types/vault";

interface SidebarProps {
  notes: NoteSummary[];
  selectedId: string | null;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onSelectNote: (id: string) => void;
  onNewNote: () => void;
  onDeleteNote: (id: string) => void;
  onLock: () => void;
}

function formatTimestamp(ms: number): string {
  const diff = Date.now() - ms;
  if (diff < 60_000) return "Just now";
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h ago`;
  const date = new Date(ms);
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function Sidebar({
  notes,
  selectedId,
  searchQuery,
  onSearchChange,
  onSelectNote,
  onNewNote,
  onDeleteNote,
  onLock,
}: SidebarProps) {
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  const trimmed = searchQuery.trim().toLowerCase();
  const filtered = trimmed
    ? notes.filter(
        (n) =>
          n.title.toLowerCase().includes(trimmed) ||
          n.preview.toLowerCase().includes(trimmed)
      )
    : notes;

  return (
    <aside className="flex h-full w-72 shrink-0 flex-col border-r border-zinc-800/80 bg-zinc-950">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-zinc-800/80 px-4 py-3.5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg border border-emerald-500/25 bg-emerald-500/10 text-emerald-400">
            <Shield className="h-4 w-4" strokeWidth={2} />
          </div>
          <span className="text-sm font-semibold tracking-tight text-zinc-100">
            Aegis Vault
          </span>
        </div>

        <button
          type="button"
          onClick={onLock}
          title="Lock vault and wipe key from memory"
          className="flex items-center gap-1.5 rounded-md border border-zinc-800 bg-zinc-900 px-2.5 py-1.5 text-xs font-medium text-zinc-300 transition hover:border-zinc-700 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <Lock className="h-3.5 w-3.5" />
          <span>Lock</span>
        </button>
      </div>

      {/* Actions & Search */}
      <div className="space-y-2.5 border-b border-zinc-800/70 p-3">
        <button
          type="button"
          onClick={onNewNote}
          className="flex w-full items-center justify-center gap-2 rounded-lg bg-emerald-600/90 px-3 py-2 text-xs font-medium text-white transition hover:bg-emerald-500"
        >
          <Plus className="h-3.5 w-3.5" strokeWidth={2.25} />
          <span>New Note</span>
        </button>

        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder="Search notes…"
            className="w-full rounded-lg border border-zinc-800/90 bg-zinc-900/70 py-1.5 pr-7 pl-8 text-xs text-zinc-200 placeholder-zinc-500 transition outline-none focus:border-emerald-500/50 focus:bg-zinc-900"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => onSearchChange("")}
              aria-label="Clear search"
              className="absolute top-1/2 right-2 -translate-y-1/2 text-zinc-500 hover:text-zinc-300"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Note List */}
      <div className="flex-1 overflow-y-auto px-2 py-2">
        {filtered.length === 0 ? (
          <div className="px-3 py-10 text-center">
            <p className="text-xs text-zinc-500">
              {notes.length === 0
                ? "No encrypted notes yet."
                : "No notes match your search."}
            </p>
          </div>
        ) : (
          <ul className="space-y-1">
            {filtered.map((note) => {
              const active = note.id === selectedId;
              const confirming = confirmDeleteId === note.id;

              return (
                <li key={note.id} className="group relative">
                  <button
                    type="button"
                    onClick={() => {
                      setConfirmDeleteId(null);
                      onSelectNote(note.id);
                    }}
                    className={`w-full rounded-lg px-3 py-2.5 text-left transition ${
                      active
                        ? "bg-zinc-800/80 text-zinc-100 ring-1 ring-zinc-700/80"
                        : "text-zinc-300 hover:bg-zinc-900"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2 pr-6">
                      <p className="truncate text-[13px] font-medium text-zinc-100">
                        {note.title || "Untitled Note"}
                      </p>
                    </div>
                    <p className="mt-1 truncate text-xs text-zinc-500">
                      {note.preview || "Empty note"}
                    </p>
                    <p className="mt-1.5 text-[10px] font-medium tracking-wide text-zinc-500 uppercase">
                      {formatTimestamp(note.updatedAt)}
                    </p>
                  </button>

                  {confirming ? (
                    <div className="absolute top-2 right-2 flex items-center gap-1 rounded-md border border-rose-500/30 bg-zinc-950 px-1.5 py-0.5 shadow-lg">
                      <button
                        type="button"
                        onClick={() => {
                          setConfirmDeleteId(null);
                          onDeleteNote(note.id);
                        }}
                        className="text-[10px] font-semibold text-rose-400 hover:text-rose-300"
                      >
                        Delete
                      </button>
                      <span className="text-zinc-700">|</span>
                      <button
                        type="button"
                        onClick={() => setConfirmDeleteId(null)}
                        className="text-[10px] text-zinc-400 hover:text-zinc-200"
                      >
                        No
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      title="Delete note"
                      onClick={(e) => {
                        e.stopPropagation();
                        setConfirmDeleteId(note.id);
                      }}
                      className="absolute top-2.5 right-2 rounded p-1 text-zinc-600 opacity-0 transition group-hover:opacity-100 hover:bg-zinc-800 hover:text-rose-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>

      {/* Footer status */}
      <div className="flex items-center justify-between border-t border-zinc-800/80 px-4 py-2.5 text-[11px] text-zinc-500">
        <span className="flex items-center gap-1.5">
          <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
          Encrypted locally
        </span>
        <span>5m auto-lock</span>
      </div>
    </aside>
  );
}
