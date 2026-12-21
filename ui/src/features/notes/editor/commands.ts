/**
 * Format commands of the note editor (07A bottom bar B · I · H · list ·
 * checklist · "@ cite" · "[[ link", plus ⌘B / ⌘I).
 */
import { startCompletion } from "@codemirror/autocomplete";
import { EditorSelection, type ChangeSpec } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

/** Wrap / unwrap the selection (or the word at the cursor) in `marker` (`**`, `*`). */
export function toggleWrap(view: EditorView, marker: string): boolean {
  const { state } = view;
  const tr = state.changeByRange((range) => {
    let { from, to } = range;
    if (from === to) {
      const w = state.wordAt(from);
      if (w) ({ from, to } = w);
    }
    const n = marker.length;
    const before = state.sliceDoc(from - n, from);
    const after = state.sliceDoc(to, to + n);
    // `**` must not be mistaken for an italic `*` pair and vice versa.
    const wrapped =
      before === marker &&
      after === marker &&
      (n === 2 || (state.sliceDoc(from - 2, from) !== "**" && state.sliceDoc(to, to + 2) !== "**"));
    if (wrapped) {
      return {
        changes: [
          { from: from - n, to: from, insert: "" },
          { from: to, to: to + n, insert: "" },
        ],
        range: EditorSelection.range(range.anchor - n, range.head - n),
      };
    }
    if (from === to) {
      return { changes: { from, insert: marker + marker }, range: EditorSelection.cursor(from + n) };
    }
    return {
      changes: [
        { from, insert: marker },
        { from: to, insert: marker },
      ],
      range: EditorSelection.range(from + n, to + n),
    };
  });
  view.dispatch(state.update(tr, { scrollIntoView: true, userEvent: "input.format" }));
  view.focus();
  return true;
}

type Prefix = { re: RegExp; insert: string };
const HEADING: Prefix = { re: /^#{1,6} /, insert: "## " };
const BULLET: Prefix = { re: /^(\s*)[-*+] (?!\[[ xX]\] )/, insert: "- " };
const TASK: Prefix = { re: /^(\s*)[-*+] \[[ xX]\] /, insert: "- [ ] " };
const ANY_PREFIX = /^(\s*)(#{1,6} |[-*+] \[[ xX]\] |[-*+] |\d+[.)] |> )/;

/** Toggle a line prefix on every selected line (headings, bullets, tasks). */
function toggleLinePrefix(view: EditorView, p: Prefix): boolean {
  const { state } = view;
  const changes: ChangeSpec[] = [];
  const seen = new Set<number>();
  const lines = state.selection.ranges.flatMap((r) => {
    const out = [];
    for (let pos = r.from; pos <= r.to;) {
      const l = state.doc.lineAt(pos);
      if (!seen.has(l.number)) {
        seen.add(l.number);
        out.push(l);
      }
      pos = l.to + 1;
    }
    return out;
  });
  const allHave = lines.every((l) => p.re.test(l.text));
  for (const l of lines) {
    const has = p.re.exec(l.text);
    if (allHave && has) {
      const indent = has[1] ?? "";
      changes.push({ from: l.from + indent.length, to: l.from + has[0].length, insert: "" });
    } else {
      const other = ANY_PREFIX.exec(l.text);
      const indent = other?.[1] ?? "";
      changes.push({
        from: l.from + indent.length,
        to: other ? l.from + other[0].length : l.from + indent.length,
        insert: p.insert,
      });
    }
  }
  view.dispatch({ changes, scrollIntoView: true, userEvent: "input.format" });
  view.focus();
  return true;
}

export const toggleBold = (v: EditorView) => toggleWrap(v, "**");
export const toggleItalic = (v: EditorView) => toggleWrap(v, "*");
export const toggleHeading = (v: EditorView) => toggleLinePrefix(v, HEADING);
export const toggleBullet = (v: EditorView) => toggleLinePrefix(v, BULLET);
export const toggleTask = (v: EditorView) => toggleLinePrefix(v, TASK);

/** Insert a trigger ("@" or "[[") at the cursor and open the completion list. */
export function insertTrigger(view: EditorView, text: "@" | "[["): boolean {
  const { state } = view;
  const tr = state.changeByRange((r) => {
    const before = state.sliceDoc(r.from - 1, r.from);
    const lead = before && !/\s|\(/.test(before) ? " " : "";
    const insert = lead + (text === "[[" ? "[[]]" : "@");
    const cursor = r.from + lead.length + text.length;
    return { changes: { from: r.from, to: r.to, insert }, range: EditorSelection.cursor(cursor) };
  });
  view.dispatch(state.update(tr, { scrollIntoView: true, userEvent: "input.type" }));
  view.focus();
  startCompletion(view);
  return true;
}

/**
 * Enter in a list item continues the list (`- `, `- [ ] `); on an empty item it
 * ends the list. Returns false when not in a list (default Enter).
 */
export function continueList(view: EditorView): boolean {
  const { state } = view;
  const r = state.selection.main;
  if (!r.empty) return false;
  const l = state.doc.lineAt(r.head);
  const m = /^(\s*)([-*+] \[[ xX]\] |[-*+] |(\d+)([.)]) )/.exec(l.text);
  if (!m || r.head < l.from + m[0].length) return false;
  if (l.text.trim() === m[0].trim()) {
    view.dispatch({ changes: { from: l.from, to: l.to, insert: "" }, userEvent: "delete" });
    return true;
  }
  let next = m[2]!;
  if (/\[[xX]\]/.test(next)) next = next.replace(/\[[xX]\]/, "[ ]");
  if (m[3]) next = `${Number(m[3]) + 1}${m[4]} `;
  const insert = `\n${m[1]}${next}`;
  view.dispatch({
    changes: { from: r.head, insert },
    selection: { anchor: r.head + insert.length },
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}
