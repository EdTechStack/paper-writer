/**
 * Editor intelligence (Issue 2 §2.1, §4, §5): everything "smart" inside the
 * Typst editor, plugged in through the seams in `../seams.ts`. Importing this
 * module registers everything (side effects only, idempotent):
 *
 *   import "~/features/write/intel";
 *
 * | Extension id         | What                                                        |
 * |----------------------|-------------------------------------------------------------|
 * | `intel.completion`   | CM6 autocompletion with the 03A glass popover + providers   |
 * |                      | (typst-ide at 0, grouped `@` references/labels at 5)        |
 * | `intel.diagnostics`  | lint underlines, error lines, 03E inline card, ⌘. / Esc     |
 * | `intel.hover`        | typst-ide hover tooltips (500 ms), ⌘-click / F12 definition |
 * | `intel.spell`        | spell check of visible lines, right-click / ⌘; menu         |
 *
 * ## Completion providers (how Issue 3 adds the library `@` provider)
 *
 *   registerCompletionProvider({
 *     id: "library", priority: 10, trigger: /@[\w:-]*$/,
 *     hints: "↩ cite · ⌥↩ with page · ⌘↩ quote",
 *     complete: async ({ lineBefore, offset, signal }) => ({
 *       from: offset - (lineBefore.match(/@[\w:-]*$/)![0].length),
 *       source: "From your Library · 2 of 128",
 *       rows: [{ title: "Tessera: Learning to Retrieve…", subtitle: "@corrigan2024segmentlevel",
 *                meta: "Corrigan et al. · ICLR 2024 · 12 highlights", thumb: { kind: "paper", highlighted: true },
 *                apply: "@corrigan2024segmentlevel", alternatives: { alt: "@corrigan2024segmentlevel[p.~]", mod: "…" } }],
 *     }),
 *   });
 *
 * - Asked when `trigger` matches the text before the cursor (no trigger = asked in
 *   completable contexts while typing and always on ⌃Space). All eligible
 *   providers run in parallel with one `AbortSignal` that fires on the next edit.
 * - **Highest priority with ≥ 1 row wins** (typst-ide is priority 0): its rows,
 *   `from`, footer `source` and `hints` are shown; rows keep the provider's order.
 * - **Grouped answers** (Issue 2b §B3): set `groups: [{ label, total }]` and
 *   `group` on every row (rows of a group contiguous). The popover draws an
 *   eyebrow header per group (not selectable), the footer shows "<group> · <rows
 *   shown> of <total>" for the active row plus that row's provider `hints`.
 *   Grouped answers of all providers are merged: groups by provider priority,
 *   then the provider's order; rows whose `apply` a higher provider already
 *   offers are dropped; plain answers (typst-ide's `@` labels) are hidden. The
 *   built-in `refs` provider (priority 5) answers `@` with References, Chapters,
 *   Sections, Figures, Tables, Equations, Listings, so Issue 3's library provider
 *   only adds `{ label: "From your Library", … }` and lands above "References".
 *   Row layouts: `thumb: paper` + `title` / `detail` / `subtitle` (reference
 *   card); `thumb: icon` + `prefix` + `title` + `subtitle` (one line, label right).
 * - `apply` replaces `from..cursor`; with `snippet: true` it is a CM6 snippet
 *   template (`${}` / `${name}` fields, Tab to the next field; escape literal
 *   braces as `\{` `\}`). `alternatives.alt` / `.mod` are applied on ⌥↩ / ⌘↩.
 * - `thumb`: `{ kind: "paper" }` = 22×28 mini page; `{ kind: "icon", name }` takes a
 *   `~/design/icons` name, or `typst-<kind>` for a syntax-colored kind badge.
 *
 * Issue 3 (`library.tsx`): the library provider is registered here, plus the
 * `@key` paper hover and the "Add to refs.bib…" handler.
 *
 * Other hooks: `setAddReferenceHandler` (Issue 3 Add Paper sheet for unknown
 * cite keys), `openCompletionForScreen(view)` (03A deep link).
 */
import { tooltips, type EditorView } from "@codemirror/view";
import type { Extension } from "@codemirror/state";
import { registerCompletionProvider, registerEditorExtension, type EditorContext } from "../seams";
import { completionExtension } from "./completion/extension";
import { createLatexCitesProvider } from "./completion/latexCites";
import { createRefsProvider } from "./completion/refsProvider";
import { createTypstProvider } from "./completion/typstProvider";
import { diagnosticsExtension, intelContext } from "./diagnostics/extension";
import { definitionExtension, hoverExtension } from "./hover";
import { installLibraryIntel } from "./library";
import { installIntelOverlays } from "./overlays";
import { quotePasteExtension } from "./paste";
import { spellExtension } from "./spell/extension";

const isTyp = (ctx: EditorContext) => ctx.path().endsWith(".typ");
const isProse = (ctx: EditorContext) => isTyp(ctx) || ctx.path().endsWith(".tex");

/** Popovers stay inside the editor column (03A: the cite popover is clamped 10 px from its right edge). */
function editorSpace(view: EditorView) {
  const r = view.dom.getBoundingClientRect();
  return { top: 0, left: r.left, right: r.right - 10, bottom: window.innerHeight };
}

let installed = false;

export function installEditorIntel() {
  if (installed) return;
  installed = true;
  registerCompletionProvider(createTypstProvider());
  registerCompletionProvider(createRefsProvider());
  registerEditorExtension("intel.context", (ctx): Extension => [
    intelContext.of(ctx),
    tooltips({ tooltipSpace: editorSpace }),
  ]);
  registerEditorExtension("intel.completion", (ctx) => (isProse(ctx) ? completionExtension(ctx) : []));
  registerEditorExtension("intel.diagnostics", () => diagnosticsExtension());
  registerEditorExtension("intel.hover", (ctx) =>
    isProse(ctx) ? [hoverExtension(ctx), definitionExtension(ctx)] : [],
  );
  registerEditorExtension("intel.spell", (ctx) => (isTyp(ctx) ? spellExtension(ctx) : []));
  registerEditorExtension("intel.paste", (ctx) => (isProse(ctx) ? quotePasteExtension(ctx) : []));
  installIntelOverlays();
  registerCompletionProvider(createLatexCitesProvider(installLibraryIntel()));
}

installEditorIntel();

export { openCompletionForScreen } from "./completion/extension";
export { setAddReferenceHandler } from "./diagnostics/fixes";
export { applyFirstFix } from "./diagnostics/extension";
