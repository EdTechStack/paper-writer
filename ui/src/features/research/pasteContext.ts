/**
 * Where a copied quote may be pasted as a quote (Issue 11 §4): only in prose.
 * Code, raw text, math, comments, cite commands, the LaTeX preamble, title
 * fields and headings paste plain text. Pure; unit-tested.
 */
import { latexProseAt } from "~/features/write/latex/context";

type Range = { from: number; to: number };

const inside = (r: Range, offset: number) => offset >= r.from && offset < r.to;

/** Matching close for `open` at `at` (respects `\` escapes in LaTeX or quotes in Typst). */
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
  const re = /\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])*\{[^}]*\}/g;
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

// ── Typst ────────────────────────────────────────────────────────────────────

/** Ranges that are comments, raw text, strings, math or a `#` code expression. */
function typstPlainRanges(text: string): Range[] {
  const out: Range[] = [];
  let i = 0;
  const n = text.length;
  while (i < n) {
    const c = text[i]!;
    // Line comment.
    if (c === "/" && text[i + 1] === "/") {
      const nl = text.indexOf("\n", i);
      const to = nl < 0 ? n : nl + 1;
      out.push({ from: i, to });
      i = to;
      continue;
    }
    // Nested block comment.
    if (c === "/" && text[i + 1] === "*") {
      let depth = 1;
      let j = i + 2;
      while (j < n && depth > 0) {
        if (text[j] === "/" && text[j + 1] === "*") {
          depth++;
          j += 2;
        } else if (text[j] === "*" && text[j + 1] === "/") {
          depth--;
          j += 2;
        } else j++;
      }
      out.push({ from: i, to: j });
      i = j;
      continue;
    }
    // Raw text: `…` / ```…``` (closing run has the same length).
    if (c === "`") {
      let run = 1;
      while (text[i + run] === "`") run++;
      const close = text.indexOf("`".repeat(run), i + run);
      const to = close < 0 ? n : close + run;
      out.push({ from: i, to });
      i = to;
      continue;
    }
    // Math $…$ (single or multiple dollars).
    if (c === "$") {
      const close = text.indexOf("$", i + 1);
      const to = close < 0 ? n : close + 1;
      out.push({ from: i, to });
      i = to;
      continue;
    }
    // String literal.
    if (c === '"') {
      let j = i + 1;
      while (j < n) {
        if (text[j] === "\\") j += 2;
        else if (text[j] === '"') {
          j++;
          break;
        } else j++;
      }
      out.push({ from: i, to: j });
      i = j;
      continue;
    }
    // `#` code expression / directive.
    if (c === "#") {
      let j = i + 1;
      while (j < n && /[A-Za-z_]/.test(text[j]!)) j++;
      const ident = text.slice(i + 1, j);
      if (!ident) {
        i++;
        continue;
      }
      const directive = /^(let|set|show|import|include|bibliography|outline)$/.test(ident);
      let k = j;
      while (k < n && (text[k] === " " || text[k] === "\t")) k++;
      if (directive) {
        // A directive runs to the end of its line (a `(` block may continue over lines).
        let to = text.indexOf("\n", j);
        if (to < 0) to = n;
        if (ident === "let") {
          const eq = text.indexOf("=", j);
          if (eq >= 0 && eq < to) {
            let p = eq + 1;
            while (p < n && /\s/.test(text[p]!)) p++;
            if (text[p] === "(" || text[p] === "{" || text[p] === "[") {
              const close = matchingClose(text, p, text[p]!, text[p] === "(" ? ")" : text[p] === "{" ? "}" : "]");
              if (close >= 0) to = close + 1;
            }
          }
        }
        out.push({ from: i, to });
        i = to;
        continue;
      }
      if (text[k] === "(" || text[k] === "[" || text[k] === "{") {
        const close = matchingClose(text, k, text[k]!, text[k] === "(" ? ")" : text[k] === "{" ? "}" : "]");
        const to = close < 0 ? n : close + 1;
        out.push({ from: i, to });
        i = to;
        continue;
      }
      // Simple `#value` expression: through the identifier (plus chained `.field`).
      let to = j;
      while (text[to] === "." && /[A-Za-z_]/.test(text[to + 1] ?? "")) {
        to++;
        while (to < n && /[A-Za-z0-9_]/.test(text[to]!)) to++;
      }
      out.push({ from: i, to });
      i = to;
      continue;
    }
    i++;
  }
  // Headings (`= Title`, `== Section`): title fields, not prose.
  const lines = text.split("\n");
  let at = 0;
  for (const line of lines) {
    if (/^\s*=+\s/.test(line)) out.push({ from: at, to: at + line.length + 1 });
    at += line.length + 1;
  }
  // Existing citations `@key` and their `[p. 4]` supplement.
  const cite = /(^|[^\w@])@[A-Za-z][\w:.-]*/g;
  let m: RegExpExecArray | null;
  while ((m = cite.exec(text))) {
    const from = m.index + m[1]!.length;
    let to = m.index + m[0].length;
    if (text[to] === "[") {
      const close = matchingClose(text, to, "[", "]");
      if (close >= 0) to = close + 1;
    }
    out.push({ from, to });
  }
  return out;
}

/** True when a quote may be pasted as a quote into this Typst file position. */
export function typstPasteAllowed(text: string, offset: number): boolean {
  return !typstPlainRanges(text).some((r) => inside(r, offset));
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
