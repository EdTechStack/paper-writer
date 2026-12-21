/**
 * Per-keystroke `palette_search` (Issue 3 §8, Issue 5 §3.1).
 *
 * One IPC call per query: the backend already fans out to Papers, Highlights,
 * Notes, Manuscript, Projects and Actions in parallel and merges them
 * (`search::merge`, top 3 per section), so streaming per section only added five
 * round-trips — 28 ms p95 per keystroke, over the 16 ms budget. A stale response
 * (an older query answered late) is dropped instead of replacing newer rows;
 * previous rows stay visible until the next response lands (typing never blanks).
 */
import { batch, createSignal } from "solid-js";
import {
  call,
  commands,
  type PaletteResults,
  type PaletteSection,
  type Result,
} from "~/ipc/client";
import { router } from "~/shell/router";

export type SearchFn = (query: string, scope?: PaletteSection | null) => Promise<Result<PaletteResults>>;

/** The open project scopes Papers/Highlights/Notes/Manuscript (Issue 3); home = all projects. */
export function currentProjectId(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

export const defaultSearch: SearchFn = (q, scope = null) =>
  call(commands.paletteSearch(q, currentProjectId(), scope ?? null));

export function createPaletteSearch(search: SearchFn = defaultSearch) {
  const [results, setResults] = createSignal<PaletteResults | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [pending, setPending] = createSignal(0);
  let seq = 0;
  let applied = 0;

  function run(query: string, scope: PaletteSection | null = null): Promise<void> {
    const mine = ++seq;
    setPending((n) => n + 1);
    return search(query, scope).then((r) => {
      setPending((n) => n - 1);
      if (mine <= applied) return; // stale: a newer response is already shown
      applied = mine;
      if (r.ok) {
        batch(() => {
          setResults(r.data);
          setError(null);
        });
      } else if (r.error.kind !== "Cancelled") {
        setError(r.error.message);
      }
    });
  }

  return {
    run,
    results,
    error,
    /** True once the first response (or error) arrived. */
    loaded: () => results() !== null || error() !== null,
    /** True while the call has not been answered yet. */
    busy: () => pending() > 0,
  };
}
