/**
 * History state per project + area (kept across visits so the list paints
 * instantly on revisit), the selection / comparison, the sidebar badge and the
 * editor "changed since last version" dots.
 */
import { batch, createRoot } from "solid-js";
import { createStore, produce } from "solid-js/store";
import { events, inTauri, type BackupStatusEvent } from "~/ipc/client";
import { setProjectNav } from "~/shell/projectNav";
import { api, type TimelinePage } from "./api";
import { backupView, defaultBase, orderPair, type BackupView, type HistoryEntry, type HistoryArea } from "./model";

export type ListState = {
  entries: HistoryEntry[];
  next: string | null;
  loading: boolean;
  /** First page arrived (or failed). */
  loaded: boolean;
  error: string | null;
  versions: string | null;
};

type ProjectState = {
  area: HistoryArea;
  lists: Partial<Record<HistoryArea, ListState>>;
  latest: number | null;
  backup: BackupView | null;
  /** Selected row (compare target). */
  selected: string | null;
  /** Explicit base (⌘-click or base picker); `null` = the row's previous version. */
  base: string | null;
  /** A base outside the current filtered list (e.g. v22 for the Papers area). */
  baseEntry: HistoryEntry | null;
  expanded: string[];
  /** 05I deep link opens Writing in Source. */
  writingMode: "rendered" | "source";
  /** 05K-loading deep link: the first page never resolves, so the skeleton is the state. */
  skeleton: boolean;
  /** 05A-tex-preparing: hold the quiet first-open state (plain page + pill). */
  holdPreparing: boolean;
  /** 05A-tex-unmarked: open on the part latexdiff could not mark. */
  focusUnmarked: boolean;
  /** Deep links: the pair to select when the first page arrives (no transient autosave pair). */
  screenPair: { target: string; base: string } | null;
};

const [state, setState] = createStore<Record<string, ProjectState>>({});

const blank = (): ProjectState => ({
  area: "writing",
  lists: {},
  latest: null,
  backup: null,
  selected: null,
  base: null,
  baseEntry: null,
  expanded: [],
  writingMode: "rendered",
  skeleton: false,
  holdPreparing: false,
  focusUnmarked: false,
  screenPair: null,
});

function ensure(projectId: string): ProjectState {
  if (!state[projectId]) setState(projectId, blank());
  return state[projectId]!;
}

export const historyState = (projectId: string): ProjectState | undefined => state[projectId];

export const holdPreparingOf = (projectId: string): boolean => !!state[projectId]?.holdPreparing;
export const focusUnmarkedOf = (projectId: string): boolean => !!state[projectId]?.focusUnmarked;

/** 05A-tex-preparing: show the unmarked page and the quiet pill for the snapshot. */
export function holdPreparingForScreen(projectId: string) {
  ensure(projectId);
  setState(projectId, { holdPreparing: true, focusUnmarked: false });
}

/** 05A-tex-unmarked: open the pages of the part without marks. */
export function focusUnmarkedForScreen(projectId: string) {
  ensure(projectId);
  setState(projectId, { focusUnmarked: true, holdPreparing: false });
}

/** Deep links: pick this base/target as soon as the first history page arrives. */
export function setScreenPair(projectId: string, target: string, base: string) {
  ensure(projectId);
  setState(projectId, { screenPair: { target, base } });
}

export function listOf(projectId: string, area?: HistoryArea): ListState | undefined {
  const p = state[projectId];
  return p?.lists[area ?? p.area];
}

const emptyList = (): ListState => ({ entries: [], next: null, loading: false, loaded: false, error: null, versions: null });

function applyPage(projectId: string, page: TimelinePage) {
  setState(projectId, { latest: page.latest });
  if (page.latest != null) setProjectNav("counts", "history", `v${page.latest}`);
}

/** In-flight first pages: a second caller awaits the same request (deep links). */
const inflight = new Map<string, Promise<void>>();

