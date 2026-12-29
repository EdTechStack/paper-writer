/**
 * Shared research actions (Issue 3 §5.4): `cite`, `quote`, `insertAtLastCursor`.
 * Used by the library batch bar + inspector ("Cite in Chapter 3"), the reader
 * (Cite ⌘⇧C, "Quote in Ch 3"), notes ("Insert quote ⌘↩", "Cite") and citations.
 *
 * Target = the last editor cursor of the project (`cursorSync`, set by the Typst
 * editor), else the end of the current chapter (`ProjectSummary.current_chapter`, else
 * chapter 1). Text goes through `doc_replace_text` (Rust applies it to the document
 * store; an open editor receives it as one undoable transaction). Every insertion
 * shows an undo toast ("Cited in Ch 3 · line 24 · Undo").
 *
 * Contract (lead): signatures are stable; slices may improve internals (owner: `cite-ui`).
 */
import { createEffect, createRoot, createSignal } from "solid-js";
import { toast } from "~/components";
import { call, commands, type CiteContext, type TextReplaced } from "~/ipc/client";
import { projects } from "~/shell/stores";
import { cursorSync } from "../write/seams";
import { citationText, pagesFromLabels, type CitationForm, type CitationPages } from "./format";

export type CursorTarget = { path: string; offset: number };
export type Inserted = TextReplaced & { projectId: string; label: string };

/** Last cursor per project (survives leaving the Manuscript view). */
const [lastCursor, setLastCursor] = createSignal<Record<string, CursorTarget>>({});

createRoot(() => {
  createEffect(() => {
    const c = cursorSync();
    if (c) setLastCursor((m) => ({ ...m, [c.projectId]: { path: c.path, offset: c.offset } }));
  });
});

/** Chapter label for a file: "Ch 3" (or the file name for non-chapter files). */
async function labelFor(projectId: string, path: string): Promise<{ short: string; long: string }> {
  const o = await call(commands.outlineGet(projectId));
  const ch = o.ok ? o.data.chapters.find((c) => c.file === path) : undefined;
  if (ch) return { short: `Ch ${ch.number}`, long: `Chapter ${ch.number}` };
  const name = path.split("/").pop() ?? path;
  return { short: name, long: name };
}

/** Where `insertAtLastCursor` would insert (`offset: null` = end of the file). */
export async function citeTarget(
  projectId: string,
): Promise<{ path: string; offset: number | null; label: string; longLabel: string } | null> {
  const c = lastCursor()[projectId];
  if (c) {
    const l = await labelFor(projectId, c.path);
    return { path: c.path, offset: c.offset, label: l.short, longLabel: l.long };
  }
  const o = await call(commands.outlineGet(projectId));
  if (!o.ok || o.data.chapters.length === 0) return null;
  const current = projects.list.find((p) => p.id === projectId)?.current_chapter ?? 1;
  const ch = o.data.chapters.find((c) => c.number === current) ?? o.data.chapters[0]!;
  return { path: ch.file, offset: null, label: `Ch ${ch.number}`, longLabel: `Chapter ${ch.number}` };
}

/**
 * Insert `text` at the project's last cursor. Returns the inserted range, or `null`
 * when there is no chapter to insert into (an error toast was shown).
 */
export async function insertAtLastCursor(
  projectId: string,
  text: string,
  opts: { toastTitle?: (label: string, line: number) => string; silent?: boolean } = {},
): Promise<Inserted | null> {
  const target = await citeTarget(projectId);
  if (!target) {
    toast.show({ title: "No chapter to insert into", meta: "Create a chapter in the Manuscript first.", tone: "error" });
    return null;
  }
  const r = await call(commands.docReplaceText(projectId, target.path, target.offset, null, text));
  if (!r.ok) {
    toast.show({ title: "Couldn't insert", meta: r.error.message, tone: "error" });
    return null;
  }
  setLastCursor((m) => ({ ...m, [projectId]: { path: r.data.path, offset: r.data.to } }));
  const inserted: Inserted = { ...r.data, projectId, label: target.label };
  if (!opts.silent) {
    const title = opts.toastTitle?.(target.label, r.data.line) ?? `Inserted in ${target.label} · line ${r.data.line}`;
    toast.show({ title, actions: [{ label: "Undo", onClick: () => void undoInsert(inserted) }] });
  }
  return inserted;
}

