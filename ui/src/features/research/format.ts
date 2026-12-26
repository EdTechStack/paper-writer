/**
 * Citation and quote text for the project's language (Issue 3 §5.4, Issue 6
 * D5). Pure; unit-tested. Pages are 0-based in data and printed 1-based
 * ("p. 4"). Typst keeps its `@key` markup; LaTeX inserts the command the
 * project's bibliography package understands.
 */

import type { CiteContext } from "~/ipc/client";

/** Longer quotes become block quotes. */
export const BLOCK_QUOTE_CHARS = 140;
/** 40 words or more become a block quote (Issue 11 C6). */
export const BLOCK_QUOTE_WORDS = 40;

/** Page text for one citation: printed pages as text (`null` = no page). */
export type CitationPages = { from: string; to?: string } | null;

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

/** The citation machinery declared in the main file's preamble. */
export type BibPackage = "biblatex" | "natbib" | "none";

/** `@key` or `@key[p. 4]`; several keys → `@a @b`. */
export function citeText(keys: readonly string[], page?: number | null): string {
  if (keys.length === 1 && page != null) return `@${keys[0]}[p. ${page + 1}]`;
  return keys.map((k) => `@${k}`).join(" ");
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

/**
 * `quote(highlight)`: block `#quote(attribution: [@key[p. 4]], block: true)[…]` when the
 * text is longer than `BLOCK_QUOTE_CHARS`, else inline `"…" @key[p. 4]`.
 */
export function quoteText(text: string, citekey: string, page: number): string {
  const t = normalizeQuote(text);
  const cite = citeText([citekey], page);
  if (t.length > BLOCK_QUOTE_CHARS) return `#quote(attribution: [${cite}], block: true)[${escapeTypst(t)}]`;
  return `"${escapeTypst(t)}" ${cite}`;
}

/** Remove `%` comments (an escaped `\%` stays). */
export function stripLatexComments(text: string): string {
  return text
    .split("\n")
    .map((line) => {
      for (let i = 0; i < line.length; i++) {
        if (line[i] !== "%") continue;
        let slashes = 0;
        for (let j = i - 1; j >= 0 && line[j] === "\\"; j--) slashes++;
        if (slashes % 2 === 0) return line.slice(0, i);
      }
      return line;
    })
    .join("\n");
}

/**
 * `biblatex` when the preamble loads biblatex / has `\addbibresource`,
 * `natbib` when it loads natbib or uses a natbib command, else plain `\cite`.
 * D5: the picker must insert the command the project actually understands.
 */
export function bibliographyPackage(mainText: string): BibPackage {
  const text = stripLatexComments(mainText);
  if (/\\usepackage\s*(?:\[[^\]]*\])?\s*\{[^}]*\bbiblatex\b/.test(text) || /\\addbibresource\b/.test(text))
    return "biblatex";
  if (/\\usepackage\s*(?:\[[^\]]*\])?\s*\{[^}]*\bnatbib\b/.test(text) || /\\(?:citep|citet|citealp|citeauthor|citeyearpar)\b/.test(text))
    return "natbib";
  return "none";
}

/** Escape prose for a LaTeX argument. */
export function escapeLatex(text: string): string {
  return text.replace(/[\\{}$&#^_%~]/g, (c) => `\\${c}`);
}

/** `\autocite{key}` / `\citep{key}` / `\cite{key}`, with a page as `[p.~4]` (D5). */
export function latexCiteText(keys: readonly string[], page: number | null | undefined, pkg: BibPackage): string {
  const command = pkg === "biblatex" ? "\\autocite" : pkg === "natbib" ? "\\citep" : "\\cite";
  // Plain BibTeX has no page argument; biblatex/natbib do.
  const opt = pkg !== "none" && page != null ? `[p.~${page + 1}]` : "";
  return `${command}${opt}{${keys.join(",")}}`;
}

/**
 * LaTeX quote: `\enquote{…}~\autocite[p.~5]{key}` with csquotes, otherwise
 * plain TeX quotes (two backticks … two apostrophes).
 */
export function latexQuoteText(
  text: string,
  citekey: string,
  page: number,
  pkg: BibPackage,
  csquotes = true,
): string {
  const t = escapeLatex(normalizeQuote(text));
  const body = csquotes ? `\\enquote{${t}}` : `\`\`${t}''`;
  return `${body}~${latexCiteText([citekey], page, pkg)}`;
}
