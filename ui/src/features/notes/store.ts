/**
 * Notes data on the UI side: list queries that refetch on `notes://changed`,
 * note detail, `[[` titles, create/delete with undo. Every view (07A, 03B, 03D,
 * 00H) reads through here, so external edits show up everywhere.
 */
import { createResource, createRoot, createSignal, type Accessor } from "solid-js";
import { toast } from "~/components/Toast";
import {
  call,
  commands,
  events,
  inTauri,
  type NoteDetail,
  type NoteKind,
  type NotesPage,
  type NotesQuery,
  type NoteTitle,
} from "~/ipc/client";
import { byPlatform } from "~/lib/platform";

// ── notes://changed ─────────────────────────────────────────────────────────

/** Bumped per project (and `"*"` for any) whenever notes changed. */
const [versions, setVersions] = createSignal<Record<string, number>>({});
export type ChangeListener = (projectId: string, ids: string[], removed: string[]) => void;
const listeners = new Set<ChangeListener>();

export function notesVersion(projectId: string | null): number {
  return versions()[projectId ?? "*"] ?? 0;
}

/** Mark a project's notes as changed (events, local writes, tests). */
export function bumpNotes(projectId: string, ids: string[] = [], removed: string[] = []) {
  setVersions((v) => ({ ...v, [projectId]: (v[projectId] ?? 0) + 1, "*": (v["*"] ?? 0) + 1 }));
  for (const l of listeners) l(projectId, ids, removed);
}

export function onNotesChanged(l: ChangeListener): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

let listening = false;
export function listenNotesEvents() {
  if (listening || !inTauri) return;
  listening = true;
  void events.notesChanged.listen((e) => bumpNotes(e.payload.project_id, e.payload.ids, e.payload.removed));
}

// ── Queries ─────────────────────────────────────────────────────────────────

export const EMPTY_PAGE: NotesPage = {
  items: [],
  counts: { all: 0, on_papers: 0, ideas: 0, supervisor: 0, linked_to_papers: 0, this_chapter: 0 },
};

export function emptyQuery(q: Partial<NotesQuery> = {}): NotesQuery {
  return { filter: "all", search: null, chapter: null, paper: null, ...q };
}

/**
 * Pages already loaded, per project + query (owner review 4): coming back from
 * the reader paints the list from memory while `notes_list` refreshes quietly.
 */
const pageCache = new Map<string, NotesPage>();
const MAX_PAGE_CACHE = 16;

const pageKey = (projectId: string | null, q: NotesQuery) =>
  `${projectId ?? "*"}\u0000${q.filter}\u0000${q.search ?? ""}\u0000${q.chapter ?? ""}\u0000${q.paper ?? ""}`;

export function cachedNotesPage(projectId: string | null, q: NotesQuery): NotesPage | undefined {
  const page = pageCache.get(pageKey(projectId, q));
  if (!page) return undefined;
  pageCache.delete(pageKey(projectId, q));
  pageCache.set(pageKey(projectId, q), page);
  return page;
}

function rememberNotesPage(projectId: string | null, q: NotesQuery, page: NotesPage) {
  const k = pageKey(projectId, q);
  pageCache.delete(k);
  pageCache.set(k, page);
  while (pageCache.size > MAX_PAGE_CACHE) pageCache.delete(pageCache.keys().next().value!);
}

/**
 * Reactive `notes_list`: refetches when the project, the query or the project's
 * notes change. Keeps the last page (and the cached page of a previous mount)
 * while a new one loads, so an empty state never shows while loading.
 */
export function createNotesList(projectId: Accessor<string | null | undefined>, query: Accessor<NotesQuery>) {
  const key = () => {
    const pid = projectId();
    if (pid === undefined) return false as const;
    return { pid, q: query(), v: notesVersion(pid) };
  };
  const [page, { mutate, refetch }] = createResource(key, async ({ pid, q }) => {
    const r = await call(
      commands.notesList(pid, { ...q, search: q.search?.trim() ? q.search.trim() : null }),
    );
    if (!r.ok) {
      console.warn("[notes] list failed", r.error.message);
      return EMPTY_PAGE;
    }
    rememberNotesPage(pid, q, r.data);
    return r.data;
  });
  const cached = () => {
    const pid = projectId();
    return pid === undefined ? undefined : cachedNotesPage(pid, query());
  };
  const latest = () =>
    (page.state === "refreshing" || page.loading ? page.latest : page()) ?? cached() ?? EMPTY_PAGE;
  return {
    page: latest,
    loaded: () => page.state === "ready" || page.latest !== undefined || cached() !== undefined,
    mutate,
    refetch,
  };
}

