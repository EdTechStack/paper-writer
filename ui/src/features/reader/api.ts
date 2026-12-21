/**
 * Public entry points of the reader for other features (library, notes,
 * citations, ⌘K): open a paper at a page / highlight. The route carries the
 * paper and mode; the page target is handed over here (consumed once).
 */
import { createEffect, createRoot, createSignal, untrack } from "solid-js";
import { router } from "~/shell/router";

export type ReaderTarget = {
  /** 0-based page. */
  page?: number;
  /** pt offset inside the page (scrolls it ~30 % down the viewport). */
  y?: number;
  /** Select this highlight (its margin card + pill). */
  highlightId?: string;
};

const pending = new Map<string, ReaderTarget>();

/**
 * The Manuscript Paper pane's pinned paper per project (null = follow the cursor). Lives outside the pane so it
 * survives switching right panes; the Notes pane pins the paper of the note you pick.
 */
export type PanePin = { citekey: string; page?: number };
const [panePins, setPanePins] = createSignal<Record<string, PanePin | null>>({});
export const panePin = (projectId: string): PanePin | null => panePins()[projectId] ?? null;
export function pinPanePaper(projectId: string, pin: PanePin | null) {
  setPanePins((p) => ({ ...p, [projectId]: pin }));
}
const key = (projectId: string, citekey: string) => `${projectId}\u0000${citekey}`;

/** Open the reader (02A, or 02B with `mode: "highlights"`) for a paper. Replaces the open-papers list. */
export function openPaper(projectId: string, citekey: string, target: ReaderTarget & { mode?: "paper" | "highlights" } = {}) {
  const { mode = "paper", ...t } = target;
  setOpenList({ projectId, citekeys: [citekey], origin: null });
  views.clear();
  if (t.page !== undefined || t.highlightId) pending.set(key(projectId, citekey), t);
  router.navigate({ kind: "reader", projectId, citekey, mode });
}

// ── Open papers (02A title popup "Open papers · N", ‹ 1 of N ›) ──────────────

/** The ordered list of papers open in the reader (Library Select mode → Open). */
export type OpenPapers = { projectId: string; citekeys: string[]; /** "Opened together from the Library". */ origin: string | null };
/** What each open paper keeps while you switch between them. */
export type PaperView = { page: number; zoom: number; y?: number };

const [openList, setOpenList] = createSignal<OpenPapers | null>(null);
const views = new Map<string, PaperView>();
export { openList };

/**
 * Open several papers as one ordered list in the reader (Library batch "Open"):
 * shows the first; ‹ › / ⌃⇥ switch, ⌘W closes the current one. Each keeps its
 * page and zoom. Leaving the reader clears the list.
 */
export function openPapers(projectId: string, citekeys: readonly string[], opts: { origin?: string } = {}) {
  const keys = [...new Set(citekeys)];
  if (!keys.length) return;
  views.clear();
  setOpenList({ projectId, citekeys: keys, origin: opts.origin ?? "Opened together from the Library" });
  router.navigate({ kind: "reader", projectId, citekey: keys[0]!, mode: "paper" });
}

/** Remember where a paper was (the reader calls this when it switches away / unmounts). */
export function saveView(citekey: string, v: PaperView) {
  views.set(citekey, v);
}
/** The kept page/zoom of an open paper (if it was shown before). */
export function savedView(citekey: string): PaperView | undefined {
  return views.get(citekey);
}

/** Show another paper of the open list (keeps the history entry: switching is not navigation). */
export function switchPaper(citekey: string) {
  const l = openList();
  const cur = router.current();
  if (!l || !l.citekeys.includes(citekey) || cur.kind !== "reader") return;
  router.navigate({ kind: "reader", projectId: l.projectId, citekey, mode: cur.mode }, { replace: true });
}

/** Next (+1) / previous (−1) paper of the list, wrapping around (⌃⇥ / ⌃⇧⇥). */
export function stepPaper(dir: 1 | -1) {
  const l = openList();
  const cur = router.current();
  if (!l || l.citekeys.length < 2 || cur.kind !== "reader") return;
  const i = l.citekeys.indexOf(cur.citekey);
  const n = l.citekeys.length;
  switchPaper(l.citekeys[(i + dir + n) % n]!);
}

/** ⌘W: close the current paper; the last one goes back to where the reader was opened from. */
export function closeCurrentPaper() {
  const l = openList();
  const cur = router.current();
  if (cur.kind !== "reader") return;
  const keys = l?.citekeys ?? [cur.citekey];
  const i = keys.indexOf(cur.citekey);
  const rest = keys.filter((k) => k !== cur.citekey);
  views.delete(cur.citekey);
  if (!rest.length || !l) {
    setOpenList(null);
    if (router.canBack()) router.back();
    else router.navigate({ kind: "project", projectId: cur.projectId, view: "library" }, { replace: true });
    return;
  }
  setOpenList({ ...l, citekeys: rest });
  router.navigate({ kind: "reader", projectId: l.projectId, citekey: rest[Math.min(i, rest.length - 1)]!, mode: cur.mode }, { replace: true });
}

// Leaving the reader clears the list (and the kept positions).
createRoot(() =>
  createEffect(() => {
    if (router.current().kind !== "reader" && untrack(openList)) {
      setOpenList(null);
      views.clear();
    }
  }),
);

/** The reader takes its pending target (if any) when it mounts. */
export function takeReaderTarget(projectId: string, citekey: string): ReaderTarget | undefined {
  const k = key(projectId, citekey);
  const t = pending.get(k);
  pending.delete(k);
  return t;
}

/** The mounted full-window reader (deep links drive its state; `null` when closed). */
export let activeReader: { state: import("./state").ReaderState; citekey: string; store: import("./store").PaperStore } | null = null;
export function setActiveReader(r: typeof activeReader) {
  activeReader = r;
}

// ── Deep links: wait for lazy views to mount (their ready gates register on mount) ──
const mountWaiters = new Map<string, Array<() => void>>();
const mountedKeys = new Set<string>();

/** Called by a lazily loaded view once it is mounted. */
export function markMounted(key: string) {
  mountedKeys.add(key);
  for (const r of mountWaiters.get(key) ?? []) r();
  mountWaiters.delete(key);
}

/** Resolves once `markMounted(key)` ran (or after `timeoutMs`). */
export function whenMounted(key: string, timeoutMs = 8000): Promise<void> {
  if (mountedKeys.has(key)) return Promise.resolve();
  return new Promise((resolve) => {
    const list = mountWaiters.get(key) ?? [];
    list.push(resolve);
    mountWaiters.set(key, list);
    setTimeout(resolve, timeoutMs);
  });
}

/** Set a target for a reader that is already open (Highlights "Show in paper"). */
export function setReaderTarget(projectId: string, citekey: string, t: ReaderTarget) {
  pending.set(key(projectId, citekey), t);
}
