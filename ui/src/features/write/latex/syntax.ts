/**
 * LaTeX highlighting, folding and tiny editing aids (Issue 6 §6).
 *
 * The tokens come from `@codemirror/legacy-modes`'s `stex` parser (MIT); this
 * module maps them to the design's token colours (overview §7.1 / 03A-tex)
 * and refines the parser's generic `atom` token by looking at the command it
 * belongs to (`\label` green, `\ref`/`\cite` accent blue, other arguments
 * warm brown). Folding covers environments and section commands; `\begin{x}`
 * auto-closes with `\end{x}`; ⌘/ toggles `%`.
 */
import { ensureSyntaxTree, foldService, StreamLanguage, syntaxTree } from "@codemirror/language";
import { EditorSelection, type EditorState, type Extension, type Range, type Text, type TransactionSpec } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { stex } from "@codemirror/legacy-modes/mode/stex";
import { editorKeys, type EditorHandlers } from "~/shell/shortcuts";
import { stateCommand, toggleComment } from "../editor/format";
import s from "./latex.module.css";

const REF_COMMANDS = new Set([
  "ref",
  "eqref",
  "pageref",
  "autoref",
  "cref",
  "Cref",
  "vref",
  "nameref",
  "cite",
  "citep",
  "citet",
  "citealp",
  "citeauthor",
  "citeyear",
  "citeyearpar",
  "autocite",
  "parencite",
  "textcite",
  "footcite",
  "supercite",
  "nocite",
]);

const SECTION_BODY = /^\s*\\(?:part|chapter|section|subsection|subsubsection|paragraph|subparagraph)\*?\s*(?:\[[^\]]*\])?\s*\{/;

/** Last `\command` in `prefix` (with its offset) or `null`. */
function lastCommand(prefix: string): { name: string; index: number; length: number } | null {
  let out: { name: string; index: number; length: number } | null = null;
  for (const m of prefix.matchAll(/\\([A-Za-z@]+)\*?/g)) {
    out = { name: m[1]!, index: m.index!, length: m[0].length };
  }
  return out;
}

function atomClass(prefix: string, text: string): string | null {
  if (/^\d/.test(text) && !lastCommand(prefix)) return null;
  const cmd = lastCommand(prefix);
  if (!cmd) return null;
  const tail = prefix.slice(cmd.index + cmd.length);
  const openBracket = tail.lastIndexOf("[");
  const openBrace = tail.lastIndexOf("{");
  if (openBracket > openBrace && openBracket > tail.lastIndexOf("]")) return s.argument!;
  if (cmd.name === "label") return s.label!;
  if (REF_COMMANDS.has(cmd.name)) return s.reference!;
  return s.argument!;
}

function markFor(name: string, text: string, prefix: string): Decoration | null {
  switch (name) {
    case "tagName":
      // `\{` escapes are not commands; only `\word` gets the command colour.
      if (!/^\\[A-Za-z@]/.test(text)) return null;
      return Decoration.mark({
        class: /^\\(?:part|chapter|section|subsection|subsubsection|paragraph|subparagraph)\b/.test(text)
          ? s.commandSection!
          : s.command!,
      });
    case "atom": {
      const cls = atomClass(prefix, text);
      return cls ? Decoration.mark({ class: cls }) : null;
    }
    case "keyword":
    case "variableName.special":
    case "string":
    case "variableName.standard":
      return Decoration.mark({ class: s.argument! });
    case "comment":
      return Decoration.mark({ class: s.comment! });
    case "invalid":
      return Decoration.mark({ class: s.invalid! });
    default:
      return null;
  }
}

function buildDecorations(view: EditorView): DecorationSet {
  const ranges = view.visibleRanges;
  if (!ranges.length) return Decoration.none;
  const doc = view.state.doc;
  const from = ranges[0]!.from;
  const to = ranges[ranges.length - 1]!.to;
  const out: Range<Decoration>[] = [];
  const tree = ensureSyntaxTree(view.state, to, 50) ?? syntaxTree(view.state);
  const seen = new Set<string>();
  const add = (start: number, end: number, cls: string) => {
    if (end <= start) return;
    const key = `${start}:${end}`;
    if (seen.has(key)) return;
    seen.add(key);
    out.push(Decoration.mark({ class: cls }).range(start, end));
  };
  tree.iterate({
    from,
    to,
    enter: (node) => {
      const text = doc.sliceString(node.from, node.to);
      const line = doc.lineAt(node.from);
      const prefix = doc.sliceString(line.from, node.from);
      const mark = markFor(node.name, text, prefix);
      if (mark) {
        seen.add(`${node.from}:${node.to}`);
        out.push(mark.range(node.from, node.to));
      }
    },
  });
  const LABEL = /\\label\{([^}]*)\}/g;
  const REF = /\\(?:ref|eqref|pageref|autoref|cref|Cref|nameref|vref)\*?(?:\[[^\]]*\])?\{([^}]*)\}/g;
  const CITE = /\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])?\{([^}]*)\}/g;
  const ARG = /\\(?:includegraphics|usepackage|documentclass|begin|end|caption|title|author|date|emph|textbf|textit|texttt|textsc|footnote|autocite|cite)\*?(?:\[([^\]]*)\])?\{([^}]*)\}/g;
  // The stream parser has no argument token for many commands (and the design
  // wants labels green, refs/cites accent blue, other arguments brown).
  for (let n = doc.lineAt(from).number; n <= doc.lineAt(to).number; n++) {
    const line = doc.line(n);
    for (const m of line.text.matchAll(LABEL)) {
      const start = line.from + m.index! + m[0].indexOf("{") + 1;
      add(start, start + m[1]!.length, s.label!);
    }
    for (const m of line.text.matchAll(REF)) {
      const start = line.from + m.index! + m[0].indexOf("{") + 1;
      add(start, start + m[1]!.length, s.reference!);
    }
    for (const m of line.text.matchAll(CITE)) {
      const start = line.from + m.index! + m[0].indexOf("{") + 1;
      add(start, start + m[1]!.length, s.reference!);
    }
    for (const m of line.text.matchAll(ARG)) {
      const open = line.from + m.index! + m[0].indexOf("{") + 1;
      add(open, open + m[2]!.length, s.argument!);
      if (m[1]) {
        const opt = line.from + m.index! + m[0].indexOf("[") + 1;
        add(opt, opt + m[1].length, s.argument!);
      }
    }
    if (!SECTION_BODY.test(line.text)) continue;
    const open = line.text.indexOf("{", line.text.search(SECTION_BODY));
    if (open < 0) continue;
    const close = line.text.lastIndexOf("}");
    if (close > open) add(line.from + open + 1, line.from + close, s.sectionBody!);
  }
  return Decoration.set(out, true);
}

