/**
 * CodeMirror 6 setup for `.typ` editors (Issue 2 §2.1). Instance-independent
 * extensions live in `baseExtensions()`; everything that depends on settings,
 * the hosting editor or other slices sits in compartments, so a cached
 * `EditorState` can be re-attached to another editor and reconfigured live.
 */
import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, codeFolding, foldKeymap, indentOnInput } from "@codemirror/language";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState, StateEffect, StateField, type Extension } from "@codemirror/state";
import {
  crosshairCursor,
  Decoration,
  drawSelection,
  dropCursor,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import { editorKeys } from "~/lib/editorKeys";
import { formatKeymap } from "./format";
import { createSearchPanel } from "./searchPanel";

/** Settings-driven parts (line numbers, wrapping). */
export const settingsCompartment = new Compartment();
/** Highlighting/folding from the syntax slice (`typstSyntax()`), once loaded. */
export const syntaxCompartment = new Compartment();
/** Extensions registered through `registerEditorExtension` (seams.ts). */
export const registeredCompartment = new Compartment();
/** Per-editor hooks (update listener, DOM handlers) of the editor showing the state. */
export const hostCompartment = new Compartment();
/** Read-only (LaTeX projects, conflict bar while resolving). */
export const readOnlyCompartment = new Compartment();

export function settingsExtension(s: { lineNumbers: boolean; wrapLines: boolean }): Extension {
  return [s.lineNumbers ? [lineNumbers(), highlightActiveLineGutter()] : [], s.wrapLines ? EditorView.lineWrapping : []];
}

// ── Line flash (jump targets): `#2F6BEB1F` fading over 600 ms ─────────────────

export const flashLineEffect = StateEffect.define<number | null>();
const flashMark = Decoration.line({ class: "tw-flash-line" });

export const flashField = StateField.define({
  create: () => Decoration.none,
  update(deco, tr) {
    deco = deco.map(tr.changes);
    for (const e of tr.effects) {
      if (!e.is(flashLineEffect)) continue;
      if (e.value === null) deco = Decoration.none;
      else {
        const line = tr.state.doc.lineAt(Math.min(e.value, tr.state.doc.length));
        deco = Decoration.set([flashMark.range(line.from)]);
      }
    }
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** Flash the line containing `pos` (removed after the CSS fade). */
export function flashLine(view: EditorView, pos: number) {
  view.dispatch({ effects: flashLineEffect.of(pos) });
  setTimeout(() => {
    if (view.dom.isConnected) view.dispatch({ effects: flashLineEffect.of(null) });
  }, 650);
}

/**
 * The current-line tint is painted above CodeMirror's selection layer, so it
 * would hide a selection inside that line. While any text is selected the
 * editor gets `tw-has-selection` and the tint is switched off (CSS).
 */
const hasSelectionClass = EditorView.editorAttributes.compute(["selection"], (state) => ({
  class: state.selection.ranges.some((r) => !r.empty) ? "tw-has-selection" : "",
}));

export function baseExtensions(): Extension {
  return [
    history(),
    drawSelection({ cursorBlinkRate: 1060 }),
    dropCursor(),
    EditorState.allowMultipleSelections.of(true),
    indentOnInput(),
    bracketMatching(),
    closeBrackets(),
    codeFolding({ placeholderText: "…" }),
    rectangularSelection({ eventFilter: (e) => e.altKey && !e.metaKey && !e.ctrlKey }),
    crosshairCursor({ key: "Alt" }),
    highlightActiveLine(),
    hasSelectionClass,
    highlightSelectionMatches(),
    // Completion UI comes from editor intelligence (registerEditorExtension).
    search({ top: true, createPanel: createSearchPanel }),
    flashField,
    EditorState.tabSize.of(2),
    keymap.of([
      ...formatKeymap,
      ...closeBracketsKeymap,
      ...editorKeys([...defaultKeymap, ...searchKeymap, ...historyKeymap, ...foldKeymap]),
      indentWithTab,
    ]),
  ];
}
