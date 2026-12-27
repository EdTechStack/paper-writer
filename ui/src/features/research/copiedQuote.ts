/**
 * The source of the last quote copied in the reader (Issue 11 §4).
 *
 * In memory only: project, cite key, printed pages (`library_printed_pages`),
 * position (rects/section/context), and the clean clipboard text. No custom
 * clipboard format, so it works the same in WKWebView, WebView2 and WebKitGTK.
 * After a restart nothing is remembered and the clipboard is plain text.
 */
import { createSignal } from "solid-js";
import { call, commands, events, inTauri, type CiteContext, type HighlightColor, type Rect } from "~/ipc/client";
import { projectById } from "~/shell/stores";
import { t } from "~/i18n";
import {
  citationPageText,
  fallbackCiteContext,
  normalizeQuote,
  pagesFromLabels,
  type CitationPages,
} from "./format";

export type CopiedQuote = {
  /** Project whose library holds the paper. */
  projectId: string;
  citekey: string;
  /** Normalized quote text; empty for an area highlight. */
  text: string;
  /** Plain text put on the clipboard (normalized text; citation for area highlights). */
  clipboard: string;
  /** First PDF page (0-based). */
  page: number;
  /** Last PDF page (0-based); equals `page` when the selection stays on one page. */
  lastPage: number;
  /** Highlight geometry from the PDF selection. */
  rects: Rect[];
  section: string | null;
  prefix: string;
  suffix: string;
  color: HighlightColor;
  /** Existing highlight copied from the Highlights list (its `used_in` is updated on paste). */
  highlightId: string | null;
  /** Figure / area highlight: paste only the citation. */
  area: boolean;
  paperTitle: string;
  /** "Khan 2018" / "Abernathy et al. 2020". */
  paperShort: string;
  sourceProjectTitle: string;
  /** Printed page text of the selection (`null` = no page, e.g. a web page). */
  pages: CitationPages | null;
  /** Printed page labels as `library_printed_pages` returned them. */
  labels: string[];
  /** Which rule produced the labels (`null` = none). */
  printedSource: string | null;
  /** A printed number is known (not merely the PDF page number). */
  printedKnown: boolean;
  /** True once `library_printed_pages` answered (or failed and fell back). */
  resolved: boolean;
};

export type CopiedQuoteInput = Omit<
  CopiedQuote,
  "pages" | "labels" | "printedSource" | "printedKnown" | "resolved"
>;

const [copied, setCopied] = createSignal<CopiedQuote | null>(null);
const pending = new WeakMap<CopiedQuote, Promise<CopiedQuote>>();

/** The last copied source (same tab / window), or `null`. */
export function copiedQuote(): CopiedQuote | null {
  return copied();
}

export function clearCopiedQuote(): void {
  setCopied(null);
}

/** "Khan 2018" / "Abernathy et al. 2020" (same short form as the notes list). */
export function shortAuthorYear(
  authors: readonly { family?: string | null }[] | null | undefined,
  authorsShort: string | null | undefined,
  year: number | null | undefined,
): string {
  const families = (authors ?? []).map((a) => a.family ?? "").filter(Boolean);
  const who =
    families.length === 0
      ? (authorsShort ?? "")
      : families.length === 1
        ? families[0]!
        : families.length === 2
          ? `${families[0]} & ${families[1]}`
          : `${families[0]} et al.`;
  return [who, year ?? ""].filter(Boolean).join(" ");
}

async function resolvePages(source: CopiedQuote): Promise<CopiedQuote> {
  if (source.resolved) return source;
  const r = await call(commands.libraryPrintedPages(source.projectId, source.citekey));
  const labels = r.ok ? r.data.labels : [];
  const printedSource = r.ok ? r.data.source : "pdf";
  const pages = r.ok
    ? pagesFromLabels(labels, source.page, source.lastPage)
    : pagesFromSelection(source.page, source.lastPage);
  source.labels = labels;
  source.printedSource = printedSource;
  source.pages = pages;
  source.printedKnown = !!pages && labels.length > 0 && printedSource !== "pdf" && printedSource !== null;
  source.resolved = true;
  return source;
}

function pagesFromSelection(page: number, lastPage: number): CitationPages {
  const from = String(page + 1);
  return lastPage > page ? { from, to: String(lastPage + 1) } : { from };
}

function baseOf(input: CopiedQuoteInput): CopiedQuote {
  return {
    ...input,
    pages: null,
    labels: [],
    printedSource: null,
    printedKnown: false,
    resolved: false,
  };
}

