/**
 * Library state shared beyond one view: pending imports per project (01B, fed
 * by `import://progress`), "fresh" rows that flash once (overview §8 rule 7),
 * the project sidebar (Library / Reading / Citations counts + COLLECTIONS) and a
 * change counter views refetch on (`library://changed`).
 */
import { createSignal } from "solid-js";
import { createStore, produce } from "solid-js/store";
import {
  call,
  commands,
  events,
  inTauri,
  type CollectionDto,
  type ImportBatch,
  type ImportProgress,
  type LibraryChanged,
  type LibraryPage,
  type PaperDetail,
  type PendingImport,
} from "~/ipc/client";
import { setProjectNav } from "~/shell/projectNav";
import { toast } from "~/components";
import type { HeaderSort } from "~/features/tables/sort";
import { mergePending, visiblePending, type LibraryCol, type Selection } from "./model";

// ── Change ticks ────────────────────────────────────────────────────────────

const [ticks, setTicks] = createStore<Record<string, number>>({});
/** Reactive change counter of a project (`"*"` = any project, All Papers). */
export function changeTick(projectId: string | null): number {
  return ticks[projectId ?? "*"] ?? 0;
}
export function bumpTick(projectId: string) {
  setTicks(produce((t) => {
    t[projectId] = (t[projectId] ?? 0) + 1;
    t["*"] = (t["*"] ?? 0) + 1;
  }));
}

// ── Fresh rows ("NEW" flash) ────────────────────────────────────────────────

const freshKeys = new Set<string>();
/** Mark keys that should play the insert animation the next time they render. */
export function markFresh(projectId: string, citekeys: readonly string[]) {
  for (const k of citekeys) freshKeys.add(`${projectId}/${k}`);
}
/** Consume: true once per fresh row. */
export function takeFresh(projectId: string, citekey: string): boolean {
  return freshKeys.delete(`${projectId}/${citekey}`);
}

/** Deep links (01B): show these keys as just added (NEW badge, BibTeX inspector). */
const shownAsNew = new Set<string>();
export function showAsNewForScreens(projectId: string, citekeys: readonly string[]) {
  for (const k of citekeys) shownAsNew.add(`${projectId}/${k}`);
}
export function isShownAsNew(projectId: string, citekey: string): boolean {
  return shownAsNew.has(`${projectId}/${citekey}`);
}

// ── Missing PDF downloads (01J) ─────────────────────────────────────────────

const [downloading, setDownloading] = createStore<Record<string, true>>({});
const downloadKey = (projectId: string, citekey: string) => `${projectId}/${citekey}`;

/** A row shows "Downloading…" while its missing PDF is fetched. */
export function isDownloading(projectId: string, citekey: string): boolean {
  return !!downloading[downloadKey(projectId, citekey)];
}
export function setDownloadingRows(projectId: string, citekeys: readonly string[], on: boolean) {
  setDownloading(produce((m) => {
    for (const k of citekeys) {
      if (on) m[downloadKey(projectId, k)] = true;
      else delete m[downloadKey(projectId, k)];
    }
  }));
}

// ── Pending imports (01B) ───────────────────────────────────────────────────

const [pending, setPending] = createStore<Record<string, PendingImport[]>>({});
export { pending };

/** Visible pending rows of a project (spinner + "Fetching metadata…"). */
export function pendingFor(projectId: string | null): PendingImport[] {
  if (!projectId) return Object.values(pending).flatMap((l) => visiblePending(l));
  return visiblePending(pending[projectId] ?? []);
}

export function addBatch(projectId: string, batch: ImportBatch) {
  setPending(projectId, (l) => mergePending(l ?? [], batch.items));
}

export function applyProgress(p: ImportProgress) {
  if (p.batch_id.startsWith("missing-pdfs")) {
    const keys = p.items.map((i) => i.citekey).filter((k): k is string => !!k);
    if (keys.length) {
      const done = p.items.filter((i) => i.state === "done" || i.state === "failed").map((i) => i.citekey!);
      setDownloadingRows(p.project_id, done.length ? done : [], false);
      setDownloadingRows(p.project_id, p.items.filter((i) => i.state === "fetching").map((i) => i.citekey!), true);
      if (p.items.some((i) => i.state === "done")) bumpTick(p.project_id);
    }
    if (p.finished) {
      setDownloadingRows(p.project_id, keys, false);
      bumpTick(p.project_id);
      if (p.summary) toast.show({ title: p.summary, tone: "success", timestamp: "now" });
    }
    return;
  }
  setPending(p.project_id, (l) => mergePending(l ?? [], p.items));
  const done = p.items.filter((i) => i.state === "done" && i.citekey).map((i) => i.citekey!);
  if (done.length) markFresh(p.project_id, done);
  if (p.finished) {
    // Keep failed/offline rows (they retry); drop the rest of the batch.
    setPending(p.project_id, (l) => (l ?? []).filter((i) => i.batch_id !== p.batch_id || i.state === "failed" || i.state === "offline"));
    if (p.summary) toast.show({ title: p.summary, tone: "success", timestamp: "now" });
  }
}

