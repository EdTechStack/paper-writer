/**
 * Reader data per paper (02A, 02B, 03H): the PDF (`reader_open`), the paper
 * detail (header, paper note, "Used in") and its highlights. One cached entry
 * per project + cite key, shared by the reader, the Highlights view and the
 * Paper pane, refreshed on `library://changed` for that paper.
 *
 * Mutations are optimistic (overview §6): the store changes first, Rust is
 * called, errors roll back and show a toast. Each successful highlight or
 * paper-note change is one undo step of this paper (⌘Z / ⇧⌘Z in the reader).
 */
import { batch, createRoot, createSignal, type Accessor } from "solid-js";
import { toast } from "~/components";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type HighlightColor,
  type HighlightDto,
  type HighlightPatch,
  type NewHighlight,
  type PaperDetail,
  type PaperNoteDto,
  type PaperNotePatch,
  type ReaderDoc,
} from "~/ipc/client";
import { now } from "~/shell/stores";

export type Loadable<T> = { data: T | null; loading: boolean; error: AppError | null };

export type PaperStore = {
  projectId: string;
  citekey: string;
  doc: Accessor<Loadable<ReaderDoc>>;
  detail: Accessor<Loadable<PaperDetail>>;
  highlights: Accessor<Loadable<HighlightDto[]>>;
  reload: (what?: { doc?: boolean; detail?: boolean; highlights?: boolean }) => Promise<void>;
  /** Retry everything after a failed load (reader error state / reopening the paper). */
  retry: () => Promise<void>;
  createHighlight: (h: NewHighlight) => Promise<HighlightDto | null>;
  updateHighlight: (id: string, patch: Partial<HighlightPatch>) => Promise<HighlightDto | null>;
  deleteHighlight: (id: string) => Promise<boolean>;
  updateNote: (patch: Partial<PaperNotePatch>) => Promise<PaperNoteDto | null>;
  /** Undo / redo the last highlight or paper-note change; `false` when there was nothing to do or it failed. */
  undo: () => Promise<boolean>;
  redo: () => Promise<boolean>;
  canUndo: Accessor<boolean>;
  canRedo: Accessor<boolean>;
  /** Bumps when undo / redo changes the paper note, so note fields drop what they typed before. */
  noteRevision: Accessor<number>;
};

/** One undoable change: both directions return whether they succeeded. */
type Step = { undo: () => Promise<boolean>; redo: () => Promise<boolean> };
/** Steps kept per paper. */
const MAX_UNDO = 100;

const empty = <T>(): Loadable<T> => ({ data: null, loading: true, error: null });
/** Up to this many unreferenced papers keep their store (and its loaded doc/detail/highlights). */
export const MAX_PAPER_STORES = 8;
type Entry = { store: PaperStore; dispose: () => void; refs: number };
const stores = new Map<string, Entry>();
const key = (p: string, c: string) => `${p}\u0000${c}`;

function fail(title: string, e: AppError) {
  toast.show({ title, meta: e.message, tone: "error" });
}