/** Load (or reload) the first page of the current area. Keeps cached rows visible while loading. */
export function loadHistory(
  projectId: string,
  opts: { area?: HistoryArea; force?: boolean; autoSelect?: boolean } = {},
): Promise<void> {
  const p = ensure(projectId);
  const area = opts.area ?? p.area;
  const key = `${projectId}:${area}`;
  const running = inflight.get(key);
  if (running) return running;
  const task = doLoadHistory(projectId, area, opts.force, opts.autoSelect ?? true).finally(() => inflight.delete(key));
  inflight.set(key, task);
  return task;
}

async function doLoadHistory(projectId: string, area: HistoryArea, force?: boolean, autoSelect = true) {
  const p = ensure(projectId);
  if (p.skeleton) return;
  const cur = p.lists[area];
  if (cur?.loading || (cur?.loaded && !force)) return;
  setState(projectId, "lists", area, (l) => ({ ...(l ?? emptyList()), loading: true }));
  const r = await api().list(projectId, area, null);
  batch(() => {
    if (r.ok) {
      setState(projectId, "lists", area, {
        entries: r.data.entries,
        next: r.data.next,
        loading: false,
        loaded: true,
        error: null,
        versions: r.data.versionsLabel,
      });
      applyPage(projectId, r.data);
      const pair = state[projectId]!.screenPair;
      if (pair) {
        const target = r.data.entries.find((e) => e.label === pair.target) ?? firstSelectableEntry(r.data.entries);
        const base = r.data.entries.find((e) => e.label === pair.base);
        setState(projectId, {
          selected: target?.id ?? null,
          base: base?.id ?? null,
          baseEntry: null,
          screenPair: null,
        });
        return;
      }
      const sel = state[projectId]!.selected;
      if (autoSelect && area === state[projectId]!.area && (!sel || !r.data.entries.some((e) => e.id === sel))) {
        setState(projectId, { selected: firstSelectable(r.data.entries), base: null });
      }
    } else {
      setState(projectId, "lists", area, (l) => ({ ...(l ?? emptyList()), loading: false, loaded: true, error: r.error.message }));
    }
  });
}

/** Infinite scroll: append the next page (100 commits). */
export async function loadMore(projectId: string) {
  const p = state[projectId];
  if (!p) return;
  const area = p.area;
  const l = p.lists[area];
  if (!l || l.loading || !l.next) return;
  setState(projectId, "lists", area, "loading", true);
  const r = await api().list(projectId, area, l.next);
  if (r.ok) {
    setState(
      projectId,
      "lists",
      area,
      produce((x) => {
        const seen = new Set(x!.entries.map((e) => e.id));
        x!.entries.push(...r.data.entries.filter((e) => !seen.has(e.id)));
        x!.next = r.data.next;
        x!.loading = false;
      }),
    );
  } else {
    setState(projectId, "lists", area, { loading: false, error: r.error.message });
  }
}

/** Newest version-like row (05A opens on v24), else the newest row. */
function firstSelectableEntry(entries: readonly HistoryEntry[]): HistoryEntry | null {
  return entries.find((e) => e.kind !== "autosave") ?? entries[0] ?? null;
}

function firstSelectable(entries: readonly HistoryEntry[]): string | null {
  return firstSelectableEntry(entries)?.id ?? null;
}

export function setArea(projectId: string, area: HistoryArea) {
  ensure(projectId);
  setState(projectId, { area, base: null, baseEntry: null, selected: null });
  const l = state[projectId]!.lists[area];
  if (l?.loaded) setState(projectId, "selected", firstSelectable(l.entries));
  void loadHistory(projectId, { area });
}

/** Plain click: compare the row with its previous version. ⌘-click: compare the two rows. */
export function selectEntry(projectId: string, id: string, opts: { meta?: boolean } = {}) {
  const p = ensure(projectId);
  if (opts.meta && p.selected && p.selected !== id) {
    const entries = listOf(projectId)?.entries ?? [];
    const { base, target } = orderPair(entries, p.selected, id);
    setState(projectId, { selected: target, base, baseEntry: null });
    return;
  }
  setState(projectId, { selected: id, base: null, baseEntry: null });
}

