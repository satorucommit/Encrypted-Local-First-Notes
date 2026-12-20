import { useState, type ReactNode } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Eye,
  Loader2,
  PenLine,
  ShieldCheck,
} from "lucide-react";
import type { SyncStatus } from "../types/vault";

interface NoteEditorProps {
  title: string;
  content: string;
  syncStatus: SyncStatus;
  errorMessage: string | null;
  onTitleChange: (title: string) => void;
  onContentChange: (content: string) => void;
  onForceSave: () => void;
}

/** Render inline markdown safely as React nodes (never uses dangerouslySetInnerHTML). */
function renderInline(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const pattern = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*)/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = pattern.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith("`")) {
      nodes.push(
        <code
          key={key++}
          className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[0.9em] text-emerald-300"
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (token.startsWith("**")) {
      nodes.push(
        <strong key={key++} className="font-semibold text-zinc-100">
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith("*")) {
      nodes.push(
        <em key={key++} className="italic text-zinc-200">
          {token.slice(1, -1)}
        </em>
      );
    }
    lastIndex = pattern.lastIndex;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }
  return nodes;
}

function MarkdownPreview({ content }: { content: string }) {
  const lines = content.split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;
  let key = 0;

  while (i < lines.length) {
    const line = lines[i];

    if (line.trimStart().startsWith("```")) {
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trimStart().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      blocks.push(
        <pre
          key={key++}
          className="my-4 overflow-x-auto rounded-lg border border-zinc-800 bg-zinc-900 p-4 font-mono text-xs leading-relaxed text-zinc-200"
        >
          <code>{codeLines.join("\n")}</code>
        </pre>
      );
      i++;
      continue;
    }

    if (line.startsWith("### ")) {
      blocks.push(
        <h3 key={key++} className="mt-5 mb-2 text-base font-semibold text-zinc-100">
          {renderInline(line.slice(4))}
        </h3>
      );
    } else if (line.startsWith("## ")) {
      blocks.push(
        <h2 key={key++} className="mt-6 mb-2.5 text-lg font-semibold text-zinc-100">
          {renderInline(line.slice(3))}
        </h2>
      );
    } else if (line.startsWith("# ")) {
      blocks.push(
        <h1 key={key++} className="mt-6 mb-3 text-2xl font-bold tracking-tight text-zinc-100">
          {renderInline(line.slice(2))}
        </h1>
      );
    } else if (line.startsWith("> ")) {
      blocks.push(
        <blockquote
          key={key++}
          className="my-3 border-l-2 border-emerald-500/50 pl-4 text-sm italic text-zinc-400"
        >
          {renderInline(line.slice(2))}
        </blockquote>
      );
    } else if (line.startsWith("- ") || line.startsWith("* ")) {
      const items: string[] = [];
      while (i < lines.length && (lines[i].startsWith("- ") || lines[i].startsWith("* "))) {
        items.push(lines[i].slice(2));
        i++;
      }
      blocks.push(
        <ul key={key++} className="my-3 list-disc space-y-1.5 pl-5 text-sm text-zinc-300">
          {items.map((item, idx) => (
            <li key={idx}>{renderInline(item)}</li>
          ))}
        </ul>
      );
      continue;
    } else if (line.trim() === "") {
      blocks.push(<div key={key++} className="h-3" />);
    } else {
      blocks.push(
        <p key={key++} className="my-1.5 text-sm leading-7 text-zinc-300">
          {renderInline(line)}
        </p>
      );
    }
    i++;
  }

  return (
    <div className="mx-auto max-w-3xl px-8 py-6">
      {content.trim() ? (
        blocks
      ) : (
        <p className="text-sm text-zinc-600 italic">Nothing to preview yet.</p>
      )}
    </div>
  );
}

function StatusBadge({
  status,
  onForceSave,
}: {
  status: SyncStatus;
  onForceSave: () => void;
}) {
  if (status === "saving") {
    return (
      <span className="flex items-center gap-1.5 text-xs text-zinc-400">
        <Loader2 className="h-3.5 w-3.5 animate-spin text-emerald-400" />
        Encrypting…
      </span>
    );
  }
  if (status === "dirty") {
    return (
      <button
        type="button"
        onClick={onForceSave}
        className="flex items-center gap-1.5 text-xs text-amber-400 transition hover:text-amber-300"
      >
        <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />
        Unsaved
      </button>
    );
  }
  if (status === "error") {
    return (
      <button
        type="button"
        onClick={onForceSave}
        className="flex items-center gap-1.5 text-xs text-rose-400 transition hover:text-rose-300"
      >
        <AlertTriangle className="h-3.5 w-3.5" />
        Save failed — retry
      </button>
    );
  }
  return (
    <span className="flex items-center gap-1.5 text-xs text-emerald-400/90">
      <CheckCircle2 className="h-3.5 w-3.5" />
      Encrypted &amp; saved
    </span>
  );
}

export function NoteEditor({
  title,
  content,
  syncStatus,
  errorMessage,
  onTitleChange,
  onContentChange,
  onForceSave,
}: NoteEditorProps) {
  const [mode, setMode] = useState<"edit" | "preview">("edit");

  const wordCount = content.trim() ? content.trim().split(/\s+/).length : 0;

  return (
    <main className="flex h-full min-w-0 flex-1 flex-col bg-zinc-900/35">
      {/* Top toolbar */}
      <div className="flex items-center justify-between border-b border-zinc-800/80 px-6 py-3">
        <div className="flex items-center gap-1 rounded-lg border border-zinc-800 bg-zinc-950/70 p-0.5">
          <button
            type="button"
            onClick={() => setMode("edit")}
            className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
              mode === "edit"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            <PenLine className="h-3 w-3" />
            Write
          </button>
          <button
            type="button"
            onClick={() => setMode("preview")}
            className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
              mode === "preview"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            <Eye className="h-3 w-3" />
            Preview
          </button>
        </div>

        <StatusBadge status={syncStatus} onForceSave={onForceSave} />
      </div>

      {errorMessage && (
        <div className="border-b border-rose-500/20 bg-rose-500/10 px-6 py-2 text-xs text-rose-200">
          {errorMessage}
        </div>
      )}

      {/* Editor surface */}
      <div className="flex flex-1 flex-col overflow-y-auto">
        <div className="mx-auto w-full max-w-3xl px-8 pt-8">
          <input
            type="text"
            value={title}
            onChange={(e) => onTitleChange(e.target.value)}
            placeholder="Untitled Note"
            className="w-full bg-transparent text-2xl font-bold tracking-tight text-zinc-100 placeholder-zinc-600 outline-none"
          />
          <div className="mt-4 border-b border-zinc-800/70" />
        </div>

        {mode === "edit" ? (
          <div className="mx-auto flex w-full max-w-3xl flex-1 flex-col px-8 py-5">
            <textarea
              value={content}
              onChange={(e) => onContentChange(e.target.value)}
              onKeyDown={(e) => {
                if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
                  e.preventDefault();
                  onForceSave();
                }
              }}
              placeholder="Write in Markdown… (encrypted automatically with XChaCha20-Poly1305)"
              spellCheck={true}
              className="w-full flex-1 resize-none bg-transparent font-mono text-[13.5px] leading-7 text-zinc-200 placeholder-zinc-600 outline-none"
            />
          </div>
        ) : (
          <MarkdownPreview content={content} />
        )}
      </div>

      {/* Footer */}
      <div className="flex items-center justify-between border-t border-zinc-800/70 px-6 py-2 text-[11px] text-zinc-500">
        <span className="flex items-center gap-1.5">
          <ShieldCheck className="h-3.5 w-3.5 text-emerald-500/70" />
          Zero-knowledge local storage · Ctrl+S to save now
        </span>
        <span>
          {wordCount} {wordCount === 1 ? "word" : "words"} · {content.length} chars
        </span>
      </div>
    </main>
  );
}