class LatexHighlight {
  decorations: DecorationSet;
  constructor(view: EditorView) {
    this.decorations = buildDecorations(view);
  }
  update(u: ViewUpdate) {
    if (u.docChanged || u.viewportChanged) this.decorations = buildDecorations(u.view);
  }
}

const highlightPlugin = ViewPlugin.fromClass(LatexHighlight, { decorations: (p) => p.decorations });

// ── Folding ──────────────────────────────────────────────────────────────────

export type LatexFold = { from: number; to: number };

/** Fold ranges of a LaTeX document: `\begin{env}` blocks and section text. */
export function latexFoldRanges(text: string): LatexFold[] {
  const lines = text.split("\n");
  const offsets: number[] = [];
  let at = 0;
  for (const line of lines) {
    offsets.push(at);
    at += line.length + 1;
  }
  const out: LatexFold[] = [];
  const stack: { env: string; line: number }[] = [];
  const sections: { level: number; line: number }[] = [];
  lines.forEach((line, i) => {
    const begin = /\\begin\{([^}]+)\}/.exec(line);
    if (begin) stack.push({ env: begin[1]!, line: i });
    const end = /\\end\{([^}]+)\}/.exec(line);
    if (end) {
      const top = stack.pop();
      if (top && top.env === end[1] && top.line < i) {
        out.push({ from: offsets[top.line]! + lines[top.line]!.length, to: offsets[i]! });
      }
    }
    const sec = /^\s*\\(part|chapter|section|subsection|subsubsection)\b/.exec(line);
    if (sec) {
      const order = ["part", "chapter", "section", "subsection", "subsubsection"];
      const level = order.indexOf(sec[1]!);
      while (sections.length && sections[sections.length - 1]!.level >= level) {
        const prev = sections.pop()!;
        if (prev.line < i) out.push({ from: offsets[prev.line]! + lines[prev.line]!.length, to: offsets[i]! });
      }
      sections.push({ level, line: i });
    }
  });
  for (const prev of sections) out.push({ from: offsets[prev.line]! + lines[prev.line]!.length, to: text.length });
  return out.sort((a, b) => a.from - b.from);
}

const foldCache = new WeakMap<Text, LatexFold[]>();

export const latexFoldService = foldService.of((state, lineStart, lineEnd) => {
  let folds = foldCache.get(state.doc);
  if (!folds) {
    folds = latexFoldRanges(state.doc.toString());
    foldCache.set(state.doc, folds);
  }
  return folds.find((f) => f.from >= lineStart && f.from <= lineEnd && f.to > lineEnd) ?? null;
});

// ── `\begin{x}` auto-closes `\end{x}` ───────────────────────────────────────

