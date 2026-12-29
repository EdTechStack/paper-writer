/** Selection helpers of the reader (the drag itself is `~/lib/dragSelect`). */
import { isTextTarget } from "~/shell/actions";

/** ⌘C / Ctrl+C on a selected area highlight, unless typing in a text field. */
export function areaCopyKey(
  e: Pick<KeyboardEvent, "metaKey" | "ctrlKey" | "altKey" | "shiftKey" | "key" | "target">,
): boolean {
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "c") return false;
  return !isTextTarget(e.target as EventTarget | null);
}

export type SelectionPageRange = {
  /** First PDF page (0-based) of the selection. */
  page: number;
  /** Last PDF page (0-based); the same when the selection stays on one page. */
  lastPage: number;
};

function pageOfNode(node: Node): number | null {
  const el = (node.nodeType === 1 ? node : node.parentElement) as Element | null;
  const pageEl = el?.closest<HTMLElement>("[data-page]");
  const n = pageEl ? Number(pageEl.dataset.page) : NaN;
  return Number.isFinite(n) ? n : null;
}

/** First and last PDF page of a DOM range (Issue 11 §5, G6). */
export function selectionPageRange(range: Range): SelectionPageRange | null {
  const page = pageOfNode(range.startContainer);
  if (page == null) return null;
  const end = pageOfNode(range.endContainer) ?? page;
  return { page, lastPage: Math.max(page, end) };
}
