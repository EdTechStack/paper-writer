import type { AppError } from "~/ipc/client";
import type { Result } from "~/ipc/client";

/**
 * Optimistic mutation (overview §6): apply the change to the store first, then
 * invoke Rust; on error roll back and report it inline (never `alert()`).
 *
 *   await optimistic(
 *     () => { const prev = p.status; setProjects(..., "status", "submitted"); return () => setProjects(..., "status", prev); },
 *     () => call(commands.projectsSetStatus(id, "submitted")),
 *     (e) => setError(e.message),
 *   );
 *
 * `apply` returns the undo function.
 */
export async function optimistic<T>(
  apply: () => () => void,
  run: () => Promise<Result<T>>,
  onError?: (error: AppError) => void,
): Promise<Result<T>> {
  const undo = apply();
  const r = await run();
  if (!r.ok) {
    undo();
    onError?.(r.error);
  }
  return r;
}
