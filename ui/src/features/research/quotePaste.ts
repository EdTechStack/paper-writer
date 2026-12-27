/**
 * Shared steps of pasting a copied quote into the manuscript (Issue 11 §4):
 * key resolution, saving the highlight (C5), and the toast action that turns
 * the insertion back into plain text (also after typing elsewhere).
 */
import { call, commands } from "~/ipc/client";
import { peekDoc } from "~/features/write/docs";
import type { CopiedQuote } from "./copiedQuote";

/** Is the paper in the project's library (a key that resolves)? */
export async function keyResolves(projectId: string, citekey: string): Promise<boolean> {
  const r = await call(commands.citeCandidates(projectId));
  return r.ok && r.data.some((c) => c.citekey === citekey);
}

/** Add the source paper to the target project's library. */
export async function addPaperToProject(source: CopiedQuote, targetProjectId: string): Promise<boolean> {
  const r = await call(commands.libraryAddToProject(source.projectId, [source.citekey], targetProjectId));
  return r.ok;
}

/**
 * Save the highlight in the target project's paper and record the insertion
 * ("Used in Ch 3 · §3.1"); for an existing highlight only add the usage.
 */
export async function saveQuoteHighlight(
  targetProjectId: string,
  source: CopiedQuote,
  path: string,
  inserted: string,
  line: number,
): Promise<boolean> {
  if (source.highlightId && source.projectId === targetProjectId) {
    const r = await call(
      commands.highlightUpdate(targetProjectId, source.citekey, source.highlightId, {
        color: null,
        note: null,
        add_used_in: { file: path, quote: { exact: inserted.slice(0, 80), prefix: "", suffix: "" }, line_hint: line },
      }),
    );
    return r.ok;
  }
  const created = await call(commands.highlightCreate(targetProjectId, source.citekey, {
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
  const upd = await call(
    commands.highlightUpdate(targetProjectId, source.citekey, created.data.id, {
      color: null,
      note: null,
      add_used_in: { file: path, quote: { exact: inserted.slice(0, 80), prefix: "", suffix: "" }, line_hint: line },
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

/** Fallback context for the source project's citation when only a clipboard citation is needed. */
export function isAreaSource(source: CopiedQuote): boolean {
  return source.area || !source.text;
}
