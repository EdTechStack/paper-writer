/**
 * Citation and quote text (Issue 11 §1): `citationText` is the one function
 * that decides what an insertion looks like. Pure; unit-tested. The caller
 * passes the live `CiteContext` from `citations_context`.
 */

import type { CiteContext } from "~/ipc/client";

/** 40 words or more become a block quote (Issue 11 C6). */
export const BLOCK_QUOTE_WORDS = 40;

/** Page text for one citation: printed pages as text (`null` = no page). */
export type CitationPages = { from: string; to?: string } | null;

/**
 * Printed pages for PDF page `from` (0-based) to `to`, from `labels` (one per PDF
 * page). No label at the page (web page, no PDF) → no page in the citation.
 */
export function pagesFromLabels(labels: readonly string[], from: number, to = from): CitationPages {
  const first = labels[from];
  if (first == null) return null;
  const last = to !== from ? labels[to] : undefined;
  return last != null ? { from: first, to: last } : { from: first };
}

/** `normal` = parenthetical citation, `prose` = inside a sentence ("Khan (2018) shows"). */
export type CitationForm = "normal" | "prose";

export type CitationInput = {
  context: CiteContext;
  keys: readonly string[];
  pages?: CitationPages;
  quote?: string | null;
  form?: CitationForm;
};

function pageRange(pages: CitationPages): { from: string; to?: string } | null {
  if (!pages) return null;
  const from = pages.from.trim();
  if (!from) return null;
  const to = pages.to?.trim();
  return to && to !== from ? { from, to } : { from };
}

function pageText(context: CiteContext, pages: CitationPages): string | null {
  const range = pageRange(pages);
  if (!range) return null;
  const latex = context.syntax === "latex";
  const dash = latex ? "--" : "–";
  const bare = context.page_wording === "bare" || (latex && context.bib_package === "biblatex");
  if (bare) return range.to ? `${range.from}${dash}${range.to}` : range.from;
  const sep = latex ? "~" : " ";
  const de = context.language.toLowerCase().startsWith("de");
  if (range.to) {
    const label = de ? "S." : "pp.";
    return `${label}${sep}${range.from}${dash}${range.to}`;
  }
  const label = de ? "S." : "p.";
  return `${label}${sep}${range.from}`;
}

function typstCite(context: CiteContext, keys: readonly string[], pages: CitationPages, form: CitationForm): string {
  const page = keys.length === 1 ? pageText(context, pages) : null;
  if (form === "prose") {
    const list = keys.map((k) => `<${k}>`).join(", ");
    const extra = page ? `, supplement: [${page}]` : "";
    return `#cite(${list}, form: "prose"${extra})`;
  }
  return keys.map((k, i) => (i === 0 && page ? `@${k}[${page}]` : `@${k}`)).join(" ");
}

function latexCite(context: CiteContext, keys: readonly string[], pages: CitationPages, form: CitationForm): string {
  const pkg = context.bib_package ?? "none";
  if (form === "prose" && keys.length === 1) {
    const command = pkg === "biblatex" ? "\\textcite" : pkg === "natbib" ? "\\citet" : "\\cite";
    const page = pageText(context, pages);
    return `${command}${page ? `[${page}]` : ""}{${keys[0]}}`;
  }
  const command = pkg === "biblatex" ? "\\autocite" : pkg === "natbib" ? "\\citep" : "\\cite";
  const page = keys.length === 1 ? pageText(context, pages) : null;
  return `${command}${page ? `[${page}]` : ""}{${keys.join(",")}}`;
}

/** Double quotes inside an inline quote become single ones (block quotes keep them). */
function inlineQuotes(text: string): string {
  return text.replace(/[“”]/g, (c) => (c === "“" ? "‘" : "’")).replace(/"/g, "'");
}

/**
 * The one function that decides what an insertion looks like (Issue 11 §1).
 * Pure: the caller passes the live `CiteContext`, printed pages as text, the
 * quote text (or none for a citation) and the citation form.
 */
export function citationText(input: CitationInput): string {
  const { context, keys } = input;
  const pages = input.pages ?? null;
  const form = input.form ?? "normal";
  const quote = input.quote ? normalizeQuote(input.quote) : "";
  const cite =
    context.syntax === "latex" ? latexCite(context, keys, pages, form) : typstCite(context, keys, pages, form);
  if (!quote) return cite;
  const words = quote.split(/\s+/).filter(Boolean).length;
  const block = words >= BLOCK_QUOTE_WORDS;
  if (context.syntax === "typst") {
    if (block) return `#quote(attribution: [${cite}], block: true)[${escapeTypst(quote)}]`;
    return `"${escapeTypst(inlineQuotes(quote))}" ${cite}`;
  }
  const body = escapeLatex(block ? quote : inlineQuotes(quote));
  const enclosed = context.csquotes ? `\\enquote{${body}}` : `\`\`${body}''`;
  if (block) return `\\begin{quote}\n${enclosed}~${cite}\n\\end{quote}`;
  return `${enclosed}~${cite}`;
}

/** Escape text for a Typst content block (`[…]`) or markup. */
export function escapeTypst(text: string): string {
  return text.replace(/[\\#$*_`<>@[\]]/g, (c) => `\\${c}`);
}

/** Normalize PDF text: ligatures, hyphenated line breaks, whitespace. */
export function normalizeQuote(text: string): string {
  return text
    .replace(/ﬁ/g, "fi")
    .replace(/ﬂ/g, "fl")
    .replace(/ﬀ/g, "ff")
    .replace(/ﬃ/g, "ffi")
    .replace(/ﬄ/g, "ffl")
    .replace(/(\w)-\s*\n\s*(\w)/g, "$1$2")
    .replace(/\s+/g, " ")
    .trim();
}

/** Escape prose for a LaTeX argument. */
export function escapeLatex(text: string): string {
  return text.replace(/[\\{}$&#^_%~]/g, (c) => `\\${c}`);
}