/** Select by version number/commit id (deep links, palette "Compare with last version"). */
export function selectRev(projectId: string, rev: string): HistoryEntry | null {
  const entries = listOf(projectId)?.entries ?? [];
  const entry =
    entries.find((e) => e.id === rev) ??
    entries.find((e) => e.label === rev) ??
    (rev === "latest" ? firstSelectableEntry(entries) : null);
  if (!entry) return null;
  setState(projectId, { selected: entry.id, base: null, baseEntry: null });
  return entry;
}

/** 05I: Writing opens on Rendered or Source. */
export function setWritingMode(projectId: string, mode: "rendered" | "source") {
  ensure(projectId);
  setState(projectId, "writingMode", mode);
}

export const writingModeOf = (projectId: string) => state[projectId]?.writingMode ?? "rendered";

/**
 * 05K-loading deep link: hold the first page so the timeline shows its loading
 * skeleton (the state the design draws). No rows are invented; the request is
 * simply never made for this screen.
 */
export function skeletonForScreen(projectId: string) {
  ensure(projectId);
  setState(projectId, {
    skeleton: true,
    area: "writing",
    selected: null,
    base: null,
    baseEntry: null,
    expanded: [],
  });
  setState(projectId, "lists", "writing", { ...emptyList(), loading: true });
}

/** Base picker. */
export function setBase(projectId: string, id: string | null) {
  ensure(projectId);
  setState(projectId, { base: id, baseEntry: null });
}

/** Base from outside the filtered list: keep its DTO for the chip/restore. */
export function setBaseEntry(projectId: string, entry: HistoryEntry | null) {
  ensure(projectId);
  setState(projectId, { base: entry?.id ?? null, baseEntry: entry });
}

export function toggleRun(projectId: string, key: string) {
  ensure(projectId);
  setState(projectId, "expanded", (l) => (l.includes(key) ? l.filter((k) => k !== key) : [...l, key]));
}

/** Current (base, target) entries of the compare pane. */
export function comparison(projectId: string): { base: HistoryEntry | null; target: HistoryEntry } | null {
  const p = state[projectId];
  const entries = listOf(projectId)?.entries;
  if (!p || !entries || !p.selected) return null;
  const target = entries.find((e) => e.id === p.selected);
  if (!target) return null;
  const base = p.baseEntry ?? (p.base ? (entries.find((e) => e.id === p.base) ?? null) : defaultBase(entries, target.id));
  return { base, target };
}

/** Move the selection up/down the list (↑/↓ in the timeline). */
export function moveSelection(projectId: string, delta: 1 | -1, visible: readonly string[]) {
  const p = state[projectId];
  if (!p || !visible.length) return;
  const i = p.selected ? visible.indexOf(p.selected) : -1;
  const next = visible[Math.min(visible.length - 1, Math.max(0, i + delta))];
  if (next) setState(projectId, { selected: next, base: null, baseEntry: null });
}

// ── Backup subtitle (§2.1, sync slice's `vcs://backup`) ──────────────────────

export async function loadBackup(projectId: string) {
  ensure(projectId);
  const r = await api().backupStatus(projectId);
  if (r.ok) setState(projectId, "backup", backupView(r.data));
}

export function setBackup(projectId: string, status: BackupStatusEvent | null | undefined) {
  ensure(projectId);
  setState(projectId, "backup", backupView(status));
}

export const backupOf = (projectId: string): BackupView | null => state[projectId]?.backup ?? null;

/** "Back up now" (⌘K): failures are returned as a status, never thrown. */
export async function backUpNow(projectId: string) {
  const r = await api().backupNow(projectId);
  if (r.ok) setBackup(projectId, r.data);
  return r;
}

// ── Sidebar badge + editor dots ──────────────────────────────────────────────

const [changed, setChanged] = createStore<Record<string, string[]>>({});
const [badges, setBadges] = createStore<Record<string, number | null>>({});