/** Remove an insertion again (undo toast). */
export async function undoInsert(i: Inserted): Promise<void> {
  const r = await call(commands.docReplaceText(i.projectId, i.path, i.from, i.to, ""));
  if (r.ok) setLastCursor((m) => ({ ...m, [i.projectId]: { path: i.path, offset: i.from } }));
}

/** PDF page as printed-page text when the lookup fails (Issue 11 §5). */
export function pdfPage(page: number | null | undefined, lastPage?: number | null): CitationPages {
  if (page == null) return null;
  const from = String(page + 1);
  if (lastPage != null && lastPage > page) return { from, to: String(lastPage + 1) };
  return { from };
}

/**
 * Printed pages of the paper's PDF for a range of PDF pages (0-based). Web pages and
 * papers without a PDF get none; only a failed command falls back to the PDF page.
 */
export async function citationPages(
  projectId: string,
  citekey: string,
  from: number,
  to = from,
): Promise<CitationPages> {
  const r = await call(commands.libraryPrintedPages(projectId, citekey));
  if (r.ok) return pagesFromLabels(r.data.labels, from, to);
  return pdfPage(from, to);
}

/** Live citation context without a toast (for background refreshes). */
export async function loadCitationContext(projectId: string, path: string): Promise<CiteContext | null> {
  const r = await call(commands.citationsContext(projectId, path));
  return r.ok ? r.data : null;
}

export function citationContextMissingToast(): void {
  toast.show({ title: "Couldn't read the citation setup", meta: "Try again in a moment.", tone: "error" });
}

/** Live citation context of a target file; shows an error toast when it fails. */
export async function citationContext(projectId: string, path: string): Promise<CiteContext | null> {
  const context = await loadCitationContext(projectId, path);
  if (!context) citationContextMissingToast();
  return context;
}

function noChapterToast(): null {
  toast.show({ title: "No chapter to insert into", meta: "Create a chapter in the Manuscript first.", tone: "error" });
  return null;
}

/** Build citation text for the project's current insert target. */
async function citationFor(
  projectId: string,
  input: { keys: readonly string[]; pages?: CitationPages; quote?: string | null; form?: CitationForm },
): Promise<{ text: string } | null> {
  const target = await citeTarget(projectId);
  if (!target) return noChapterToast();
  const context = await citationContext(projectId, target.path);
  if (!context) return null;
  return { text: citationText({ context, ...input }) };
}

/** `@key` / `@a @b` / `@key[p. 4]` at the last cursor ("Cited in Ch 3 · line 24"). */
export async function cite(projectId: string, keys: readonly string[], page?: number | null): Promise<Inserted | null> {
  const pages = page != null && keys.length === 1 ? await citationPages(projectId, keys[0]!, page) : pdfPage(page);
  const built = await citationFor(projectId, { keys, pages });
  if (!built) return null;
  return insertAtLastCursor(projectId, built.text, {
    toastTitle: (label, line) => `Cited in ${label} · line ${line}`,
  });
}

export type QuotableHighlight = {
  id?: string;
  citekey: string;
  /** First PDF page (0-based); `null` = cite without a page. */
  page?: number | null;
  lastPage?: number;
  text: string;
};

/**
 * Quote a highlight at the last cursor and record the manuscript anchor on the
 * highlight (`used_in`, "Used in Ch 3 · §3.1"). Without an `id` (a note's own
 * quote) nothing is recorded on the paper.
 */
export async function quote(projectId: string, h: QuotableHighlight): Promise<Inserted | null> {
  const pages =
    h.page == null ? null : await citationPages(projectId, h.citekey, h.page, h.lastPage ?? h.page);
  const built = await citationFor(projectId, {
    keys: [h.citekey],
    pages,
    quote: h.text || null,
    form: "normal",
  });
  if (!built) return null;
  const i = await insertAtLastCursor(projectId, built.text, {
    toastTitle: (label, line) => `Quoted in ${label} · line ${line}`,
  });
  if (i && h.id) {
    const exact = built.text.slice(0, 80);
    void call(
      commands.highlightUpdate(projectId, h.citekey, h.id, {
        color: null,
        note: null,
        add_used_in: { file: i.path, quote: { exact, prefix: "", suffix: "" }, line_hint: i.line },
      }),
    );
  }
  return i;
}
