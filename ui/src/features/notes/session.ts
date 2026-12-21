/**
 * One open note: detail loading, body saves debounced 400 ms ("● Saved" after the
 * write), meta patches (title, pin, kind), and `notes://changed` handling:
 * our own write echoes back with the `updated` we got from `note_save` and is
 * ignored; an external edit replaces the body when nothing is pending.
 */
import { createEffect, createSignal, on, onCleanup, type Accessor } from "solid-js";
import { toast } from "~/components/Toast";
import { call, commands, type NoteDetail, type NoteMetaPatch } from "~/ipc/client";
import { bumpNotes, cachedNote, getNote, onNotesChanged, rememberNote, type NoteRef } from "./store";

export const SAVE_DEBOUNCE_MS = 400;

export type SaveState = "saved" | "pending" | "error";

/** Body handed to the editor; `rev` bumps when the editor must replace its text. */
export type BodyDoc = { key: string; body: string; rev: number };

export function createNoteSession(ref: Accessor<NoteRef | null>) {
  const [detail, setDetail] = createSignal<NoteDetail | null>(null);
  const [doc, setDoc] = createSignal<BodyDoc | null>(null);
  const [saveState, setSaveState] = createSignal<SaveState>("saved");
  const [loading, setLoading] = createSignal(false);
  let pending: { ref: NoteRef; body: string } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let lastSavedUpdated: string | null = null;
  let rev = 0;
  let loadSeq = 0;

  async function flush(): Promise<void> {
    clearTimeout(timer);
    const p = pending;
    if (!p) return;
    pending = null;
    const r = await call(commands.noteSave(p.ref.projectId, p.ref.id, p.body));
    if (!r.ok) {
      setSaveState("error");
      toast.show({ title: "Couldn't save the note", meta: r.error.message, tone: "error" });
      return;
    }
    lastSavedUpdated = r.data.updated;
    const cur = ref();
    if (cur && cur.id === p.ref.id && cur.projectId === p.ref.projectId) {
      setDetail((d) => (d ? { ...d, body: p.body, item: { ...d.item, updated: r.data.updated } } : d));
      const d = detail();
      if (d) rememberNote(d);
      if (!pending) setSaveState("saved");
    }
  }

  async function load(r: NoteRef, opts: { keepBody?: boolean } = {}) {
    const seq = ++loadSeq;
    // Coming back from the reader: paint the note from the last load, then
    // refresh it quietly (owner review 4).
    if (!opts.keepBody && detail()?.item.id !== r.id) {
      const cached = cachedNote(r.projectId, r.id);
      if (cached) {
        setDetail(cached);
        setDoc({ key: `${r.projectId}/${r.id}`, body: cached.body, rev: ++rev });
      }
    }
    if (!opts.keepBody && detail()?.item.id !== r.id) setLoading(true);
    const d = await getNote(r.projectId, r.id);
    if (seq !== loadSeq) return;
    setLoading(false);
    const cur = ref();
    if (!cur || cur.id !== r.id || cur.projectId !== r.projectId) return;
    if (!d) {
      setDetail(null);
      setDoc(null);
      return;
    }
    const prevBody = detail()?.body;
    setDetail(d);
    if (!opts.keepBody || (d.body !== prevBody && !pending)) {
      setDoc({ key: `${r.projectId}/${r.id}`, body: d.body, rev: ++rev });
    }
  }

  createEffect(
    on(ref, (r, prev) => {
      if (prev && pending) void flush();
      lastSavedUpdated = null;
      setSaveState("saved");
      if (!r) {
        setDetail(null);
        setDoc(null);
        return;
      }
      if (prev && prev.id === r.id && prev.projectId === r.projectId) return;
      void load(r);
    }),
  );

  const off = onNotesChanged((pid, ids, removed) => {
    const r = ref();
    if (!r || r.projectId !== pid) return;
    if (removed.includes(r.id)) return;
    if (ids.length && !ids.includes(r.id)) {
      // Another note changed: backlinks may have changed; refresh metadata only.
      void load(r, { keepBody: true });
      return;
    }
    void (async () => {
      const d = await getNote(r.projectId, r.id);
      const cur = ref();
      if (!d || !cur || cur.id !== r.id) return;
      if (lastSavedUpdated && d.item.updated === lastSavedUpdated) {
        // Our own write: keep the editor as is, take the fresh metadata.
        setDetail((old) => (old ? { ...d, body: old.body } : d));
        return;
      }
      setDetail(d);
      if (!pending && d.body !== doc()?.body)
        setDoc({ key: `${r.projectId}/${r.id}`, body: d.body, rev: ++rev });
    })();
  });

  onCleanup(() => {
    off();
    void flush();
  });

  return {
    detail,
    doc,
    loading,
    saveState,
    /** The editor's text changed. */
    edit(body: string) {
      const r = ref();
      if (!r) return;
      pending = { ref: r, body };
      setSaveState("pending");
      clearTimeout(timer);
      timer = setTimeout(() => void flush(), SAVE_DEBOUNCE_MS);
    },
    flush,
    async update(patch: Partial<NoteMetaPatch>): Promise<boolean> {
      const r = ref();
      if (!r) return false;
      const full: NoteMetaPatch = { title: null, pinned: null, kind: null, tags: null, ...patch };
      const prev = detail();
      if (prev) {
        setDetail({
          ...prev,
          item: {
            ...prev.item,
            title: full.title ?? prev.item.title,
            pinned: full.pinned ?? prev.item.pinned,
            kind: full.kind ?? prev.item.kind,
          },
        });
      }
      const res = await call(commands.noteUpdate(r.projectId, r.id, full));
      if (!res.ok) {
        if (prev) setDetail(prev);
        toast.show({ title: "Couldn't update the note", meta: res.error.message, tone: "error" });
        return false;
      }
      setDetail((d) => (d ? { ...d, item: res.data } : d));
      const next = detail();
      if (next) rememberNote(next);
      bumpNotes(r.projectId, [r.id]);
      return true;
    },
    reload: () => {
      const r = ref();
      if (r) void load(r, { keepBody: true });
    },
    setDetail,
  };
}

export type NoteSession = ReturnType<typeof createNoteSession>;