/** Screens/tests: put pending rows in place directly. */
export function setPendingForScreens(projectId: string, items: PendingImport[]) {
  setPending(projectId, items);
}

// ── Sidebar: counts + COLLECTIONS ───────────────────────────────────────────

const [collections, setCollections] = createStore<Record<string, CollectionDto[]>>({});
export { collections };

let navProject: string | null = null;
let navSeq = 0;

/** Show a project's collections in the sidebar (`null` = leave project mode). */
function publishCollections(projectId: string) {
  const list = collections[projectId] ?? [];
  setProjectNav(
    "collections",
    list.map((c) => ({ id: c.id, label: c.name, count: c.count, color: c.queue ? null : (c.color ?? "var(--c-accent)") })),
  );
}

/** Fetch Library / Reading / Citations counts and COLLECTIONS of the open project. */
export async function refreshNav(projectId: string): Promise<void> {
  navProject = projectId;
  const seq = ++navSeq;
  const [lib, cols, queue, cites] = await Promise.all([
    call(commands.libraryList(projectId, { filter: "all", collection: null, sort: "added", reverse: false, search: null, scopes: [] })),
    call(commands.libraryCollections(projectId)),
    call(commands.readingQueue(projectId)),
    call(commands.citationsList(projectId, "all", null)),
  ]);
  if (seq !== navSeq || navProject !== projectId) return;
  if (cols.ok) {
    setCollections(projectId, cols.data);
    publishCollections(projectId);
  }
  setProjectNav("counts", (c) => ({
    ...c,
    library: lib.ok ? lib.data.total : c.library,
    reading: queue.ok ? queue.data.in_progress.length : c.reading,
    citations: cites.ok ? cites.data.counts.cited : c.citations,
  }));
}

/** Fetch a project's collections (Add Paper sheet) without touching another project's sidebar. */
export async function loadCollections(projectId: string): Promise<void> {
  const r = await call(commands.libraryCollections(projectId));
  if (!r.ok) return;
  setCollections(projectId, r.data);
  if (navProject === projectId) publishCollections(projectId);
}

/** Optimistic local collection edits (rename/recolor/counts) before the refetch lands. */
export function patchCollections(projectId: string, fn: (list: CollectionDto[]) => CollectionDto[]) {
  setCollections(projectId, (l) => fn(l ?? []));
  if (navProject === projectId) publishCollections(projectId);
}

export function navProjectId(): string | null {
  return navProject;
}

/** Leaving project mode. */
export function clearNav() {
  navProject = null;
  navSeq++;
}

// ── Events ──────────────────────────────────────────────────────────────────

const refreshTimers = new Map<string, ReturnType<typeof setTimeout>>();

export function handleLibraryChanged(e: LibraryChanged) {
  if (e.kind === "added") markFresh(e.project_id, e.citekeys);
  bumpTick(e.project_id);
  if (navProject === e.project_id) {
    clearTimeout(refreshTimers.get(e.project_id));
    refreshTimers.set(
      e.project_id,
      setTimeout(() => void refreshNav(e.project_id), 120),
    );
  }
}

let listening = false;
/** Subscribe to `library://changed` + `import://progress` once (Tauri only). */
export function listenLibraryEvents() {
  if (listening || !inTauri) return;
  listening = true;
  void events.libraryChanged.listen((e) => handleLibraryChanged(e.payload));
  void events.importProgress.listen((e) => applyProgress(e.payload.progress));
}

// ── Reveal (select a paper in the open Library view) ───────────────────────

const [revealRequest, setRevealRequest] = createSignal<{ citekey: string } | null>(null);
export { revealRequest };
export function revealPaper(citekey: string) {
  setRevealRequest({ citekey });
}

// ── View preferences (per session) ──────────────────────────────────────────

