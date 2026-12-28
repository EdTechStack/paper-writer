/**
 * CodeMirror wiring of the completion framework: one `autocompletion` source
 * that asks the registered providers (`registry.ts`), maps their rows to CM
 * completions (snippets via `snippet()`), renders the 03A glass popover
 * (`render.ts` + `theme.ts`) and handles the provider's ⌥↩ / ⌘↩ alternatives.
 */
import {
  autocompletion,
  closeCompletion,
  completionStatus,
  currentCompletions,
  insertCompletionText,
  pickedCompletion,
  selectedCompletion,
  snippet,
  startCompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
  type CompletionSection,
} from "@codemirror/autocomplete";
import { Prec, type EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import {
  completionProviders,
  type CompletionProvider,
  type CompletionRow,
  type EditorContext,
} from "../../seams";
import { LIBRARY_GROUP } from "./libraryProvider";
import { resolveCompletion } from "./registry";
import { groupLabel, isLineRow, renderFooter, renderGroupHeader, renderRow } from "./render";
import { completionTheme } from "./theme";

/** Shared by the options of one provider answer (footer, alternatives). */
type ResponseMeta = {
  from: number;
  source?: string;
  hints?: string;
  provider: CompletionProvider;
  /** Grouped answers: the row's group, for the footer "References · 2 of 17". */
  group?: { label: string; shown: number; total: number };
};
export type TwCompletion = Completion & { row: CompletionRow; meta: ResponseMeta };

export const COMPLETE_CLASS = "tw-complete";

/**
 * When typing (not ⌃Space), only ask providers in completable contexts so prose
 * typing doesn't hit the engine on every key: `#func`, `@label`, `<label`,
 * `.field`, math, call arguments and indented code identifiers. Providers with
 * their own `trigger` (e.g. the Issue 3 library `@`) are asked whenever it matches.
 */
const IMPLICIT = /(?:[#@<.][\w.:-]*|\$[^$]*|[(,:{]\s*[\w-]*|\\[A-Za-z@]*|^\s+[\w-]+)$/;

export function completionSource(
  ctx: EditorContext,
  providers: () => readonly CompletionProvider[] = completionProviders,
) {
  return async (cx: CompletionContext): Promise<CompletionResult | null> => {
    const line = cx.state.doc.lineAt(cx.pos);
    const lineBefore = cx.state.sliceDoc(line.from, cx.pos);
    const all = providers();
    const asked = cx.explicit || IMPLICIT.test(lineBefore) ? all : all.filter((p) => p.trigger);
    if (!asked.length) return null;

    const ac = new AbortController();
    cx.addEventListener("abort", () => ac.abort(), { onDocChange: true });
    const r = await resolveCompletion(asked, {
      projectId: ctx.projectId,
      path: ctx.path(),
      offset: cx.pos,
      lineBefore,
      docText: cx.state.doc.toString(),
      explicit: cx.explicit,
      signal: ac.signal,
    });
    if (!r || cx.aborted) return null;
    const clamp = (f: number) => Math.max(line.from, Math.min(f, cx.pos));
    const from = clamp(r.from);
    const grouped = !!r.groups?.length;
    const sections = new Map<string, CompletionSection>();
    const metas = new Map<string, ResponseMeta>();
    const metaFor = (
      provider: CompletionProvider,
      f: number,
      group: string | undefined,
      rowHints: string | undefined,
    ): ResponseMeta => {
      const key = `${provider.id}\u0000${f}\u0000${group ?? ""}\u0000${rowHints ?? ""}`;
      let m = metas.get(key);
      if (!m) {
        const g = grouped && group ? r.groups!.find((x) => x.label === group) : undefined;
        const shown = g ? r.rows.filter((x) => x.group === group).length : 0;
        m = {
          from: f,
          source: grouped ? undefined : r.source,
          hints: rowHints ?? provider.hints,
          provider,
          group: g ? { label: g.label, shown, total: g.total } : undefined,
        };
        metas.set(key, m);
      }
      return m;
    };
    const sectionFor = (label: string): CompletionSection => {
      let sec = sections.get(label);
      if (!sec) {
        sec = { name: label, rank: sections.size, header: () => renderGroupHeader(label) };
        sections.set(label, sec);
      }
      return sec;
    };
    // `filter: false` keeps the provider's order (providers rank their own rows);
    // grouped rows become CM sections (headers are not options, so ↑↓ skip them).
    const options: TwCompletion[] = r.items.map(({ row, provider, from: itemFrom }) => {
      const f = clamp(itemFrom);
      const text = row.snippet ? snippet(row.apply) : row.apply;
      return {
        label: row.title,
        detail: row.subtitle,
        apply: f === from ? text : applyFrom(text, f),
        section: grouped && row.group ? sectionFor(row.group) : undefined,
        row,
        meta: metaFor(provider, f, row.group, row.hints),
      };
    });
    return { from, options, filter: false };
  };
}

/** Rows of a merged answer whose provider replaces from another offset than the winner. */
function applyFrom(text: string | ReturnType<typeof snippet>, from: number): Completion["apply"] {
  return (view, completion, _from, to) => {
    if (typeof text !== "string") return text(view, completion, from, to);
    view.dispatch({
      ...insertCompletionText(view.state, text, from, to),
      annotations: pickedCompletion.of(completion),
      userEvent: "input.complete",
    });
  };
}

/** True while the open popover shows a grouped answer (03A `@` popover). */
export function isGroupedOpen(state: EditorState): boolean {
  const first = currentCompletions(state)[0] as TwCompletion | undefined;
  return !!first?.section;
}

/** ⌥↩ / ⌘↩ / ⇧↩: apply the selected row's alternative text ("with page", "quote", "in the sentence"). */
export function applyAlternative(view: EditorView, key: "alt" | "mod" | "shift"): boolean {
  if (completionStatus(view.state) !== "active") return false;
  const c = selectedCompletion(view.state) as TwCompletion | null;
  if (!c) return false;
  const text = c.row.alternatives?.[key];
  const head = view.state.selection.main.head;
  // A provider can own ⌘↩ even when the row has no alternative text (LaTeX inside `\autocite{}`).
  if (text === undefined) {
    if (key === "mod" && c.meta.provider.onAlternative?.(key, c.row, { view, from: c.meta.from, to: head })) {
      closeCompletion(view);
      return true;
    }
    // Plain BibTeX has no prose command: ⇧↩ does nothing, not a newline.
    return key === "shift";
  }
  closeCompletion(view);
  if (c.meta.provider.onAlternative?.(key, c.row, { view, from: c.meta.from, to: head })) return true;
  if (text.includes("${")) {
    // Snippet field = where the cursor goes (`@key[p. |]`).
    snippet(text)(view, c, c.meta.from, head);
    return true;
  }
  view.dispatch({
    ...insertCompletionText(view.state, text, c.meta.from, head),
    userEvent: "input.complete",
  });
  return true;
}

/** Appends/updates the footer ("From your Library · 2 of 128" | key hints) of the open popover. */
const footerPlugin = ViewPlugin.fromClass(
  class {
    constructor(readonly view: EditorView) {}
    update(u: ViewUpdate) {
      if (completionStatus(u.state) === null && completionStatus(u.startState) === null) return;
      u.view.requestMeasure({ read: () => null, write: () => syncFooter(this.view) });
    }
  },
);

function findPopover(view: EditorView): HTMLElement | null {
  return (
    view.dom.querySelector<HTMLElement>(`.${COMPLETE_CLASS}`) ??
    view.dom.ownerDocument.querySelector<HTMLElement>(`.${COMPLETE_CLASS}`)
  );
}

export function syncFooter(view: EditorView) {
  const dom = findPopover(view);
  if (!dom) return;
  const c = selectedCompletion(view.state) as TwCompletion | null;
  const g = c?.meta.group;
  // The library picker shows its four (or three) key hints on one line, centered
  // (03I, Issue 11): no group count beside them.
  const libraryHints = g?.label === LIBRARY_GROUP && !!c?.meta.hints;
  const source = libraryHints ? undefined : g ? `${groupLabel(g.label)} · ${g.shown} of ${g.total}` : c?.meta.source;
  const hints = c?.meta.hints;
  const existing = dom.querySelector<HTMLElement>(":scope > .tw-c-footer");
  if (!source && !hints) {
    existing?.remove();
    return;
  }
  const key = `${source ?? ""}\u0000${hints ?? ""}`;
  if (existing?.dataset.key === key) return;
  const footer = renderFooter(source, hints);
  footer.dataset.key = key;
  footer.classList.toggle("tw-c-footer-center", !source);
  if (existing) existing.replaceWith(footer);
  else dom.append(footer);
}

/**
 * The popover's option list scrolls; axe (and keyboard users) need the scroll
 * container itself to be reachable. CM creates it without a tabindex, so mark
 * it focusable when the tooltip appears (observer: no per-keystroke queries).
 */
const tooltipFocusPlugin = ViewPlugin.fromClass(
  class {
    private observer: MutationObserver;
    constructor(readonly view: EditorView) {
      this.observer = new MutationObserver(() => this.fix());
      this.observer.observe(view.dom, { childList: true, subtree: true });
      this.fix();
    }
    private fix() {
      for (const el of this.view.dom.querySelectorAll<HTMLElement>(".cm-tooltip-autocomplete > ul")) {
        if (el.tabIndex !== 0) el.tabIndex = 0;
      }
    }
    destroy() {
      this.observer.disconnect();
    }
  },
);

export function completionExtension(ctx: EditorContext): Extension {
  return [
    autocompletion({
      override: [completionSource(ctx)],
      icons: false,
      addToOptions: [{ render: (c) => renderRow((c as TwCompletion).row), position: 10 }],
      tooltipClass: (state) => (isGroupedOpen(state) ? `${COMPLETE_CLASS} tw-complete-grouped` : COMPLETE_CLASS),
      optionClass: (c) => {
        const row = (c as TwCompletion).row;
        if (!row?.group) return "tw-c-option";
        return isLineRow(row) ? "tw-c-option tw-c-grouped tw-c-line" : "tw-c-option tw-c-grouped";
      },
      maxRenderedOptions: 60,
    }),
    Prec.highest(
      keymap.of([
        { key: "Alt-Enter", run: (v) => applyAlternative(v, "alt") },
        { key: "Mod-Enter", run: (v) => applyAlternative(v, "mod") },
        { key: "Shift-Enter", run: (v) => applyAlternative(v, "shift") },
      ]),
    ),
    footerPlugin,
    tooltipFocusPlugin,
    completionTheme,
  ];
}

/**
 * Deep links (03A): open the completion popover at the cursor as if the user
 * pressed ⌃Space. Resolves `true` once it is visible (or `false` after `timeoutMs`).
 */
export async function openCompletionForScreen(view: EditorView, timeoutMs = 4000): Promise<boolean> {
  // A snapshot window may have no OS focus; the open picker must still show.
  view.focus();
  try {
    view.contentDOM.focus({ preventScroll: true });
  } catch {
    // Hidden or not yet attached: CodeMirror's own focus is enough.
  }
  startCompletion(view);
  const start = performance.now();
  while (performance.now() - start < timeoutMs) {
    if (completionStatus(view.state) === "active" && findPopover(view)) {
      syncFooter(view);
      // Let CodeMirror measure and place the tooltip; a snapshot window may have no OS focus.
      view.requestMeasure();
      await new Promise<void>((r) => requestAnimationFrame(() => r()));
      await new Promise((r) => setTimeout(r, 120));
      syncFooter(view);
      return true;
    }
    await new Promise((r) => setTimeout(r, 30));
  }
  return false;
}
