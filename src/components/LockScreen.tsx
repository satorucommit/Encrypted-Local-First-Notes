import { useState, type FormEvent } from "react";
import {
  AlertCircle,
  Eye,
  EyeOff,
  Loader2,
  Lock,
  ShieldCheck,
} from "lucide-react";

interface LockScreenProps {
  mode: "create" | "unlock";
  lockReason: "idle_timeout" | "manual" | null;
  error: string | null;
  isBusy: boolean;
  onSubmit: (passphrase: string) => Promise<void>;
  onClearError: () => void;
}

export function LockScreen({
  mode,
  lockReason,
  error,
  isBusy,
  onSubmit,
  onClearError,
}: LockScreenProps) {
  const [passphrase, setPassphrase] = useState("");
  const [confirmPassphrase, setConfirmPassphrase] = useState("");
  const [showPassphrase, setShowPassphrase] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  const isCreate = mode === "create";
  const displayError = localError ?? error;

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setLocalError(null);
    onClearError();

    if (!passphrase) {
      setLocalError("Please enter a passphrase.");
      return;
    }

    if (isCreate && passphrase !== confirmPassphrase) {
      setLocalError("Passphrases do not match.");
      return;
    }

    const secret = passphrase;
    // Clear React state immediately before invoking IPC.
    setPassphrase("");
    setConfirmPassphrase("");
    await onSubmit(secret);
  }

  return (
    <div className="relative flex h-full w-full items-center justify-center overflow-hidden bg-zinc-950 px-6">
      {/* Subtle ambient background glow */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute top-1/3 left-1/2 h-[420px] w-[420px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-emerald-500/8 blur-3xl"
      />

      <div className="relative w-full max-w-md rounded-2xl border border-zinc-800/90 bg-zinc-900/75 p-8 shadow-2xl shadow-black/60 backdrop-blur-sm">
        <div className="mb-7 flex flex-col items-center text-center">
          <div className="mb-4 flex h-12 w-12 items-center justify-center rounded-xl border border-emerald-500/25 bg-emerald-500/10 text-emerald-400">
            {isCreate ? (
              <ShieldCheck className="h-6 w-6" strokeWidth={1.75} />
            ) : (
              <Lock className="h-6 w-6" strokeWidth={1.75} />
            )}
          </div>
          <h1 className="text-xl font-semibold tracking-tight text-zinc-100">
            {isCreate ? "Create Encrypted Vault" : "Unlock Aegis Vault"}
          </h1>
          <p className="mt-1.5 text-sm leading-relaxed text-zinc-400">
            {isCreate
              ? "Choose a strong master passphrase. It never leaves this device and cannot be recovered if lost."
              : "Enter your master passphrase to derive your key and decrypt your local notes."}
          </p>
        </div>

        {!isCreate && lockReason === "idle_timeout" && !displayError && (
          <div className="mb-5 flex items-center gap-2.5 rounded-lg border border-amber-500/20 bg-amber-500/10 px-3.5 py-2.5 text-xs text-amber-200">
            <Lock className="h-3.5 w-3.5 shrink-0 text-amber-400" />
            <span>Vault auto-locked after inactivity. In-memory data wiped.</span>
          </div>
        )}

        {displayError && (
          <div
            role="alert"
            className="mb-5 flex items-start gap-2.5 rounded-lg border border-rose-500/25 bg-rose-500/10 px-3.5 py-2.5 text-xs text-rose-200"
          >
            <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-rose-400" />
            <span>{displayError}</span>
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          <div>
            <label
              htmlFor="vault-passphrase"
              className="mb-1.5 block text-xs font-medium tracking-wide text-zinc-400 uppercase"
            >
              Master Passphrase
            </label>
            <div className="relative">
              <input
                id="vault-passphrase"
                type={showPassphrase ? "text" : "password"}
                value={passphrase}
                onChange={(e) => {
                  setPassphrase(e.target.value);
                  if (localError) setLocalError(null);
                  if (error) onClearError();
                }}
                autoFocus
                autoComplete={isCreate ? "new-password" : "current-password"}
                spellCheck={false}
                placeholder={isCreate ? "Enter a strong passphrase" : "Enter passphrase"}
                disabled={isBusy}
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950/90 py-2.5 pr-10 pl-3.5 text-sm text-zinc-100 placeholder-zinc-600 transition outline-none focus:border-emerald-500/60 focus:ring-2 focus:ring-emerald-500/20 disabled:opacity-50"
              />
              <button
                type="button"
                tabIndex={-1}
                onClick={() => setShowPassphrase((v) => !v)}
                aria-label={showPassphrase ? "Hide passphrase" : "Show passphrase"}
                className="absolute inset-y-0 right-0 flex items-center px-3 text-zinc-500 transition hover:text-zinc-300"
              >
                {showPassphrase ? (
                  <EyeOff className="h-4 w-4" />
                ) : (
                  <Eye className="h-4 w-4" />
                )}
              </button>
            </div>
          </div>

          {isCreate && (
            <div>
              <label
                htmlFor="vault-passphrase-confirm"
                className="mb-1.5 block text-xs font-medium tracking-wide text-zinc-400 uppercase"
              >
                Confirm Passphrase
              </label>
              <input
                id="vault-passphrase-confirm"
                type={showPassphrase ? "text" : "password"}
                value={confirmPassphrase}
                onChange={(e) => {
                  setConfirmPassphrase(e.target.value);
                  if (localError) setLocalError(null);
                }}
                autoComplete="new-password"
                spellCheck={false}
                placeholder="Re-enter passphrase"
                disabled={isBusy}
                className="w-full rounded-lg border border-zinc-800 bg-zinc-950/90 px-3.5 py-2.5 text-sm text-zinc-100 placeholder-zinc-600 transition outline-none focus:border-emerald-500/60 focus:ring-2 focus:ring-emerald-500/20 disabled:opacity-50"
              />
              {passphrase.length > 0 && passphrase.length < 12 && (
                <p className="mt-1.5 text-xs text-amber-400/90">
                  Tip: Passphrases of 12+ characters provide stronger brute-force resistance.
                </p>
              )}
            </div>
          )}

          <button
            type="submit"
            disabled={isBusy}
            className="mt-2 flex w-full items-center justify-center gap-2 rounded-lg bg-emerald-600 px-4 py-2.5 text-sm font-medium text-white transition hover:bg-emerald-500 focus:ring-2 focus:ring-emerald-500/40 focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
          >
            {isBusy ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin" />
                <span>{isCreate ? "Deriving key & creating vault…" : "Deriving key…"}</span>
              </>
            ) : (
              <span>{isCreate ? "Create Vault" : "Unlock Vault"}</span>
            )}
          </button>
        </form>

        <div className="mt-6 flex items-center justify-center gap-2 border-t border-zinc-800/70 pt-4 text-[11px] font-medium tracking-wide text-zinc-500">
          <ShieldCheck className="h-3.5 w-3.5 text-emerald-500/80" />
          <span>Argon2id · XChaCha20-Poly1305 · Local-First</span>
        </div>
      </div>
    </div>
  );
}
