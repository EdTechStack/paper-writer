/**
 * Where a copied quote may be pasted as a quote (Issue 11 §4): only in prose.
 * Typst uses the editor's own syntax tree (`write/syntax`); LaTeX and notes
 * scan the few delimiters they need. Pure; unit-tested.
 */
import { latexProseAt } from "~/features/write/latex/context";
import { loadSyntax, syntaxLoaded, TypstTree } from "~/features/write/syntax";

type Range = { from: number; to: number };

const inside = (r: Range, offset: number) => offset >= r.from && offset < r.to;

/** Matching close for `open` at `at` (skips backslash escapes). */
function matchingClose(text: string, at: number, open: string, close: string): number {
  let depth = 0;
  for (let i = at; i < text.length; i++) {
    const c = text[i]!;
    if (c === "\\") {
      i++;
      continue;
    }
    if (c === open) depth++;
    else if (c === close) {
      depth--;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** Ranges of `\title{…}`, `\section{…}` and similar title/heading arguments. */
function latexTitleRanges(text: string): Range[] {
  const out: Range[] = [];
  const re = /\\(title|author|date|chapter|section|subsection|subsubsection|paragraph|caption)\*?\s*(?:\[[^\]]*\])?\s*\{/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    const open = m.index + m[0].length - 1;
    const close = matchingClose(text, open, "{", "}");
    if (close >= 0) out.push({ from: open + 1, to: close });
  }
  // Title page environment: its whole body is title fields.
  const page = /\\begin\{titlepage\}([\s\S]*?)\\end\{titlepage\}/g;
  while ((m = page.exec(text))) out.push({ from: m.index, to: m.index + m[0].length });
  return out;
}

/** Ranges of LaTeX citation commands (`\cite`, `\autocite`, `\citep`, …). */
function latexCiteRanges(text: string): Range[] {
  const out: Range[] = [];
  const re = /\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])*\{(?:[^{}]|\{[^{}]*\})*\}/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) out.push({ from: m.index, to: m.index + m[0].length });
  return out;
}

/** True when a quote may be pasted as a quote into this LaTeX file position. */
export function latexPasteAllowed(text: string, offset: number): boolean {
  if (!latexProseAt(text, offset)) return false;
  // A chapter file has no \begin{document}: the whole file is body.
  const body = text.indexOf("\\begin{document}");
  if (body >= 0 && offset < body) return false;
  if (latexTitleRanges(text).some((r) => inside(r, offset))) return false;
  if (latexCiteRanges(text).some((r) => inside(r, offset))) return false;
  return true;
}

/**
 * True when a quote may be pasted as a quote into this Typst file position.
 * Uses the editor's own `typst-syntax` tree (`loadSyntaxSync` in tests; the
 * editor loads the wasm at mount).
 */
export function typstPasteAllowed(text: string, offset: number): boolean {
  const tree = new TypstTree(text);
  try {
    return tree.proseAt(offset);
  } finally {
    tree.free();
  }
}

// ── Notes (Markdown) ─────────────────────────────────────────────────────────

/** True when a quote may be pasted as a quote into this note position. */
export function notePasteAllowed(text: string, offset: number): boolean {
  // Fenced code blocks.
  const fence = /^(```+|~~~+)[^\n]*\n[\s\S]*?^\1[ \t]*$/gm;
  let m: RegExpExecArray | null;
  while ((m = fence.exec(text))) {
    if (inside({ from: m.index, to: m.index + m[0].length }, offset)) return false;
  }
  // Inline code spans.
  const code = /`+[^`]*`+/g;
  while ((m = code.exec(text))) if (inside({ from: m.index, to: m.index + m[0].length }, offset)) return false;
  // HTML comments.
  const comment = /<!--[\s\S]*?-->/g;
  while ((m = comment.exec(text))) if (inside({ from: m.index, to: m.index + m[0].length }, offset)) return false;
  return true;
}

/** True when a quote may be pasted as a quote into this editor position. */
export function pasteAllowedAt(text: string, offset: number, path: string): boolean {
  if (path.endsWith(".tex")) return latexPasteAllowed(text, offset);
  if (path.endsWith(".typ")) return typstPasteAllowed(text, offset);
  return false;
}

/** Load the Typst syntax wasm when it is not ready yet (false when loading fails). */
export async function ensureSyntaxLoaded(): Promise<boolean> {
  if (syntaxLoaded()) return true;
  try {
    await loadSyntax();
    return true;
  } catch {
    return false;
  }
}