function makeStore(projectId: string, citekey: string): Entry {
  let dispose!: () => void;
  const store = createRoot((d) => {
    dispose = d;
    const [doc, setDoc] = createSignal<Loadable<ReaderDoc>>(empty());
    const [detail, setDetail] = createSignal<Loadable<PaperDetail>>(empty());
    const [highlights, setHighlights] = createSignal<Loadable<HighlightDto[]>>(empty());
    let tmp = 0;
    const [undoStack, setUndoStack] = createSignal<Step[]>([]);
    const [redoStack, setRedoStack] = createSignal<Step[]>([]);
    const [noteRevision, setNoteRevision] = createSignal(0);
    const record = (step: Step) => {
      setUndoStack((u) => [...u, step].slice(-MAX_UNDO));
      setRedoStack([]);
    };

    async function load<T>(
      set: (v: Loadable<T> | ((p: Loadable<T>) => Loadable<T>)) => void,
      run: () => Promise<{ ok: true; data: T } | { ok: false; error: AppError }>,
    ) {
      set((p) => ({ ...p, loading: true }));
      const r = await run();
      set((p) => (r.ok ? { data: r.data, loading: false, error: null } : { data: p.data, loading: false, error: r.error }));
    }

    const reload: PaperStore["reload"] = async (what = { doc: true, detail: true, highlights: true }) => {
      await Promise.all([
        what.doc ? load(setDoc, () => call(commands.readerOpen(projectId, citekey, null))) : null,
        what.detail ? load(setDetail, () => call(commands.libraryPaper(projectId, citekey))) : null,
        what.highlights ? load(setHighlights, () => call(commands.highlightsList(projectId, citekey))) : null,
      ]);
    };

    const setList = (fn: (list: HighlightDto[]) => HighlightDto[]) =>
      setHighlights((p) => ({ ...p, data: fn(p.data ?? []) }));

    const createHighlight: PaperStore["createHighlight"] = async (h) => {
      const dto = await insertHighlight(h);
      if (dto) {
        let snapshot = "";
        record({
          undo: async () => {
            const snap = await removeHighlight(dto.id);
            if (snap !== null) snapshot = snap;
            return snap !== null;
          },
          redo: () => restoreHighlight(snapshot),
        });
      }
      return dto;
    };

    const insertHighlight = async (h: NewHighlight): Promise<HighlightDto | null> => {
      const id = `tmp-${++tmp}`;
      const optimisticDto: HighlightDto = {
        id,
        citekey,
        page: h.page,
        color: h.color,
        kind: h.kind,
        text: h.text,
        rects: h.rects,
        section: h.section,
        note: h.note,
        note_cites: [],
        used_in: [],
        created: now().toISOString(),
        edited: null,
        not_found: false,
      };
      setList((l) => [...l, optimisticDto]);
      const r = await call(commands.highlightCreate(projectId, citekey, h));
      if (!r.ok) {
        setList((l) => l.filter((x) => x.id !== id));
        fail("Couldn't save the highlight", r.error);
        return null;
      }
      setList((l) => l.map((x) => (x.id === id ? r.data : x)));
      return r.data;
    };

    const updateHighlight: PaperStore["updateHighlight"] = async (id, patch) => {
      // Color and note are undoable; recording a quote ("Used in") has its own undo toast.
      const prev = highlights().data?.find((x) => x.id === id);
      const back: Partial<HighlightPatch> = {};
      if (prev && patch.color !== undefined) back.color = prev.color;
      if (prev && patch.note !== undefined) back.note = prev.note ?? "";
      const dto = await patchHighlight(id, patch);
      if (dto && (back.color !== undefined || back.note !== undefined)) {
        const again: Partial<HighlightPatch> = { color: patch.color, note: patch.note };
        if ((back.color !== undefined && back.color !== dto.color) || (back.note !== undefined && back.note !== (dto.note ?? ""))) {
          record({
            undo: async () => (await patchHighlight(id, back)) !== null,
            redo: async () => (await patchHighlight(id, again)) !== null,
          });
        }
      }
      return dto;
    };

    const patchHighlight = async (id: string, patch: Partial<HighlightPatch>): Promise<HighlightDto | null> => {
      const full: HighlightPatch = { color: patch.color ?? null, note: patch.note ?? null, add_used_in: patch.add_used_in ?? null };
      const prev = highlights().data?.find((x) => x.id === id);
      if (!prev) return null;
      setList((l) =>
        l.map((x) =>
          x.id === id
            ? {
                ...x,
                color: full.color ?? x.color,
                note: full.note === null ? x.note : full.note === "" ? null : full.note,
                edited: now().toISOString(),
              }
            : x,
        ),
      );
      const r = await call(commands.highlightUpdate(projectId, citekey, id, full));
      if (!r.ok) {
        setList((l) => l.map((x) => (x.id === id ? prev : x)));
        fail("Couldn't update the highlight", r.error);
        return null;
      }
      setList((l) => l.map((x) => (x.id === id ? r.data : x)));
      return r.data;
    };

    const deleteHighlight: PaperStore["deleteHighlight"] = async (id) => {
      let snapshot = await removeHighlight(id);
      if (snapshot === null) return false;
      record({
        undo: () => restoreHighlight(snapshot!),
        redo: async () => {
          const snap = await removeHighlight(id);
          if (snap !== null) snapshot = snap;
          return snap !== null;
        },
      });
      return true;
    };

    /** Delete; returns the snapshot `highlight_restore` takes, `null` on failure. */
    const removeHighlight = async (id: string): Promise<string | null> => {
      const list = highlights().data ?? [];
      const i = list.findIndex((x) => x.id === id);
      if (i < 0) return null;
      const prev = list[i]!;
      setList((l) => l.filter((x) => x.id !== id));
      const r = await call(commands.highlightDelete(projectId, citekey, id));
      if (!r.ok) {
        setList((l) => {
          const c = [...l];
          c.splice(Math.min(i, c.length), 0, prev);
          return c;
        });
        fail("Couldn't delete the highlight", r.error);
        return null;
      }
      return r.data ?? "";
    };

    /** Put a deleted highlight back (same id, note and "Used in"). */
    const restoreHighlight = async (snapshot: string): Promise<boolean> => {
      const r = await call(commands.highlightRestore(projectId, citekey, snapshot));
      if (!r.ok) {
        fail("Couldn't restore the highlight", r.error);
        return false;
      }
      setList((l) => (l.some((x) => x.id === r.data.id) ? l : [...l, r.data]));
      return true;
    };

    const updateNote: PaperStore["updateNote"] = async (patch) => {
      // The inverse: only the fields this patch sets; `""` clears a text field again.
      const before = detail().data?.note;
      const back: Partial<PaperNotePatch> = {};
      if (before && patch.headline != null) back.headline = before.headline ?? "";
      if (before && patch.summary != null) back.summary = before.summary ?? "";
      if (before && patch.relevance != null) back.relevance = before.relevance;
      if (before && patch.questions != null) back.questions = before.questions;
      const dto = await patchNote(patch);
      if (dto && before) {
        const changedNote =
          (back.headline !== undefined && back.headline !== (dto.headline ?? "")) ||
          (back.summary !== undefined && back.summary !== (dto.summary ?? "")) ||
          (back.relevance !== undefined && back.relevance !== dto.relevance) ||
          (back.questions !== undefined && JSON.stringify(back.questions) !== JSON.stringify(dto.questions));
        if (changedNote) {
          const replay = (p: Partial<PaperNotePatch>) => async () => {
            const ok = (await patchNote(p)) !== null;
            setNoteRevision((n) => n + 1);
            return ok;
          };
          record({ undo: replay(back), redo: replay(patch) });
        }
      }
      return dto;
    };

    const patchNote = async (patch: Partial<PaperNotePatch>): Promise<PaperNoteDto | null> => {
      const full: PaperNotePatch = {
        headline: patch.headline ?? null,
        relevance: patch.relevance ?? null,
        summary: patch.summary ?? null,
        questions: patch.questions ?? null,
      };
      const prev = detail().data;
      if (prev) {
        const note: PaperNoteDto = {
          headline: full.headline ?? prev.note.headline,
          relevance: full.relevance ?? prev.note.relevance,
          summary: full.summary ?? prev.note.summary,
          questions: full.questions ?? prev.note.questions,
          edited: now().toISOString(),
        };
        setDetail((p) => ({ ...p, data: p.data ? { ...p.data, note } : p.data }));
      }
      const r = await call(commands.paperNoteUpdate(projectId, citekey, full));
      if (!r.ok) {
        if (prev) setDetail((p) => ({ ...p, data: prev }));
        fail("Couldn't save the paper note", r.error);
        return null;
      }
      setDetail((p) => ({ ...p, data: p.data ? { ...p.data, note: r.data } : p.data }));
      return r.data;
    };

    // Steps run one after another, so ⌘Z pressed quickly never overlaps two server calls.
    let queue: Promise<unknown> = Promise.resolve();
    const step = (from: Accessor<Step[]>, setFrom: typeof setUndoStack, setTo: typeof setUndoStack, dir: "undo" | "redo") => {
      const run = queue.then(async () => {
        const top = from().at(-1);
        if (!top) return false;
        setFrom((l) => l.slice(0, -1));
        const ok = await top[dir]();
        // A failed step (toast shown) is dropped: its server state is unknown.
        if (ok) setTo((l) => [...l, top].slice(-MAX_UNDO));
        return ok;
      });
      queue = run;
      return run;
    };
    const undo = () => step(undoStack, setUndoStack, setRedoStack, "undo");
    const redo = () => step(redoStack, setRedoStack, setUndoStack, "redo");
    const canUndo = () => undoStack().length > 0;
    const canRedo = () => redoStack().length > 0;

    const retry = () => reload({ doc: true, detail: true, highlights: true });
    void reload();
    return {
      projectId,
      citekey,
      doc,
      detail,
      highlights,
      reload,
      retry,
      createHighlight,
      updateHighlight,
      deleteHighlight,
      updateNote,
      undo,
      redo,
      canUndo,
      canRedo,
      noteRevision,
    };
  });
  return { store, dispose, refs: 0 };
}

