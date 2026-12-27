/**
 * Reusable Typst editor (Issue 2 §2.1): CodeMirror 6 bound to one file of the
 * project's DocumentStore. Used by the Manuscript view and by Document
 * Settings' Typst mode.
 *
 *   <TypstEditor projectId={id} path="template.typ" scrollTo={configOffset} onView={(v) => …} />
 *
 * - Opens the file with `doc_open`; local edits go to Rust once per animation
 *   frame (`doc_edit`, never awaited on the input path); `Conflict` re-syncs.
 * - `doc://patched` applies as one undoable transaction; `doc://external`
 *   reloads silently (cursor/scroll mapped) or shows the conflict bar.
 * - Saves on blur and when switching to another file (`doc_save`).
 * - Includes every extension from `registerEditorExtension` (live).
 */
import { createEffect, createSignal, on, onCleanup, onMount, Show, untrack } from "solid-js";
import { EditorSelection, EditorState, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { openSearchPanel } from "@codemirror/search";
import { cx } from "~/components/lib/overlay";
import { t } from "~/i18n";
import { registerAction } from "~/shell/actions";
import { acquireDoc, releaseDoc, remoteChange, type DocModel } from "./docs";
import { editorMetrics, editorSettings, fontStack } from "./editorSettings";
import {
  baseExtensions,
  hostCompartment,
  readOnlyCompartment,
  registeredCompartment,
  settingsCompartment,
  settingsExtension,
  syntaxCompartment,
} from "./editor/setup";
import { topVisiblePos } from "./editor/reveal";
import { editorExtensions, perfProbe, setCursorSync, type EditorContext } from "./seams";
import { typstFormatExtension } from "./editor/format";
import { typstSyntax } from "./syntax";
import { latexSyntax } from "./latex/syntax";
import "./intel"; // editor intelligence: completion, diagnostics, hover, spell (registers on import)
import s from "./TypstEditor.module.css";

export type CursorInfo = {
  path: string;
  /** UTF-16 offset of the main cursor. */
  offset: number;
  /** 1-based. */
  line: number;
  /** 1-based, in UTF-16 units. */
  col: number;
};

/** Saved per-file view state (Manuscript restores it from `ui_state`). */
export type ViewMemo = { anchor: number; head: number; top: number };

export type TypstEditorProps = {
  projectId: string;
  path: string;
  /** UTF-16 offset to scroll to the top of the viewport (on load and whenever it changes). */
  scrollTo?: number;
  class?: string;
  /** The live view (once per mount). */
  onView?: (view: EditorView) => void;
  /** Main cursor moved or the document changed. */
  onCursor?: (info: CursorInfo) => void;
  /** Document text changed (local or remote). */
  onDocChange?: (view: EditorView) => void;
  /** A file finished loading into the view. */
  onLoad?: (path: string, view: EditorView) => void;
  /** Cursor/scroll to restore when a file is first shown (Manuscript `ui_state`). */
  restore?: (path: string) => ViewMemo | undefined;
  /** Called with the file's cursor/scroll whenever the editor leaves a file. */
  onLeave?: (path: string, memo: ViewMemo) => void;
  readOnly?: boolean;
  /** Accessible name of the editable text (VoiceOver). */
  ariaLabel?: string;
};

// Highlighting/folding: Typst's wasm parser (loads on first use) and LaTeX's
// legacy `stex` stream mode.
const [syntaxExt] = createSignal<Extension>(typstSyntax());
const [latexExt] = createSignal<Extension>(latexSyntax());

export function TypstEditor(props: TypstEditorProps) {
  let host!: HTMLDivElement;
  let view: EditorView | undefined;
  const [model, setModel] = createSignal<DocModel | null>(null);
  const [loaded, setLoaded] = createSignal(false);
  let lastKeyAt: number | null = null;

  const ctx: EditorContext = {
    get projectId() {
      return props.projectId;
    },
    path: () => props.path,
    view: () => view,
    rev: () => model()?.sync()?.rev ?? 0,
  };

  const cursorInfo = (v: EditorView): CursorInfo => {
    const head = v.state.selection.main.head;
    const line = v.state.doc.lineAt(head);
    return { path: props.path, offset: head, line: line.number, col: head - line.from + 1 };
  };

  const hostExtension = (): Extension => [
    // CodeMirror callbacks are event handlers (untracked by design).
    // eslint-disable-next-line solid/reactivity
    EditorView.updateListener.of((u) => {
      const m = model();
      if (!m || m.view !== u.view) return;
      for (const tr of u.transactions) {
        if (!tr.docChanged || tr.annotation(remoteChange)) continue;
        if (tr.isUserEvent("input") || tr.isUserEvent("delete")) {
          perfProbe.keydown(lastKeyAt ?? performance.now());
          lastKeyAt = null;
        }
        m.sync()?.local(tr.changes);
      }
      if (u.docChanged) props.onDocChange?.(u.view);
      if (u.selectionSet || u.docChanged) {
        const info = cursorInfo(u.view);
        setCursorSync({ projectId: props.projectId, path: props.path, offset: info.offset });
        props.onCursor?.(info);
      }
    }),
    EditorView.domEventHandlers({
      keydown: () => {
        lastKeyAt = performance.now();
        return false;
      },
      blur: () => {
        void model()?.save();
        return false;
      },
    }),
  ];

  const registered = (): Extension =>
    editorExtensions().map((e) => {
      try {
        return e.factory(ctx);
      } catch (err) {
        console.error(`[editor] extension ${e.id} failed`, err);
        return [];
      }
    });

  /** Language highlighting/folding for prose files (refs.bib stays plain). */
  const syntaxFor = (): Extension =>
    props.path.endsWith(".typ")
      ? [syntaxExt(), typstFormatExtension()]
      : props.path.endsWith(".tex")
        ? latexExt()
        : [];

  const readOnlyExt = () => [EditorState.readOnly.of(!!props.readOnly), EditorView.editable.of(!props.readOnly)];

  const reconfigureAll = () => [
    settingsCompartment.reconfigure(settingsExtension(untrack(editorSettings))),
    syntaxCompartment.reconfigure(untrack(syntaxFor)),
    registeredCompartment.reconfigure(untrack(registered)),
    hostCompartment.reconfigure(hostExtension()),
    readOnlyCompartment.reconfigure(untrack(readOnlyExt)),
  ];

  const freshState = (doc: string, memo?: ViewMemo) =>
    EditorState.create({
      doc,
      selection: memo ? EditorSelection.single(Math.min(memo.anchor, doc.length), Math.min(memo.head, doc.length)) : undefined,
      extensions: [
        EditorView.contentAttributes.of({ "aria-label": props.ariaLabel ?? t("write.editor.textAria") }),
        baseExtensions(),
        settingsCompartment.of(settingsExtension(untrack(editorSettings))),
        syntaxCompartment.of(untrack(syntaxFor)),
        registeredCompartment.of(untrack(registered)),
        hostCompartment.of(hostExtension()),
        readOnlyCompartment.of(untrack(readOnlyExt)),
      ],
    });

  const memoOf = (v: EditorView): ViewMemo => {
    const sel = v.state.selection.main;
    return { anchor: sel.anchor, head: sel.head, top: topVisiblePos(v) };
  };

  const leave = (m: DocModel) => {
    if (view && m.view === view) {
      const memo = memoOf(view);
      m.scrollPos = memo.top;
      props.onLeave?.(m.path, memo);
      m.detach(view);
    }
    void m.save();
    releaseDoc(m);
  };

  const scrollToPos = (pos: number) => {
    if (!view) return;
    view.dispatch({
      effects: EditorView.scrollIntoView(Math.min(pos, view.state.doc.length), { y: "start", yMargin: 0 }),
    });
  };

  const show = async (m: DocModel) => {
    await m.ready;
    if (model() !== m || !view) return;
    const sync = m.sync();
    if (!sync) return; // error() is shown
    let top: number | undefined;
    if (m.state) {
      view.setState(m.state.update({ effects: reconfigureAll() }).state);
      m.state = null;
      top = m.scrollPos ?? undefined;
    } else {
      const memo = props.restore?.(m.path);
      view.setState(freshState(sync.localText().toString(), memo));
      top = memo?.top;
    }
    m.view = view;
    setLoaded(true);
    const scroll = props.scrollTo ?? top;
    if (scroll !== undefined && scroll > 0) scrollToPos(scroll);
    const info = cursorInfo(view);
    props.onCursor?.(info);
    props.onLoad?.(m.path, view);
  };

  onMount(() => {
    view = new EditorView({ parent: host, state: EditorState.create({ doc: "", extensions: [EditorView.editable.of(false)] }) });
    // Keyboard users must be able to scroll the editor without focusing the text first.
    view.scrollDOM.tabIndex = 0;
    props.onView?.(view);
    onCleanup(
      registerAction("search.contextual", () => {
        if (view && view.dom.isConnected && view.dom.offsetParent !== null) openSearchPanel(view);
      }),
    );
  });

  createEffect(
    on(
      () => [props.projectId, props.path] as const,
      ([projectId, path]) => {
        const prev = untrack(model);
        if (prev && prev.projectId === projectId && prev.path === path) return;
        if (prev) leave(prev);
        setLoaded(false);
        const m = acquireDoc(projectId, path);
        setModel(m);
        void show(m);
      },
    ),
  );

  onCleanup(() => {
    const m = untrack(model);
    if (m) leave(m);
    view?.destroy();
    view = undefined;
  });

  // Live reconfiguration: settings, syntax, registered extensions, read-only.
  createEffect(
    on(editorSettings, (st) => {
      host.style.setProperty("--ed-font", fontStack(st.fontFamily));
      host.style.setProperty("--ed-size", `${st.fontSize}px`);
      const m = editorMetrics(st.fontSize);
      host.style.setProperty("--ed-line", `${m.lineHeight}px`);
      host.style.setProperty("--ed-gutter-size", `${m.gutterSize}px`);
      if (view && loaded()) view.dispatch({ effects: settingsCompartment.reconfigure(settingsExtension(st)) });
    }),
  );
  createEffect(on(syntaxExt, () => loaded() && view?.dispatch({ effects: syntaxCompartment.reconfigure(syntaxFor()) }), { defer: true }));
  createEffect(on(editorExtensions, () => loaded() && view?.dispatch({ effects: registeredCompartment.reconfigure(registered()) }), { defer: true }));
  createEffect(
    on(
      () => props.readOnly,
      () => loaded() && view?.dispatch({ effects: readOnlyCompartment.reconfigure(readOnlyExt()) }),
      { defer: true },
    ),
  );
  createEffect(
    on(
      () => props.scrollTo,
      (pos) => {
        if (pos !== undefined && loaded()) scrollToPos(pos);
      },
      { defer: true },
    ),
  );

  const conflict = () => model()?.conflict() ?? null;
  const error = () => (loaded() ? null : model()?.error());

  return (
    <div class={cx(s.root, props.class)}>
      <Show when={conflict()}>
        <div class={s.conflict} role="alert">
          <span class={s.conflictText}>
            {conflict() === "deleted" ? t("write.conflict.deleted") : t("write.conflict.changed")}
          </span>
          <span class={s.dot}>·</span>
          <button type="button" class={s.conflictAction} onClick={() => void model()?.resolveConflict("disk")}>
            {conflict() === "deleted" ? t("write.conflict.discard") : t("write.conflict.reload")}
          </button>
          <span class={s.dot}>·</span>
          <button type="button" class={s.conflictAction} onClick={() => void model()?.resolveConflict("mine")}>
            {t("write.conflict.keepMine")}
          </button>
        </div>
      </Show>
      <div ref={host} class={s.editor} data-loaded={loaded() || undefined} />
      <Show when={error()}>
        <div class={s.error} role="alert">
          {error()!.message}
        </div>
      </Show>
    </div>
  );
}
