/**
 * Uncaught UI errors → crash log (Issue 5 §5). The Rust side writes a JSON
 * report under `~/Library/Logs/Paper Writer/crash/` for the log only: UI errors
 * never show the crash banner (owner review 5 #8). Duplicates are suppressed in Rust.
 */
import { call, commands, inTauri } from "~/ipc/client";

let installed = false;

/** A benign browser warning, not a crash (fires when a resize observer loops). */
const IGNORED = /ResizeObserver loop/;

export function installErrorReporting(): void {
  if (installed || !inTauri) return;
  installed = true;
  window.addEventListener("error", (event) => {
    const message = event.message || String(event.error ?? "Uncaught error");
    if (IGNORED.test(message)) return;
    void reportError(message, event.error?.stack);
  });
  window.addEventListener("unhandledrejection", (event) => {
    const reason = event.reason;
    const message = reason instanceof Error ? reason.message : String(reason);
    if (IGNORED.test(message)) return;
    void reportError(`Unhandled rejection: ${message}`, reason instanceof Error ? reason.stack : undefined);
  });
}

/** Send one UI error to the backend. Exported for the vitest. */
export function reportError(message: string, stack?: string) {
  return call(commands.crashReportUi(message, stack ?? null)).catch(() => {
    // Reporting must never throw into the error path.
    return { ok: false as const, error: { kind: "Internal" as const, message, detail: null } };
  });
}
