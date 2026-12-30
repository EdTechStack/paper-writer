/**
 * Shared steps of pasting a copied quote into the manuscript (Issue 11 §4):
 * key resolution, saving the highlight (C5), and the toast action that turns
 * the insertion back into plain text (also after typing elsewhere).
 */
import type { EditorView } from "@codemirror/view";
import { toast } from "~/components";
import { t } from "~/i18n";
import { call, commands, type PaperDetail } from "~/ipc/client";
import { peekDoc } from "~/features/write/docs";
import type { CopiedQuote } from "./copiedQuote";

/** Is the paper in the project's library (a key that resolves)? */
export async function keyResolves(projectId: string, citekey: string): Promise<boolean> {
  const r = await call(commands.citeCandidates(projectId));
  return r.ok && r.data.some((c) => c.citekey === citekey);
}

/** The parts that identify a paper across projects (DOI, arXiv, PDF hash, title). */
export type PaperIdentity = {
  doi?: string | null;
  arxiv?: string | null;
  pdfSha?: string | null;
  title?: string | null;
};

const normDoi = (v: string | null | undefined) =>
  (v ?? "")
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\/(?:dx\.)?doi\.org\//, "")
    .replace(/^doi:\s*/i, "");
const normArxiv = (v: string | null | undefined) =>
  (v ?? "")
    .trim()
    .toLowerCase()
    .replace(/^arxiv:\s*/i, "")
    .replace(/v\d+$/, "");
const normTitle = (v: string | null | undefined) =>
  (v ?? "").trim().toLowerCase().replace(/\s+/g, " ").replace(/[.,;:]+$/, "");

export function paperIdentity(
  d: Pick<PaperDetail, "doi" | "arxiv" | "pdf_sha" | "row"> | null | undefined,
): PaperIdentity {
  if (!d) return {};
  return { doi: d.doi, arxiv: d.arxiv, pdfSha: d.pdf_sha, title: d.row?.title };
}

/** Same paper: DOI, then arXiv id, then PDF hash, then the normalized title. */
export function samePaper(a: PaperIdentity, b: PaperIdentity): boolean {
  const doiA = normDoi(a.doi);
  const doiB = normDoi(b.doi);
  if (doiA && doiB) return doiA === doiB;
  const arxivA = normArxiv(a.arxiv);
  const arxivB = normArxiv(b.arxiv);
  if (arxivA && arxivB) return arxivA === arxivB;
  const pdfA = (a.pdfSha ?? "").trim();
  const pdfB = (b.pdfSha ?? "").trim();
  if (pdfA && pdfB) return pdfA === pdfB;
  const titleA = normTitle(a.title);
  return !!titleA && titleA === normTitle(b.title);
}

/** Is the target key the same paper as the copied source (another project)? */
export async function samePaperInProject(
  source: CopiedQuote,
  targetProjectId: string,
  targetCitekey: string,
): Promise<boolean> {
  const [s, t] = await Promise.all([
    call(commands.libraryPaper(source.projectId, source.citekey)),
    call(commands.libraryPaper(targetProjectId, targetCitekey)),
  ]);
  if (!t.ok) return false;
  const target = paperIdentity(t.data);
  if (s.ok) return samePaper(paperIdentity(s.data), target);
  return samePaper({ title: source.paperTitle }, target);
}

/**
 * How the copied source resolves in the target project: same paper under its
 * key, another paper under that key, or no paper with that key.
 */
export async function paperInProject(
  targetProjectId: string,
  source: CopiedQuote,
): Promise<"same" | "other" | "missing"> {
  if (!(await keyResolves(targetProjectId, source.citekey))) return "missing";
  if (source.projectId === targetProjectId) return "same";
  return (await samePaperInProject(source, targetProjectId, source.citekey)) ? "same" : "other";
}

/** Add the source paper to the target project's library; returns its key there (added or existing). */
export async function addPaperToProject(source: CopiedQuote, targetProjectId: string): Promise<string | null> {
  const r = await call(commands.libraryAddToProjectKey(source.projectId, source.citekey, targetProjectId));
  return r.ok && r.data ? r.data : null;
}

/** The highlight this copy already created / copied, per target project. */
const createdHighlights = new WeakMap<CopiedQuote, Map<string, string>>();

function highlightIn(source: CopiedQuote, projectId: string): string | null {
  const fromSource = source.projectId === projectId ? source.highlightId : null;
  return fromSource ?? createdHighlights.get(source)?.get(projectId) ?? null;
}

function rememberHighlight(source: CopiedQuote, projectId: string, id: string): void {
  let map = createdHighlights.get(source);
  if (!map) {
    map = new Map();
    createdHighlights.set(source, map);
  }
  map.set(projectId, id);
}

/**
 * Save the highlight in the target project's paper and record the insertion
 * ("Used in Ch 3 · §3.1"); the same copy pasted again only adds the usage.
 */