/** What to insert after typing `}` at `from..to`, or `null` when it is not an environment. */
export function environmentAutoClose(
  state: EditorState,
  from: number,
  to: number,
  text: string,
): { insert: string; cursor: number } | null {
  if (text !== "}" || from !== to) return null;
  const line = state.doc.lineAt(from);
  const before = state.sliceDoc(line.from, from) + "}";
  const m = /\\begin\{([A-Za-z@*]+)\}\s*$/.exec(before);
  if (!m) return null;
  // Do not add a second `\end` when the user already wrote one (skip the typed `}`).
  if (/^\s*\\end\{/.test(state.sliceDoc(to + text.length, Math.min(state.doc.length, to + 60)))) return null;
  const indent = /^\s*/.exec(line.text)?.[0] ?? "";
  return { insert: `}\n${indent}  \n${indent}\\end{${m[1]}}`, cursor: from + 1 + 1 + indent.length + 2 };
}

const environmentInput = EditorView.inputHandler.of((view, from, to, text) => {
  const auto = environmentAutoClose(view.state, from, to, text);
  if (!auto) return false;
  view.dispatch({
    changes: { from, to, insert: auto.insert },
    selection: { anchor: auto.cursor },
    userEvent: "input.complete",
  });
  return true;
});

/** Toggle `%` line comments (the Typst `//` keymap is lower precedence). */
export const latexCommentCommand = stateCommand((state) => toggleComment(state, "%"));

/** Bold / Italic wrap the selection in a LaTeX command (never Typst's `*…*`). */
export function wrapLatexCommand(state: EditorState, command: string): TransactionSpec {
  return state.changeByRange((range) => {
    const body = state.sliceDoc(range.from, range.to);
    const head = `\\${command}{`;
    return {
      changes: { from: range.from, to: range.to, insert: `${head}${body}}` },
      range: EditorSelection.range(range.from + head.length, range.from + head.length + body.length),
    };
  });
}

/** Figure wraps the selection in a `figure` environment, leaving the cursor in the caption. */
export function wrapLatexFigure(state: EditorState): TransactionSpec {
  return state.changeByRange((range) => {
    const body = state.sliceDoc(range.from, range.to).trim() || "\\includegraphics{}";
    const head = "\\begin{figure}\n  \\centering\n  ";
    const mid = "\n  \\caption{";
    const tail = "}\n\\end{figure}";
    const insert = `${head}${body}${mid}${tail}`;
    return {
      changes: { from: range.from, to: range.to, insert },
      range: EditorSelection.cursor(range.from + head.length + body.length + mid.length),
    };
  });
}

const SECTION_COMMANDS = ["section", "subsection", "subsubsection", "paragraph"] as const;
const HEADING = /^(\s*\\)(section|subsection|subsubsection|paragraph|chapter)(\*?\s*(?:\[[^\]]*\])?\s*\{)/;

/** Set the sectioning command of the selected line(s). */
export function setLatexHeading(state: EditorState, level: number): TransactionSpec {
  const command = SECTION_COMMANDS[Math.max(0, Math.min(level - 1, SECTION_COMMANDS.length - 1))]!;
  const lines = new Set<number>();
  for (const r of state.selection.ranges) {
    for (let n = state.doc.lineAt(r.from).number; n <= state.doc.lineAt(r.to).number; n++) lines.add(n);
  }
  const changes = [...lines].sort((a, b) => a - b).map((n) => {
    const line = state.doc.line(n);
    const m = HEADING.exec(line.text);
    if (m) {
      return { from: line.from + m[1]!.length, to: line.from + m[1]!.length + m[2]!.length, insert: command };
    }
    const indent = /^\s*/.exec(line.text)![0];
    const text = line.text.slice(indent.length);
    return { from: line.from + indent.length, to: line.to, insert: `\\${command}{${text}}` };
  });
  return { changes };
}

const latexFormatHandlers: EditorHandlers = {
  "editor.bold": stateCommand((state) => wrapLatexCommand(state, "textbf")),
  "editor.italic": stateCommand((state) => wrapLatexCommand(state, "emph")),
  "editor.comment": latexCommentCommand,
  "editor.heading-1": stateCommand((state) => setLatexHeading(state, 1)),
  "editor.heading-2": stateCommand((state) => setLatexHeading(state, 2)),
  "editor.heading-3": stateCommand((state) => setLatexHeading(state, 3)),
  "editor.heading-4": stateCommand((state) => setLatexHeading(state, 4)),
  "editor.figure": stateCommand(wrapLatexFigure),
};

const latexKeys = editorKeys("editor", latexFormatHandlers);

/** LaTeX language mode, token colours, folding, auto-close, `%` comments and format keys. */
export function latexSyntax(): Extension {
  return [
    StreamLanguage.define(stex),
    highlightPlugin,
    latexFoldService,
    environmentInput,
    latexKeys,
  ];
}
