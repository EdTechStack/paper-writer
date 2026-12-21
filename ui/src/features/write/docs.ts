/**
 * Open documents of the writing session (one `DocModel` per project + path),
 * shared by every editor showing the file (Manuscript tabs, the Typst mode of
 * Document Settings). Ref-counted: the last `release` saves and closes the
 * buffer in Rust (`doc_save` + `doc_close`).
 *
 * The model owns the sync state (`DocSync`) and, while no editor shows the
 * file, the cached `EditorState` (undo history, selection), so switching tabs
 * or views keeps both.
 */
import { createSignal, type Accessor } from "solid-js";
import type { ChangeSet, EditorState } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { Annotation, Transaction } from "@codemirror/state";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type ConflictChoice,
  type DocExternal,
  type DocPatched,
  type DocSaved,
  type DocSnapshot,
} from "~/ipc/client";
import { DocSync, type RemoteKind } from "./docSync";

/** Marks transactions that came from Rust (not typed here): not sent back. */
export const remoteChange = Annotation.define<RemoteKind>();

export type ConflictState = "conflict" | "deleted" | null;

export type DocModel = {
  projectId: string;
  path: string;
  /** Resolves once `doc_open` returned (rejects never; check `error()`). */
  ready: Promise<void>;
  loaded: Accessor<boolean>;
  sync: () => DocSync | null;
  dirty: Accessor<boolean>;
  conflict: Accessor<ConflictState>;
  error: Accessor<AppError | null>;
  /** Editor currently showing the model (set by `TypstEditor`). */
  view: EditorView | null;
  /** Cached editor state while no view shows the file. */
  state: EditorState | null;
  /** First visible position when the file was last shown (scroll restore). */
  scrollPos: number | null;
  /** Flush pending edits and write to disk now (blur, tab switch). */
  save: () => Promise<void>;
  resolveConflict: (choice: ConflictChoice) => Promise<void>;
  /** Called by the editor when it detaches (stores the state for later). */
  detach: (view: EditorView) => void;
};

type Entry = { model: DocModel; refs: number; internal: Internal };
type Internal = {
  patched: (e: DocPatched) => void;
  external: (e: DocExternal) => void;
  saved: (e: DocSaved) => void;
  dispose: () => void;
};

const entries = new Map<string, Entry>();
const key = (projectId: string, path: string) => `${projectId}\u0000${path}`;

let listening = false;
function listen() {
  if (listening || !inTauri) return;
  listening = true;
  void events.docPatched.listen((e) => entries.get(key(e.payload.project_id, e.payload.path))?.internal.patched(e.payload));
  void events.docExternal.listen((e) => entries.get(key(e.payload.project_id, e.payload.path))?.internal.external(e.payload));
  void events.docSaved.listen((e) => entries.get(key(e.payload.project_id, e.payload.path))?.internal.saved(e.payload));
}

/** Test hook: deliver a doc event as if it came from Rust. */
export function emitDocEventForTests(
  kind: "patched" | "external" | "saved",
  payload: DocPatched | DocExternal | DocSaved,
) {
  const e = entries.get(key(payload.project_id, payload.path));
  if (!e) return;
  if (kind === "patched") e.internal.patched(payload as DocPatched);
  else if (kind === "external") e.internal.external(payload as DocExternal);
  else e.internal.saved(payload as DocSaved);
}

/** Open (or share) the model for `path`. Pair every call with `releaseDoc`. */
export function acquireDoc(projectId: string, path: string): DocModel {
  listen();
  const k = key(projectId, path);
  const existing = entries.get(k);
  if (existing) {
    existing.refs++;
    return existing.model;
  }
  const entry = create(projectId, path);
  entries.set(k, entry);
  return entry.model;
}

/** Release a model; the last release saves and closes the buffer. */
export function releaseDoc(model: DocModel) {
  const k = key(model.projectId, model.path);
  const e = entries.get(k);
  if (!e || e.model !== model) return;
  if (--e.refs > 0) return;
  entries.delete(k);
  void (async () => {
    await model.save();
    e.internal.dispose();
    await call(commands.docClose(model.projectId, model.path));
  })();
}

/** Model if some editor/tab has the file open (no ref taken). */
export function peekDoc(projectId: string, path: string): DocModel | undefined {
  return entries.get(key(projectId, path))?.model;
}

