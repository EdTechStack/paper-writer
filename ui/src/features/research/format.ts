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
 * page). An empty label means no printed number on that page (cover sheet, web page).
 * If only one end of a two-page selection has a number, cite that page alone.
 */
export function pagesFromLabels(labels: readonly string[], from: number, to = from): CitationPages {
  const first = labels[from]?.trim() ?? "";
  const last = to !== from ? (labels[to]?.trim() ?? "") : "";
  if (!first && !last) return null;
  if (!first) return { from: last };
  if (!last) return { from: first };
  return first === last ? { from: first } : { from: first, to: last };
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

/** Page text shown in prose/toasts for `pages`, in the document's wording ("p. 4", "S. 4", "4"). */
export function citationPageText(context: CiteContext, pages: CitationPages): string | null {
  return pageText(context, pages);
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
    // Typst `#cite` takes one key; several keys become one call per key.
    return keys.map((k) => `#cite(<${k}>, form: "prose"${page ? `, supplement: [${page}]` : ""})`).join(" ");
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
  return text
    .replace(/„/g, "‚")
    .replace(/[“”]/g, (c) => (c === "“" ? "‘" : "’"))
    .replace(/«/g, "‹")
    .replace(/»/g, "›")
    .replace(/"/g, "'");
}

/**
 * LaTeX block quotes keep their double quotes, but a straight `"` is a
 * shorthand in babel (ngerman): `"archive"` would print `ärchive`. Write
 * paired straight quotes as TeX's typographic ``…'' ligatures instead.
 */
function latexBlockQuotes(text: string): string {
  let open = true;
  return text.replace(/"/g, () => {
    const mark = open ? "``" : "''";
    open = !open;
    return mark;
  });
}

/** Context used only when the live context cannot be read: plain citation of the file's syntax. */
export function fallbackCiteContext(path: string): CiteContext {
  if (path.endsWith(".tex")) {
    return {
      syntax: "latex",
      bib_package: "none",
      csquotes: false,
      style: "plain",
      page_wording: "labelled",
      language: "en",
    };
  }
  return {
    syntax: "typst",
    bib_package: null,
    csquotes: false,
    style: "apa",
    page_wording: "labelled",
    language: "en",
  };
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
    // Inline `#quote` prints the document language's quotation marks but no attribution, so the citation follows it.
    return `#quote[${escapeTypst(inlineQuotes(quote))}] ${cite}`;
  }
  if (block) {
    // Like Typst's block quote: no quotation marks around the block; marks in the text stay
    // (LaTeX-safe ligatures, never babel-active straight quotes).
    return `\\begin{quote}\n${escapeLatex(latexBlockQuotes(quote))}~${cite}\n\\end{quote}`;
  }
  const body = escapeLatex(inlineQuotes(quote));
  const enclosed = context.csquotes ? `\\enquote{${body}}` : `\`\`${body}''`;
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
  const map: Record<string, string> = {
    "\\": "\\textbackslash{}",
    "{": "\\{",
    "}": "\\}",
    $: "\\$",
    "&": "\\&",
    "#": "\\#",
    "^": "\\textasciicircum{}",
    _: "\\_",
    "%": "\\%",
    "~": "\\textasciitilde{}",
  };
  return text.replace(/[\\{}$&#^_%~]/g, (c) => map[c]!);
}