// ── Note detail (kept for the next mount, owner review 4) ───────────────────

const detailCache = new Map<string, NoteDetail>();
const MAX_DETAIL_CACHE = 24;
const detailKey = (projectId: string, id: string) => `${projectId}\u0000${id}`;

/** The last loaded detail of a note (paints the editor while it refreshes). */
export function cachedNote(projectId: string, id: string): NoteDetail | undefined {
  const d = detailCache.get(detailKey(projectId, id));
  if (!d) return undefined;
  detailCache.delete(detailKey(projectId, id));
  detailCache.set(detailKey(projectId, id), d);
  return d;
}

export function rememberNote(detail: NoteDetail) {
  const k = detailKey(detail.item.project_id, detail.item.id);
  detailCache.delete(k);
  detailCache.set(k, detail);
  while (detailCache.size > MAX_DETAIL_CACHE) detailCache.delete(detailCache.keys().next().value!);
}

export async function getNote(projectId: string, id: string): Promise<NoteDetail | null> {
  const r = await call(commands.noteGet(projectId, id));
  if (!r.ok) {
    console.warn("[notes] get failed", r.error.message);
    return null;
  }
  rememberNote(r.data);
  return r.data;
}

// ── [[ titles (cached per project, refreshed on change) ─────────────────────

const titleCache = new Map<string, { v: number; titles: Promise<NoteTitle[]> }>();
export function noteTitles(projectId: string): Promise<NoteTitle[]> {
  const v = untrackedVersion(projectId);
  const c = titleCache.get(projectId);
  if (c && c.v === v) return c.titles;
  const titles = call(commands.noteTitles(projectId)).then((r) => (r.ok ? r.data : []));
  titleCache.set(projectId, { v, titles });
  return titles;
}
function untrackedVersion(projectId: string): number {
  return versions()[projectId] ?? 0;
}

// ── Mutations ───────────────────────────────────────────────────────────────

export async function createNote(
  projectId: string,
  opts: { kind?: NoteKind; title?: string; paper?: string | null; page?: number | null; body?: string } = {},
): Promise<NoteDetail | null> {
  const r = await call(
    commands.noteCreate(projectId, {
      title: opts.title ?? "Untitled",
      kind: opts.kind ?? "general",
      paper: opts.paper ?? null,
      page: opts.page ?? null,
      highlight: null,
      body: opts.body ?? "",
      link: null,
    }),
  );
  if (!r.ok) {
    toast.show({ title: "Couldn't create the note", meta: r.error.message, tone: "error" });
    return null;
  }
  bumpNotes(projectId, [r.data.item.id]);
  return r.data;
}

/** Move to the Trash with an Undo toast. */
export async function deleteNote(projectId: string, id: string, title: string): Promise<boolean> {
  const r = await call(commands.noteDelete(projectId, id));
  if (!r.ok) {
    toast.show({ title: "Couldn't delete the note", meta: r.error.message, tone: "error" });
    return false;
  }
  bumpNotes(projectId, [], [id]);
  toast.show({
    title: `Deleted “${title}”`,
    meta: byPlatform({ mac: "Moved to the Trash.", windows: "Moved to the Recycle Bin.", linux: "Moved to the Trash." }),
    actions: [
      {
        label: "Undo",
        onClick: () =>
          void call(commands.noteRestore(projectId, id)).then((x) => {
            if (x.ok) bumpNotes(projectId, [id]);
          }),
      },
    ],
  });
  return true;
}

// ── Selection shared between list and editor (per view instance) ───────────

export type NoteRef = { projectId: string; id: string };

/** A selection signal that remembers the last note per scope (e.g. "07A:<pid>"). */
const lastSelected = createRoot(() => createSignal<Record<string, NoteRef>>({}));
export function rememberSelection(scope: string, ref: NoteRef | null) {
  lastSelected[1]((m) => {
    const next = { ...m };
    if (ref) next[scope] = ref;
    else delete next[scope];
    return next;
  });
}
export function rememberedSelection(scope: string): NoteRef | null {
  return lastSelected[0]()[scope] ?? null;
}

// ── List scroll (per list scope, kept on back) ──────────────────────────────

const scrollPositions = new Map<string, number>();
export function cachedListScroll(scope: string): number {
  return scrollPositions.get(scope) ?? 0;
}
export function rememberListScroll(scope: string, top: number) {
  scrollPositions.set(scope, top);
}

/** Tests. */
export function resetNotesStoreForTests() {
  pageCache.clear();
  detailCache.clear();
  scrollPositions.clear();
  setVersions({});
  lastSelected[1]({});
}