/**
 * The shared store of one paper (created and loaded on first use), without holding
 * a reference. Use [`acquirePaperStore`] in components: stores in use are never
 * evicted (the open-papers menu reads every open paper at once).
 */
export function paperStore(projectId: string, citekey: string): PaperStore {
  const e = shared(projectId, citekey);
  evict();
  return ready(e);
}

/**
 * A reference to one paper's shared store for a mounted component. Call the
 * returned `release` on cleanup; only unreferenced stores are evicted, so the
 * [MAX_PAPER_STORES] cache stays warm and a soak still stays flat.
 */
export function acquirePaperStore(projectId: string, citekey: string): { store: PaperStore; release: () => void } {
  const e = shared(projectId, citekey);
  e.refs++;
  evict();
  const store = ready(e);
  let released = false;
  return {
    store,
    release: () => {
      if (released) return;
      released = true;
      e.refs = Math.max(0, e.refs - 1);
      evict();
    },
  };
}

function shared(projectId: string, citekey: string): Entry {
  listen();
  const k = key(projectId, citekey);
  let e = stores.get(k);
  if (e) {
    // Refresh its LRU position.
    stores.delete(k);
    stores.set(k, e);
  } else {
    e = makeStore(projectId, citekey);
    stores.set(k, e);
  }
  return e;
}