function eventPayload(source: CopiedQuote) {
  return {
    project_id: source.projectId,
    citekey: source.citekey,
    text: source.text,
    clipboard: source.clipboard,
    page: source.page,
    last_page: source.lastPage,
    area: source.area,
    highlight_id: source.highlightId,
    paper_title: source.paperTitle,
    paper_short: source.paperShort,
    source_project_title: source.sourceProjectTitle,
  };
}

/** Remember the copied source in this window and tell the Notes window (main window only). */
export function rememberCopiedQuote(input: CopiedQuoteInput): CopiedQuote {
  const source = baseOf(input);
  setCopied(source);
  pending.set(source, resolvePages(source));
  if (inTauri) void events.writeQuoteCopied.emit(eventPayload(source)).catch(() => {});
  return source;
}

/** Apply the event from the main window inside the Notes window (no re-emit). */
export function adoptCopiedQuote(e: {
  project_id: string;
  citekey: string;
  text: string;
  clipboard: string;
  page: number;
  last_page: number;
  area: boolean;
  highlight_id: string | null;
  paper_title: string;
  paper_short: string;
  source_project_title: string;
}): CopiedQuote {
  const source = baseOf({
    projectId: e.project_id,
    citekey: e.citekey,
    text: e.text,
    clipboard: e.clipboard,
    page: e.page,
    lastPage: e.last_page,
    rects: [],
    section: null,
    prefix: "",
    suffix: "",
    color: "yellow",
    highlightId: e.highlight_id,
    area: e.area,
    paperTitle: e.paper_title,
    paperShort: e.paper_short,
    sourceProjectTitle: e.source_project_title,
  });
  setCopied(source);
  pending.set(source, resolvePages(source));
  return source;
}

/** Resolve the printed pages of a remembered source (idempotent). */
export function resolveCopiedQuote(source: CopiedQuote | null): Promise<CopiedQuote | null> {
  if (!source) return Promise.resolve(null);
  const p = pending.get(source);
  if (p) return p;
  return resolvePages(source);
}

/** Project title helper for the cross-project card. */
export function projectTitle(projectId: string): string {
  const p = projectById(projectId);
  return p?.short_title ?? p?.title ?? t("research.quote.anotherProject");
}

/** True when the clipboard still holds the clean text we copied (Windows line ends OK). */
export function clipboardMatches(source: CopiedQuote, clipboardText: string): boolean {
  const clean = normalizeQuote(clipboardText);
  if (!clean) return false;
  if (source.area || !source.text) return clean === normalizeQuote(source.clipboard);
  return clean === source.text;
}

/** "p. 4" / "pp. 4–5" for a printed number; "PDF page 4" when only the PDF page is known. */
export function pageLabelForSource(source: CopiedQuote, context?: CiteContext | null): string {
  if (!source.pages) return "";
  if (!source.printedKnown) {
    const from = source.pages.from;
    const to = source.pages.to;
    return to
      ? t("research.quote.pdfPages", { from, to })
      : t("research.quote.pdfPage", { page: from });
  }
  const ctx = context ?? fallbackCiteContext("main.typ");
  return citationPageText(ctx, source.pages) ?? "";
}

/** Toast title: "Quoted from Khan 2018, p. 4" (or "PDF page 4" / no page). */
export function quoteToastTitle(source: CopiedQuote, context?: CiteContext | null): string {
  const page = pageLabelForSource(source, context);
  return page
    ? t("research.quote.toast", { source: source.paperShort, page })
    : t("research.quote.toastNoPage", { source: source.paperShort });
}

/** The note's own quote format: a Markdown quote with its paper and page below. */
export function noteQuoteMarkdown(source: CopiedQuote): string {
  const page = pageLabelForSource(source);
  const attribution = page ? `${source.paperShort}, ${page}` : source.paperShort;
  if (source.area || !source.text) return `— ${attribution}`;
  return `> “${source.text}”\n\n— ${attribution}`;
}

/** Plain text inserted by "Paste as plain text": the clean quote, no citation/attribution. */
export function plainInsertion(source: CopiedQuote): string {
  return source.text;
}

/** Data for the cross-project card ("Add to this project’s library"). */
export function crossProjectBody(source: CopiedQuote): string {
  return t("research.quote.otherProjectBody", {
    title: source.paperTitle,
    source: source.paperShort,
    project: source.sourceProjectTitle,
  });
}

/** Compare two texts after PDF normalization (also strips Windows line ends). */
export function sameQuoteText(a: string, b: string): boolean {
  return normalizeQuote(a) === normalizeQuote(b);
}
