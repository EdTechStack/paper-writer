/**
 * Hover tooltips (typst-ide `tooltip` via `engine_tooltip`): glass popover,
 * 12 px, ≤ 360 wide, after 500 ms of rest, never while scrolling (a scroll
 * closes the tooltip and suppresses new ones for a moment).
 *
 * Go to definition: ⌘-click or F12 → `engine_definition` → `editorNav.open`.
 */
import {
  closeHoverTooltips,
  EditorView,
  hasHoverTooltips,
  hoverTooltip,
  ViewPlugin,
  type Tooltip,
} from "@codemirror/view";
import type { Extension } from "@codemirror/state";
import { call, commands, type Jump, type TooltipDto } from "~/ipc/client";
import { primaryKey } from "~/lib/platform";
import { editorKeys } from "~/shell/shortcuts";
import { editorNav, type EditorContext } from "../seams";
import { citeKeyAt, isLibraryKey } from "./citeKey";

export const HOVER_DELAY_MS = 500;
/** Hovers are ignored this long after the last scroll event. */
export const SCROLL_QUIET_MS = 250;

type TooltipFetch = (projectId: string, path: string, offset: number) => Promise<TooltipDto | null>;
type DefinitionFetch = (projectId: string, path: string, offset: number) => Promise<Jump | null>;

const fetchTooltip: TooltipFetch = async (p, path, o) => {
  const r = await call(commands.engineTooltip(p, path, o));
  return r.ok ? r.data : null;
};
const fetchDefinition: DefinitionFetch = async (p, path, o) => {
  const r = await call(commands.engineDefinition(p, path, o));
  return r.ok ? r.data : null;
};

const lastScroll = new WeakMap<EditorView, number>();

const scrollGuard = ViewPlugin.fromClass(
  class {
    private onScroll: () => void;
    constructor(readonly view: EditorView) {
      this.onScroll = () => {
        lastScroll.set(view, performance.now());
        if (hasHoverTooltips(view.state)) view.dispatch({ effects: closeHoverTooltips });
      };
      view.scrollDOM.addEventListener("scroll", this.onScroll, { passive: true });
    }
    destroy() {
      this.view.scrollDOM.removeEventListener("scroll", this.onScroll);
    }
  },
);

export function scrolling(view: EditorView): boolean {
  const t = lastScroll.get(view);
  return t !== undefined && performance.now() - t < SCROLL_QUIET_MS;
}

/** Render typst-ide's tooltip: prose with `code` spans, or a code value. */
export function renderTooltip(t: TooltipDto): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "tw-hover";
  if (t.kind === "code") {
    const pre = document.createElement("pre");
    pre.className = "tw-hover-code";
    pre.textContent = t.value;
    dom.append(pre);
    return dom;
  }
  const text = t.value.trim();
  for (const [i, para] of text
    .split(/\n\s*\n/)
    .slice(0, 4)
    .entries()) {
    const p = document.createElement("p");
    p.className = i === 0 ? "tw-hover-p tw-hover-lead" : "tw-hover-p";
    para.split(/(`[^`]+`)/).forEach((chunk) => {
      if (chunk.startsWith("`") && chunk.endsWith("`") && chunk.length > 2) {
        const c = document.createElement("code");
        c.textContent = chunk.slice(1, -1);
        p.append(c);
      } else if (chunk) p.append(chunk.replace(/\s*\n\s*/g, " "));
    });
    dom.append(p);
  }
  return dom;
}

export function hoverExtension(ctx: EditorContext, fetch: TooltipFetch = fetchTooltip): Extension {
  return [
    scrollGuard,
    hoverTooltip(
      async (view, pos): Promise<Tooltip | null> => {
        if (scrolling(view)) return null;
        // Library papers get the Issue 3 paper popover instead (`library.tsx`).
        const line = view.state.doc.lineAt(pos);
        const cite = citeKeyAt(line.text, line.from, pos);
        if (cite && isLibraryKey(ctx.projectId, cite.key)) return null;
        const t = await fetch(ctx.projectId, ctx.path(), pos);
        if (!t || !t.value.trim() || scrolling(view)) return null;
        return { pos, above: true, create: () => ({ dom: renderTooltip(t) }) };
      },
      { hoverTime: HOVER_DELAY_MS, hideOnChange: true },
    ),
    hoverTheme,
  ];
}

/** Navigate to the definition of the symbol at `pos`. Resolves `true` when it jumped. */
export async function goToDefinition(
  view: EditorView,
  ctx: EditorContext,
  pos: number,
  fetch: DefinitionFetch = fetchDefinition,
) {
  const jump = await fetch(ctx.projectId, ctx.path(), pos);
  if (!jump || jump.kind !== "source") return false;
  // ⌘-click also added a cursor (CodeMirror's multi-cursor gesture); a jump replaces it.
  if (view.state.selection.ranges.length > 1) view.dispatch({ selection: { anchor: pos } });
  await editorNav.open({ path: jump.path, offset: jump.offset, flash: true });
  return true;
}

export function definitionExtension(ctx: EditorContext, fetch: DefinitionFetch = fetchDefinition): Extension {
  return [
    EditorView.domEventHandlers({
      click(e, view) {
        if (!primaryKey(e) || (e.metaKey && e.ctrlKey) || e.altKey || e.shiftKey || e.button !== 0) return false;
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos === null) return false;
        void goToDefinition(view, ctx, pos, fetch);
        return false;
      },
    }),
    editorKeys("editor", {
      "editor.definition": (view) => {
        void goToDefinition(view, ctx, view.state.selection.main.head, fetch);
        return true;
      },
    }),
  ];
}

const hoverTheme = EditorView.theme({
  ".cm-tooltip.cm-tooltip-hover": { border: "none", background: "transparent" },
  ".tw-hover": {
    boxSizing: "border-box",
    maxWidth: "360px",
    maxHeight: "240px",
    overflow: "auto",
    padding: "8px 10px",
    marginBottom: "4px",
    borderRadius: "var(--r-field)",
    background: "var(--glass-pop-bg)",
    WebkitBackdropFilter: "var(--glass-blur)",
    backdropFilter: "var(--glass-blur)",
    boxShadow: "var(--sh-glass-pop)",
    fontFamily: "var(--f-ui)",
    fontSize: "12px",
    lineHeight: "17px",
    color: "var(--c-text-2)",
    whiteSpace: "normal",
    WebkitFontSmoothing: "antialiased",
  },
  ".tw-hover-p": { margin: "0" },
  ".tw-hover-p + .tw-hover-p": { marginTop: "6px", color: "var(--c-text-3)" },
  ".tw-hover-lead": { color: "var(--c-text)" },
  ".tw-hover code, .tw-hover-code": {
    fontFamily: "var(--f-code)",
    fontSize: "11.5px",
    color: "var(--c-text)",
  },
  ".tw-hover-code": { margin: "0", whiteSpace: "pre-wrap", overflowWrap: "anywhere" },
});