export async function saveQuoteHighlight(
  targetProjectId: string,
  source: CopiedQuote,
  path: string,
  inserted: string,
  line: number,
  targetCitekey = source.citekey,
): Promise<boolean> {
  const usedIn = { file: path, quote: { exact: inserted.slice(0, 80), prefix: "", suffix: "" }, line_hint: line };
  const existing = highlightIn(source, targetProjectId);
  if (existing) {
    const r = await call(
      commands.highlightUpdate(targetProjectId, targetCitekey, existing, {
        color: null,
        note: null,
        add_used_in: usedIn,
      }),
    );
    return r.ok;
  }
  const created = await call(commands.highlightCreate(targetProjectId, targetCitekey, {
    page: source.page,
    color: source.color,
    kind: source.area ? "area" : "text",
    text: source.area ? "" : source.text,
    rects: source.rects,
    prefix: source.prefix,
    suffix: source.suffix,
    section: source.section,
    note: null,
  }));
  if (!created.ok) return false;
  rememberHighlight(source, targetProjectId, created.data.id);
  const upd = await call(
    commands.highlightUpdate(targetProjectId, targetCitekey, created.data.id, {
      color: null,
      note: null,
      add_used_in: usedIn,
    }),
  );
  return upd.ok;
}

/**
 * Where `inserted` sits now: the exact occurrence nearest the old offset
 * (`-1` when it was changed or is gone).
 */
export function findInsertedRange(text: string, inserted: string, near = 0): number {
  if (!inserted) return -1;
  let best = -1;
  let bestD = Infinity;
  let at = text.indexOf(inserted);
  while (at >= 0) {
    const d = Math.abs(at - near);
    if (d < bestD) {
      best = at;
      bestD = d;
    }
    at = text.indexOf(inserted, at + 1);
  }
  return best;
}

/** Current text of an open document (view, cached state, or Rust buffer). */
export async function currentDocText(projectId: string, path: string): Promise<string | null> {
  const open = peekDoc(projectId, path);
  const live = open?.view?.state.doc.toString() ?? open?.state?.doc.toString();
  if (live !== undefined) return live;
  const r = await call(commands.docOpen(projectId, path));
  return r.ok ? r.data.text : null;
}

/**
 * Replace exactly what was inserted with `replacement` (toast "Paste as plain
 * text"). Returns false when the inserted text was changed (or is missing).
 */
export async function replaceInsertedQuote(
  projectId: string,
  path: string,
  near: number,
  inserted: string,
  replacement: string,
): Promise<boolean> {
  const open = peekDoc(projectId, path);
  // The open editor has the freshest text (including typing not flushed yet).
  if (open?.view) {
    const doc = open.view.state.doc.toString();
    const from = findInsertedRange(doc, inserted, near);
    if (from < 0) return false;
    open.view.dispatch({
      changes: { from, to: from + inserted.length, insert: replacement },
      userEvent: "input.paste",
    });
    return true;
  }
  const text = await currentDocText(projectId, path);
  if (text === null) return false;
  const from = findInsertedRange(text, inserted, near);
  if (from < 0) return false;
  const r = await call(commands.docReplaceText(projectId, path, from, from + inserted.length, replacement));
  return r.ok;
}

// ── Shared editor helpers (manuscript and notes) ─────────────────────────────

let plainPaste = false;
let plainTimer: ReturnType<typeof setTimeout> | undefined;

/** Remember ⇧⌘V / Ctrl+Shift+V until the paste event arrives. */
export function trackPlainPasteKey(event: KeyboardEvent): void {
  if ((event.metaKey || event.ctrlKey) && event.shiftKey && !event.altKey && event.key.toLowerCase() === "v") {
    plainPaste = true;
    clearTimeout(plainTimer);
    plainTimer = setTimeout(() => (plainPaste = false), 250);
  } else if (!event.metaKey && !event.ctrlKey) {
    plainPaste = false;
  }
}

/** True once for the paste event after ⇧⌘V. */
export function consumePlainPaste(): boolean {
  const v = plainPaste;
  plainPaste = false;
  return v;
}

/** Viewport anchor of a caret position (safe when layout is not measured). */
export function anchorAt(view: EditorView, pos: number) {
  try {
    const c = view.coordsAtPos(pos);
    if (c) return { x: c.left, y: c.bottom, width: 1, height: 1 };
  } catch {
    // Layout is not measured yet (tests / hidden editor): fall back to a safe spot.
  }
  return { x: 80, y: 80, width: 1, height: 1 };
}

/** Replace `from..to` with plain text as one paste transaction; cursor behind it. */
export function insertPlainText(view: EditorView, from: number, to: number, text: string): number {
  const at = Math.min(from, view.state.doc.length);
  const end = Math.min(Math.max(to, at), view.state.doc.length);
  view.dispatch({
    changes: { from: at, to: end, insert: text },
    selection: { anchor: at + text.length },
    userEvent: "input.paste",
    scrollIntoView: true,
  });
  view.focus();
  return at;
}

/** Pasting plain text because the citation cannot be built — say why. */
export function toastPlainWithoutCitation(meta: string): void {
  toast.show({ title: t("research.quote.plainDone"), meta, tone: "info" });
}

/** The view changed file / note while the paste was waiting: nothing was inserted. */
export function toastPasteRangeLost(): void {
  toast.show({
    title: t("research.quote.docChangedTitle"),
    meta: t("research.quote.docChangedMeta"),
    tone: "info",
  });
}
