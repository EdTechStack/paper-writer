/**
 * The paper popover shown when hovering an `@key` (Issue 3 §9): in notes
 * (07A/03D, `features/notes`) and in the Typst editor (`features/write/intel`).
 * Title, `@key`, authors · venue year, first highlight (serif), Open / Show in
 * Library. Plain DOM so CodeMirror tooltips can host it; styles in
 * `paperPopoverTheme` (glass, radius 14 comes from the host tooltip theme).
 */
import { EditorView } from "@codemirror/view";
import { call, commands, type PaperDetail } from "~/ipc/client";
import { router } from "~/shell/router";

export type PaperPopoverActions = {
  open: (citekey: string) => void;
  showInLibrary: (citekey: string) => void;
  /** Unknown key: "Add to refs.bib…" (editor only). */
  add?: (citekey: string) => void;
};

/** Default actions: reader route / Library with the paper selected. */
export function paperActions(projectId: () => string): PaperPopoverActions {
  return {
    open: (key) => router.navigate({ kind: "reader", projectId: projectId(), citekey: key, mode: "paper" }),
    showInLibrary: (key) =>
      router.navigate({ kind: "project", projectId: projectId(), view: "library", params: { paper: key } }),
  };
}

const CACHE_MS = 30_000;
const paperCache = new Map<string, Promise<PaperDetail | null>>();

/** `library_paper`, cached 30 s per project + key (hover after hover stays instant). */
export function cachedPaper(projectId: string, key: string): Promise<PaperDetail | null> {
  const k = `${projectId}\u0000${key}`;
  let p = paperCache.get(k);
  if (!p) {
    p = call(commands.libraryPaper(projectId, key)).then((r) => (r.ok ? r.data : null));
    paperCache.set(k, p);
    setTimeout(() => paperCache.delete(k), CACHE_MS);
  }
  return p;
}

/** Forget cached papers (after a library change). */
export function clearPaperCache() {
  paperCache.clear();
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** "Abernathy et al. · NeurIPS · 2020" (two authors: "Abernathy & Ferraro"). */
export function paperMeta(d: PaperDetail): string {
  const families = d.authors.map((a) => a.family).filter(Boolean);
  const who = families.length > 2 ? `${families[0]} et al.` : families.join(" & ");
  return [who || d.row.authors_short, d.row.venue, d.row.year].filter(Boolean).join(" · ");
}

function button(label: string, onClick: () => void): HTMLButtonElement {
  const b = el("button", "cm-cite-pop-btn", label);
  b.type = "button";
  b.onmousedown = (e) => e.preventDefault();
  b.onclick = onClick;
  return b;
}

export function renderPaperPopover(key: string, d: PaperDetail | null, actions: PaperPopoverActions): HTMLElement {
  const dom = el("div", "cm-cite-pop");
  if (!d) {
    dom.append(el("div", "cm-cite-pop-key cm-cite-pop-missing", `@${key}`), el("div", "cm-cite-pop-meta", "Not in your library"));
    if (actions.add) {
      const row = el("div", "cm-cite-pop-actions");
      row.append(button("Add to refs.bib…", () => actions.add!(key)));
      dom.append(row);
    }
    return dom;
  }
  dom.append(el("div", "cm-cite-pop-title", d.row.title || key), el("div", "cm-cite-pop-key", `@${key}`));
  const meta = paperMeta(d);
  if (meta) dom.append(el("div", "cm-cite-pop-meta", meta));
  const h = d.highlights.find((x) => x.text);
  if (h) dom.append(el("div", "cm-cite-pop-quote", `“${h.text.length > 160 ? `${h.text.slice(0, 157)}…` : h.text}”`));
  const row = el("div", "cm-cite-pop-actions");
  row.append(button("Open", () => actions.open(key)), button("Show in Library", () => actions.showInLibrary(key)));
  dom.append(row);
  return dom;
}

/** Content styles of the popover (the host tooltip draws the glass card). */
export const paperPopoverTheme = EditorView.theme({
  ".cm-cite-pop": {
    width: "300px",
    padding: "12px 14px",
    fontFamily: "var(--f-ui)",
    display: "flex",
    flexDirection: "column",
    gap: "3px",
    WebkitFontSmoothing: "antialiased",
  },
  ".cm-cite-pop-title": {
    fontSize: "13px",
    lineHeight: "18px",
    fontWeight: "var(--w-semibold)",
    color: "var(--c-text)",
  },
  ".cm-cite-pop-key": {
    fontFamily: "var(--f-code)",
    fontSize: "11.5px",
    lineHeight: "16px",
    color: "var(--c-accent)",
  },
  ".cm-cite-pop-missing": { color: "var(--c-error-text)" },
  ".cm-cite-pop-meta": { fontSize: "12px", lineHeight: "16px", color: "var(--c-text-3)" },
  ".cm-cite-pop-quote": {
    marginTop: "6px",
    fontFamily: "var(--f-serif)",
    fontSize: "14px",
    lineHeight: "20px",
    color: "var(--c-text-2)",
  },
  ".cm-cite-pop-actions": { display: "flex", gap: "14px", marginTop: "8px" },
  ".cm-cite-pop-btn": {
    padding: "0",
    border: "none",
    background: "none",
    fontFamily: "var(--f-ui)",
    fontSize: "12.5px",
    lineHeight: "16px",
    fontWeight: "var(--w-semibold)",
    color: "var(--c-accent)",
    cursor: "default",
  },
});
