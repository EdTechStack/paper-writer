/**
 * The note body: CodeMirror 6 with markdown + live preview (07A editor, 03D
 * window, 03B expanded card read-only). The host passes the text as a
 * `BodyDoc`; a new `rev` replaces the content (note switch, external edit).
 */
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { EditorState, type Extension } from "@codemirror/state";
import { drawSelection, EditorView, keymap, placeholder as cmPlaceholder } from "@codemirror/view";
import { createEffect, on, onCleanup, onMount } from "solid-js";
import { cx } from "~/components";
import { editorKeys as stockEditorKeys } from "~/lib/editorKeys";
import { editorKeys } from "~/shell/shortcuts";
import { continueList, toggleBold, toggleItalic } from "./editor/commands";
import { noteCompletion, type CompletionDeps } from "./editor/completion";
import { noteInteractions, type InteractionDeps } from "./editor/interactions";
import { livePreview, setAttribution, type QuoteAttribution } from "./editor/livePreview";
import { notePasteExtension } from "./editor/paste";
import { noteSearch, setNoteSearch } from "./editor/search";
import { noteTheme } from "./editor/theme";
import type { BodyDoc } from "./session";
import s from "./NoteBody.module.css";

export type NoteBodyVariant = "note" | "window" | "card" | "panel";

export type NoteBodyProps = {
  doc: BodyDoc | null;
  /** Project of the open note (quote paste checks its library). */
  projectId?: () => string;
  variant?: NoteBodyVariant;
  readOnly?: boolean;
  attribution?: QuoteAttribution | null;
  /** 07B: words to highlight. */
  search?: string;
  placeholder?: string;
  onChange?: (body: string) => void;
  onView?: (view: EditorView | undefined) => void;
  /** Escape / ⌘↩ etc. from the host. */
  extraKeys?: Parameters<typeof keymap.of>[0];
  completion?: CompletionDeps;
  interactions?: InteractionDeps;
  class?: string;
};

export function NoteBody(props: NoteBodyProps) {
  let host!: HTMLDivElement;
  let view: EditorView | undefined;
  let applying = false;

  const extensions = (): Extension[] => [
    history(),
    drawSelection({ cursorBlinkRate: 1060 }),
    EditorView.lineWrapping,
    markdown({ base: markdownLanguage, addKeymap: false }),
    livePreview(),
    noteSearch(),
    noteTheme,
    EditorState.readOnly.of(!!props.readOnly),
    EditorView.editable.of(!props.readOnly),
    props.placeholder ? cmPlaceholder(props.placeholder) : [],
    props.completion && !props.readOnly ? noteCompletion(props.completion) : [],
    props.projectId && !props.readOnly ? notePasteExtension(props.projectId) : [],
    props.interactions ? noteInteractions(props.interactions) : [],
    editorKeys("editor", { "editor.bold": toggleBold, "editor.italic": toggleItalic }),
    keymap.of([
      ...(props.extraKeys ?? []),
      { key: "Enter", run: continueList },
      ...stockEditorKeys([...defaultKeymap, ...historyKeymap]),
    ]),
    EditorView.updateListener.of((u) => {
      if (u.docChanged && !applying) props.onChange?.(u.state.doc.toString());
    }),
    EditorView.contentAttributes.of({ "aria-label": "Note text", spellcheck: "true" }),
  ];

  const create = (text: string) => {
    view?.destroy();
    view = new EditorView({
      parent: host,
      state: EditorState.create({ doc: text, extensions: extensions() }),
    });
    if (props.attribution) view.dispatch({ effects: setAttribution.of(props.attribution) });
    if (props.search) view.dispatch({ effects: setNoteSearch.of({ query: props.search }) });
    props.onView?.(view);
  };

  onMount(() => create(props.doc?.body ?? ""));
  onCleanup(() => {
    props.onView?.(undefined);
    view?.destroy();
    view = undefined;
  });

  // New note / external edit: replace the text (new state when the note changed, keeps undo otherwise).
  let lastKey = props.doc?.key;
  createEffect(
    on(
      () => props.doc,
      (d) => {
        if (!view) return;
        const text = d?.body ?? "";
        if (d?.key !== lastKey) {
          lastKey = d?.key;
          create(text);
          return;
        }
        if (view.state.doc.toString() === text) return;
        applying = true;
        const head = Math.min(view.state.selection.main.head, text.length);
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: text },
          selection: { anchor: head },
        });
        applying = false;
      },
      { defer: true },
    ),
  );
  createEffect(
    on(
      () => props.attribution,
      (a) => view?.dispatch({ effects: setAttribution.of(a ?? null) }),
      { defer: true },
    ),
  );
  createEffect(
    on(
      () => props.search ?? "",
      (q) => view?.dispatch({ effects: setNoteSearch.of({ query: q }) }),
      { defer: true },
    ),
  );

  return <div ref={host} class={cx(s.body, s[props.variant ?? "note"], props.class)} />;
}
