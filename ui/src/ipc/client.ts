/**
 * Thin wrapper over the generated bindings (overview §6). Commands never throw
 * for domain errors: they resolve to `Result<T>`. Use `unwrap` only where an
 * error is truly unexpected (it throws an `IpcError`), otherwise render the
 * error inline (never `alert()`).
 */
import { commands, type AppError } from "./bindings";

export { commands, events } from "./bindings";
export type * from "./bindings";

export type Result<T> = { ok: true; data: T } | { ok: false; error: AppError };

export class IpcError extends Error {
  constructor(public readonly error: AppError) {
    super(error.message);
  }
}

type Raw<T> = Promise<{ status: "ok"; data: T } | { status: "error"; error: AppError }>;

export async function call<T>(p: Raw<T>): Promise<Result<T>> {
  try {
    const r = await p;
    return r.status === "ok" ? { ok: true, data: r.data } : { ok: false, error: r.error };
  } catch (e) {
    // Framework-level failures (unknown command, bad args, no Tauri) reject with a string/Error.
    return { ok: false, error: { kind: "Internal", message: String(e instanceof Error ? e.message : e), detail: null } };
  }
}

export async function unwrap<T>(p: Raw<T>): Promise<T> {
  const r = await call(p);
  if (!r.ok) throw new IpcError(r.error);
  return r.data;
}

/** True inside the Tauri webview (false in vitest / plain browser). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export { commands as ipc };
