/**
 * Format-preserving Typst commands (Issue 2 §2.1): Bold / Italic toggle `*…*` /
 * `_…_`, set the heading level of the current line, wrap the selection in
 * `#figure(…)`, Comment toggles `// ` line comments. Keys come from the map
 * (`COMMANDS` in `~/shell/keyboardMap`). Each command is one undoable
 * transaction and works on every selection range.
 */
import { EditorSelection, type ChangeSpec, type EditorState, type SelectionRange, type TransactionSpec } from "@codemirror/state";
import type { Command } from "@codemirror/view";
import { editorKeys, type EditorHandlers } from "~/shell/shortcuts";

type StateCommand = (state: EditorState) => TransactionSpec | null;

const toCommand =
  (f: StateCommand): Command =>
  (view) => {
    const spec = f(view.state);
    if (!spec) return false;
    view.dispatch(view.state.update(spec, { scrollIntoView: true, userEvent: "input.format" }));
    return true;
  };

/** Toggle a symmetric markup delimiter (`*` strong, `_` emph) around each range. */
export function toggleWrap(state: EditorState, mark: string): TransactionSpec {
  const n = mark.length;
  return state.changeByRange((range: SelectionRange) => {
    const { from, to } = range;
    const doc = state.doc;
    const before = doc.sliceString(Math.max(0, from - n), from);
    const after = doc.sliceString(to, to + n);
    const inner = doc.sliceString(from, to);
    // Delimiters just outside the selection (or around the cursor): remove them.
    if (before === mark && after === mark) {
      const changes: ChangeSpec[] = [
        { from: from - n, to: from },
        { from: to, to: to + n },
      ];
      return { changes, range: EditorSelection.range(from - n, to - n) };
    }
    // Selection includes the delimiters: unwrap.
    if (inner.length >= 2 * n && inner.startsWith(mark) && inner.endsWith(mark)) {
      const changes: ChangeSpec[] = [
        { from, to: from + n },
        { from: to - n, to },
      ];
      return { changes, range: EditorSelection.range(from, to - 2 * n) };
    }
    if (range.empty) {
      return { changes: { from, insert: mark + mark }, range: EditorSelection.cursor(from + n) };
    }
    return {
      changes: [
        { from, insert: mark },
        { from: to, insert: mark },
      ],
      range: EditorSelection.range(from + n, to + n),
    };
  });
}

const HEADING = /^(\s*)(=+)(\s+|$)/;

/** Set the heading level (1–6) of the lines touched by the selection; same level again removes it. */
export function setHeading(state: EditorState, level: number): TransactionSpec {
  const changes: ChangeSpec[] = [];
  const seen = new Set<number>();
  const lines = state.selection.ranges.flatMap((r) => {
    const out = [];
    for (let l = state.doc.lineAt(r.from).number; l <= state.doc.lineAt(r.to).number; l++) out.push(l);
    return out;
  });
  const allAtLevel = lines.every((n) => HEADING.exec(state.doc.line(n).text)?.[2]?.length === level);
  for (const n of lines) {
    if (seen.has(n)) continue;
    seen.add(n);
    const line = state.doc.line(n);
    const m = HEADING.exec(line.text);
    const indent = m ? m[1]!.length : /^\s*/.exec(line.text)![0].length;
    const end = m ? line.from + m[0].length : line.from + indent;
    const insert = allAtLevel ? "" : `${"=".repeat(level)} `;
    changes.push({ from: line.from + indent, to: end, insert });
  }
  return { changes };
}

/** Wrap each selection in `#figure(…, caption: [])`, leaving the cursor in the caption. */
export function wrapFigure(state: EditorState): TransactionSpec {
  return state.changeByRange((range) => {
    const body = state.sliceDoc(range.from, range.to).trim() || "image(\"\")";
    const content = /^[#[]/.test(body) ? body.replace(/^#/, "") : `[${body}]`;
    const head = `#figure(\n  ${content},\n  caption: [`;
    const insert = `${head}],\n)`;
    return {
      changes: { from: range.from, to: range.to, insert },
      range: EditorSelection.cursor(range.from + head.length),
    };
  });
}

/** ⌘/: toggle `// ` on every line touched by the selection (commented lines keep their indent). */
export function toggleLineComment(state: EditorState): TransactionSpec | null {
  return toggleComment(state, "//");
}

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Toggle a line-comment prefix on every line touched by the selection. */
export function toggleComment(state: EditorState, prefix: string): TransactionSpec | null {
  const COMMENT = new RegExp(`^(\\s*)${escapeRegExp(prefix)} ?`);
  const lineNos = new Set<number>();
  for (const r of state.selection.ranges) {
    const last = state.doc.lineAt(r.to);
    // A selection ending at column 0 doesn't include that line.
    const end = r.to > r.from && last.from === r.to ? last.number - 1 : last.number;
    for (let l = state.doc.lineAt(r.from).number; l <= end; l++) lineNos.add(l);
  }
  const lines = [...lineNos].sort((a, b) => a - b).map((n) => state.doc.line(n));
  const nonEmpty = lines.filter((l) => l.text.trim().length > 0);
  if (!nonEmpty.length) return null;
  const allCommented = nonEmpty.every((l) => COMMENT.test(l.text));
  const changes: ChangeSpec[] = [];
  if (allCommented) {
    for (const l of nonEmpty) {
      const m = COMMENT.exec(l.text)!;
      changes.push({ from: l.from + m[1]!.length, to: l.from + m[0].length });
    }
  } else {
    const indent = Math.min(...nonEmpty.map((l) => /^\s*/.exec(l.text)![0].length));
    for (const l of nonEmpty) changes.push({ from: l.from + indent, insert: `${prefix} ` });
  }
  return { changes };
}

export const toggleStrong = toCommand((s) => toggleWrap(s, "*"));
export const toggleEmph = toCommand((s) => toggleWrap(s, "_"));
export const headingCommand = (level: number) => toCommand((s) => setHeading(s, level));
export const figureCommand = toCommand(wrapFigure);
export const commentCommand = toCommand(toggleLineComment);

/** Adapter for language-specific state commands (LaTeX `%` comments). */
export const stateCommand = toCommand;

/** Typst format commands, keyed by the command map ids. */
export const typstFormatHandlers: EditorHandlers = {
  "editor.bold": toggleStrong,
  "editor.italic": toggleEmph,
  "editor.heading-1": headingCommand(1),
  "editor.heading-2": headingCommand(2),
  "editor.heading-3": headingCommand(3),
  "editor.heading-4": headingCommand(4),
  "editor.figure": figureCommand,
  "editor.comment": commentCommand,
};

/** Live keymap extension for Typst files (swapped in `syntaxFor`). */
export const typstFormatExtension = () => editorKeys("editor", typstFormatHandlers);