function ready(e: Entry): PaperStore {
  const s = e.store;
  if (s.doc().error && !s.doc().loading) {
    // A transient failure (cold PDFium, timed-out render) must not stick to the cached
    // store for the rest of the session: reopening the paper retries it (owner review 4b #3).
    void s.retry();
  }
  return s;
}

/** Drop the oldest unreferenced stores beyond the cap; referenced ones stay. */
function evict() {
  while (stores.size > MAX_PAPER_STORES) {
    let oldest: string | undefined;
    for (const [k, e] of stores) {
      if (e.refs === 0) {
        oldest = k;
        break;
      }
    }
    if (oldest === undefined) break;
    const evicted = stores.get(oldest)!;
    stores.delete(oldest);
    evicted.dispose();
  }
}

let listening = false;
function listen() {
  if (listening || !inTauri) return;
  listening = true;
  void events.libraryChanged.listen((e) => {
    const { project_id, kind, citekeys } = e.payload;
    for (const { store: s } of stores.values()) {
      if (s.projectId !== project_id) continue;
      if (citekeys.length && !citekeys.includes(s.citekey)) continue;
      if (kind === "removed") continue;
      batch(() => {
        void s.reload({ detail: true, highlights: kind === "highlights" || kind === "reindexed" || kind === "updated" });
      });
    }
  });
}

/** Test hook. */
export function resetReaderStoresForTests() {
  for (const e of stores.values()) e.dispose();
  stores.clear();
}

/** Default color of new highlights (the last used one, like Preview.app). */
const [lastColor, setLastColor] = createSignal<HighlightColor>("yellow");
export { lastColor, setLastColor };