/** Load the sidebar "History" badge (latest version) for a project. */
export async function loadBadge(projectId: string) {
  const r = await api().latestVersion(projectId);
  if (!r.ok) return;
  setBadges(projectId, r.data);
  if (r.data != null) setProjectNav("counts", "history", `v${r.data}`);
}

/** Set from a history event without a round trip. */
export function setBadge(projectId: string, version: number | null) {
  setBadges(projectId, version);
  if (version != null) setProjectNav("counts", "history", `v${version}`);
}

export const badgeOf = (projectId: string): number | null => badges[projectId] ?? null;

/** Files changed since the last version (editor dot); loaded once per project + on saves. */
export async function refreshChanged(projectId: string) {
  const r = await api().changedSinceVersion(projectId);
  if (r.ok) setChanged(projectId, [...new Set(r.data)]);
}

const changedTimers = new Map<string, ReturnType<typeof setTimeout>>();

/** Saves arrive in bursts (autosave flushes several buffers, events cascade): one refetch per burst. */
export function scheduleChanged(projectId: string, delay = 400) {
  clearTimeout(changedTimers.get(projectId));
  changedTimers.set(
    projectId,
    setTimeout(() => {
      changedTimers.delete(projectId);
      void refreshChanged(projectId);
    }, delay),
  );
}

export const changedOf = (projectId: string): readonly string[] => changed[projectId] ?? [];

// ── Events ──────────────────────────────────────────────────────────────────

let listening = false;

/** Subscribe once (from `features/history/index.ts`). */
const historyTimers = new Map<string, ReturnType<typeof setTimeout>>();

/**
 * A new history entry (autosave, milestone, restore). The badge updates at once;
 * the timeline is reloaded only when it was open — typing in Write must not
 * fetch 100 entries after every autosave — and one burst of commits (one autosave
 * per area) becomes one reload.
 */
export function handleHistoryChanged(projectId: string, latest: number | null, delay = 200) {
  setBadge(projectId, latest);
  clearTimeout(historyTimers.get(projectId));
  historyTimers.set(
    projectId,
    setTimeout(() => {
      historyTimers.delete(projectId);
      const p = state[projectId];
      if (!p) return;
      const areas = (Object.keys(p.lists) as HistoryArea[]).filter((a) => p.lists[a]?.loaded);
      if (!areas.length) return;
      for (const a of areas) setState(projectId, "lists", a, "loaded", false);
      void loadHistory(projectId, { force: true });
    }, delay),
  );
  scheduleChanged(projectId);
}

export function listenHistoryEvents() {
  if (listening || !inTauri) return;
  listening = true;
  createRoot(() => {
    void events.vcsHistory.listen((e) => handleHistoryChanged(e.payload.project_id, e.payload.latest_version));
    void events.vcsBackup.listen((e) => setBackup(e.payload.project_id, e.payload));
    // "changed since last version" includes unsaved buffers: a save is the right moment to refetch.
    void events.docSaved.listen((e) => scheduleChanged(e.payload.project_id));
    void events.docExternal.listen((e) => {
      if (e.payload.kind !== "conflict") scheduleChanged(e.payload.project_id);
    });
  });
}

/** Tests: drop scheduled refetches. */
export function resetHistoryTimers() {
  for (const t of changedTimers.values()) clearTimeout(t);
  for (const t of historyTimers.values()) clearTimeout(t);
  changedTimers.clear();
  historyTimers.clear();
}

/** Something changed in the project's history (save, restore): refetch lists + dots. */
export function invalidate(projectId: string) {
  const p = state[projectId];
  if (p) {
    for (const f of Object.keys(p.lists) as HistoryArea[]) setState(projectId, "lists", f, "loaded", false);
    void loadHistory(projectId, { force: true });
  }
  void loadBadge(projectId);
  void refreshChanged(projectId);
}

/** Tests only. */
export function resetHistoryStore() {
  resetHistoryTimers();
  setState(produce((s) => Object.keys(s).forEach((k) => delete s[k])));
  setChanged(produce((s) => Object.keys(s).forEach((k) => delete s[k])));
  setBadges(produce((s) => Object.keys(s).forEach((k) => delete s[k])));
}