/** Header sort of the Library (per project) and All Papers (`"*"`); `null` = default order. */
const [headerSorts, setHeaderSorts] = createSignal<Record<string, HeaderSort<LibraryCol>>>({});
export const headerSortFor = (projectId: string | null) => headerSorts()[projectId ?? "*"] ?? null;
export function setHeaderSortFor(projectId: string | null, sort: HeaderSort<LibraryCol> | null) {
  setHeaderSorts((m) => ({ ...m, [projectId ?? "*"]: sort }));
}

// ── Loaded view data (owner review 4) ───────────────────────────────────────
//
// Coming back from the reader must paint the Library from memory: the last
// page per query, the selection and the scroll offset. Everything here is a
// cache; the view may refetch quietly over it (never a loading state).

const MAX_LIBRARY_SNAPSHOTS = 12;
type PageSnapshot = { page: LibraryPage; tick: number };
const pageSnapshots = new Map<string, PageSnapshot>();
const viewSnapshots = new Map<string, { selection: Selection; selectMode: boolean }>();
const scrollSnapshots = new Map<string, number>();
const detailSnapshots = new Map<string, { detail: PaperDetail; tick: number }>();

const projectScope = (projectId: string | null) => projectId ?? "*";

export type LibraryQueryKey = {
  filter: string;
  search: string;
  scopes: readonly string[];
  collection: string | null;
};

export function libraryPageKey(projectId: string | null, q: LibraryQueryKey): string {
  return [projectScope(projectId), q.filter, q.search.trim(), [...q.scopes].join(","), q.collection ?? ""].join("\u0000");
}

export function cachedLibraryPage(key: string): PageSnapshot | undefined {
  const snap = pageSnapshots.get(key);
  if (!snap) return undefined;
  pageSnapshots.delete(key);
  pageSnapshots.set(key, snap);
  return snap;
}

export function rememberLibraryPage(key: string, page: LibraryPage, tick: number) {
  pageSnapshots.delete(key);
  pageSnapshots.set(key, { page, tick });
  while (pageSnapshots.size > MAX_LIBRARY_SNAPSHOTS) {
    pageSnapshots.delete(pageSnapshots.keys().next().value!);
  }
}

/** The kept selection + Select-mode of a project view (00G: `null` → `"*"`). */
export function cachedLibraryView(projectId: string | null): { selection: Selection; selectMode: boolean } | undefined {
  const v = viewSnapshots.get(projectScope(projectId));
  return v ? { selection: { ...v.selection, keys: new Set(v.selection.keys) }, selectMode: v.selectMode } : undefined;
}

export function rememberLibraryView(projectId: string | null, selection: Selection, selectMode: boolean) {
  viewSnapshots.set(projectScope(projectId), { selection, selectMode });
}

export function cachedLibraryScroll(projectId: string | null): number {
  return scrollSnapshots.get(projectScope(projectId)) ?? 0;
}

export function rememberLibraryScroll(projectId: string | null, top: number) {
  scrollSnapshots.set(projectScope(projectId), top);
}

/** The inspector detail of a paper, valid until the project's next change tick. */
export function cachedPaperDetail(projectId: string, citekey: string, tick: number): PaperDetail | undefined {
  const k = `${projectId}\u0000${citekey}`;
  const d = detailSnapshots.get(k);
  if (!d || d.tick !== tick) return undefined;
  detailSnapshots.delete(k);
  detailSnapshots.set(k, d);
  return d.detail;
}

export function rememberPaperDetail(projectId: string, citekey: string, detail: PaperDetail, tick: number) {
  const k = `${projectId}\u0000${citekey}`;
  detailSnapshots.delete(k);
  detailSnapshots.set(k, { detail, tick });
  while (detailSnapshots.size > MAX_LIBRARY_SNAPSHOTS) {
    detailSnapshots.delete(detailSnapshots.keys().next().value!);
  }
}

/** Tests. */
export function resetLibraryStoreForTests() {
  freshKeys.clear();
  for (const k of Object.keys(pending)) setPending(k, []);
  for (const k of Object.keys(downloading)) setDownloadingRows(k.split("/")[0]!, [k.slice(k.indexOf("/") + 1)], false);
  for (const k of Object.keys(collections)) setCollections(k, []);
  pageSnapshots.clear();
  viewSnapshots.clear();
  scrollSnapshots.clear();
  detailSnapshots.clear();
  navProject = null;
  setHeaderSorts({});
}