/** Save every open document of a project (leaving the view, ⌘S). */
export async function saveAllDocs(projectId: string) {
  await Promise.all([...entries.values()].filter((e) => e.model.projectId === projectId).map((e) => e.model.save()));
}

function create(projectId: string, path: string): Entry {
  const [loaded, setLoaded] = createSignal(false);
  const [dirty, setDirty] = createSignal(false);
  const [conflict, setConflict] = createSignal<ConflictState>(null);
  const [error, setError] = createSignal<AppError | null>(null);
  const [sync, setSync] = createSignal<DocSync | null>(null);
  let disposed = false;
  const early: Array<() => void> = [];

  const applyRemote = (changes: ChangeSet, kind: RemoteKind) => {
    if (changes.empty) return;
    const annotations: Annotation<unknown>[] = [remoteChange.of(kind)];
    // Rust-originated edits (Document Settings form, outline rename, fixes) are one
    // undoable step; re-syncs/reloads are not part of the user's history.
    if (kind !== "patch") annotations.push(Transaction.addToHistory.of(false));
    if (model.view) model.view.dispatch({ changes, annotations, scrollIntoView: false });
    else if (model.state) model.state = model.state.update({ changes, annotations }).state;
  };

  const adopt = (snap: DocSnapshot) => {
    const s = new DocSync(
      snap,
      {
        edit: (baseRev, changes) => call(commands.docEdit(projectId, path, baseRev, changes)),
        open: () => call(commands.docOpen(projectId, path)),
      },
      { applyRemote, onDirty: setDirty, onError: setError },
    );
    setDirty(snap.dirty);
    setConflict(snap.conflict ? "conflict" : null);
    setSync(s);
    setLoaded(true);
    for (const f of early.splice(0)) f();
  };

  const ready = (async () => {
    const r = await call(commands.docOpen(projectId, path));
    if (disposed) return;
    if (r.ok) adopt(r.data);
    else setError(r.error);
  })();

  const whenLoaded = (f: () => void) => (sync() ? f() : early.push(f));

  const save = async () => {
    const s = sync();
    if (!s) return;
    // Never hang a blur/tab switch on a dead backend.
    await Promise.race([s.idle(), new Promise((r) => setTimeout(r, 2000))]);
    if (!s.isDirty()) return;
    const r = await call(commands.docSave(projectId, path));
    if (!r.ok) setError(r.error);
  };

  const model: DocModel = {
    projectId,
    path,
    ready,
    loaded,
    sync,
    dirty,
    conflict,
    error,
    view: null,
    state: null,
    scrollPos: null,
    save,
    async resolveConflict(choice) {
      const s = sync();
      if (!s) return;
      if (choice === "mine") await s.idle();
      const r = await call(commands.docResolveConflict(projectId, path, choice));
      if (!r.ok) {
        setError(r.error);
        return;
      }
      setConflict(null);
      if (choice === "disk") s.reset(r.data);
      else {
        void s.resync(r.data);
        // "Keep mine" (also after the file was deleted): write the buffer back now.
        const w = await call(commands.docSave(projectId, path));
        if (!w.ok) setError(w.error);
      }
    },
    detach(view) {
      if (model.view !== view) return;
      model.state = view.state;
      model.view = null;
    },
  };

  /* eslint-disable solid/reactivity -- Tauri event handlers, untracked by design */
  const internal: Internal = {
    patched: (e) => whenLoaded(() => sync()?.patched(e)),
    external: (e) =>
      whenLoaded(() => {
        if (e.kind === "reloaded" && e.snapshot) void sync()?.resync(e.snapshot);
        else if (e.kind === "conflict") setConflict("conflict");
        else if (e.kind === "deleted") {
          // Deleted + a snapshot at another path = moved (rename / Folder pane).
          // The view follows the new path and releases this model; do not flash
          // a "deleted on disk" bar in between.
          if (e.snapshot && e.snapshot.path !== path) return;
          setConflict("deleted");
        }
      }),
    saved: (e) => whenLoaded(() => sync()?.saved(e.rev)),
    dispose: () => {
      disposed = true;
      sync()?.dispose();
    },
  };
  /* eslint-enable solid/reactivity */

  return { model, refs: 1, internal };
}
