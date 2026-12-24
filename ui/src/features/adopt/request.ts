/**
 * Open state of the two 6b sheets (Set up LaTeX project, Import from Overleaf).
 * Kept in a light module so `features/projects` can open the Set up sheet
 * without importing the sheet components (Issue 5 perf).
 */
import { createSignal } from "solid-js";
import type { AdoptDetection, OverleafTokenState } from "~/ipc/client";

export type AdoptRequest = {
  detection: AdoptDetection;
  /** Folder created by an Overleaf import: deleted when the sheet is cancelled. */
  discardPath: string | null;
  /** Deep link (00N-tex-mains): open the Main file pop-up on mount. */
  openMainSelect?: boolean;
  /** Deep link (00N-tex-nomain): show the no-main state. */
  noMain?: boolean;
};

const [adopt, setAdopt] = createSignal<AdoptRequest | null>(null);
export { adopt as adoptRequest };

export function openAdoptSheet(request: AdoptRequest) {
  setAdopt(request);
}

export function closeAdoptSheet() {
  setAdopt(null);
}

// ── Import from Overleaf ─────────────────────────────────────────────────────

export type OverleafTab = "zip" | "git";

export type OverleafPhase =
  | { kind: "idle" }
  | { kind: "copying"; title: string; bytes: number | null; total: number | null };

export type OverleafErrorField = "link" | "token" | "zip" | "general";

/** Deep-link seed (snapshots only); production opens with no seed. */
export type OverleafSeed = {
  tab?: OverleafTab;
  url?: string;
  token?: string;
  remember?: boolean;
  tokenSaved?: boolean;
  /** Deep-link fixture: where the saved Overleaf token lives (production asks the backend). */
  tokenState?: OverleafTokenState;
  phase?: OverleafPhase;
  zipName?: string;
  error?: { field: OverleafErrorField; message: string } | null;
};

const [overleaf, setOverleaf] = createSignal<{ open: boolean; seed: OverleafSeed | null }>({
  open: false,
  seed: null,
});
export const overleafOpen = () => overleaf().open;
export const overleafSeed = () => overleaf().seed;

export function openOverleafSheet(seed: OverleafSeed | null = null) {
  setOverleaf({ open: true, seed });
}

export function closeOverleafSheet() {
  setOverleaf({ open: false, seed: null });
}
