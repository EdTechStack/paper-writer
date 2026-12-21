import { EditorSelection } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { EditorTarget } from "../seams";
import { flashLine } from "./setup";

/** Place the cursor/selection for an `EditorTarget`, scroll it into view, optionally flash its line. */
export function revealInView(view: EditorView, target: Omit<EditorTarget, "path">, opts: { focus?: boolean } = {}) {
  const doc = view.state.doc;
  const clamp = (n: number) => Math.max(0, Math.min(doc.length, n));
  let anchor: number;
  let head: number;
  if (target.select) {
    anchor = clamp(target.select.from);
    head = clamp(target.select.to);
  } else if (target.offset !== undefined) {
    anchor = head = clamp(target.offset);
  } else if (target.line !== undefined) {
    const n = Math.max(1, Math.min(doc.lines, target.line + 1));
    anchor = head = doc.line(n).from;
  } else {
    anchor = head = 0;
  }
  view.dispatch({
    selection: EditorSelection.single(anchor, head),
    effects: EditorView.scrollIntoView(head, { y: target.center ? "center" : "nearest", yMargin: 44 }),
    userEvent: "select.reveal",
  });
  if (target.flash) flashLine(view, head);
  if (opts.focus !== false) view.focus();
}

/** First visible document position (stored per file to restore the scroll position). */
export function topVisiblePos(view: EditorView): number {
  const rect = view.scrollDOM.getBoundingClientRect();
  const block = view.lineBlockAtHeight(Math.max(0, rect.top - view.documentTop));
  return block.from;
}
