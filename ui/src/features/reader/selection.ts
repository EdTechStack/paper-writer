/**
 * Drag-selection hit testing over a PDF text layer (owner review 4b #5).
 *
 * WebKit's own caret hit test picks a position in an earlier line/block when the
 * pointer is in the whitespace just below the text, so the selection endpoint jumps
 * *backwards* while the user drags down. We instead map the pointer to the nearest
 * word in reading order on the nearest line (Preview.app behaviour) and never let a
 * downward drag end before its anchor.
 */
import { isTextTarget } from "~/shell/actions";
import type { Word } from "./textLayer";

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

export type WordHit = {
  /** Index into `words` (the text layer renders one span per word in the same order). */
  index: number;
  /** Caret offset inside the word's text node (0…length). */
  offset: number;
  line: number;
};

type LineBox = { line: number; top: number; bottom: number; from: number; to: number };

/** Per-line bounds of `words` (they arrive in reading order, words left to right). */
export function lineBoxes(words: readonly Word[]): LineBox[] {
  const out: LineBox[] = [];
  for (let i = 0; i < words.length; i++) {
    const w = words[i]!;
    const last = out[out.length - 1];
    if (last && last.line === w.line) {
      last.top = Math.min(last.top, w.y);
      last.bottom = Math.max(last.bottom, w.y + w.h);
      last.to = i;
    } else {
      out.push({ line: w.line, top: w.y, bottom: w.y + w.h, from: i, to: i });
    }
  }
  return out;
}

/** The line whose vertical span is nearest to `y` (below the last / above the first clamps). */
function nearestLine(lines: readonly LineBox[], y: number): LineBox | null {
  let best: LineBox | null = null;
  let bestD = Infinity;
  for (const l of lines) {
    const d = y < l.top ? l.top - y : y > l.bottom ? y - l.bottom : 0;
    if (d < bestD) {
      bestD = d;
      best = l;
    }
  }
  return best;
}

/** Caret offset inside `w` for a pointer at `x` (left/right of the glyphs clamps to the ends). */
export function offsetInWord(w: Word, x: number): number {
  const len = w.text.length;
  if (len === 0) return 0;
  if (x <= w.x) return 0;
  if (x >= w.x + w.w) return len;
  const f = w.w > 0 ? (x - w.x) / w.w : 0;
  return Math.max(0, Math.min(len, Math.round(f * len)));
}

/**
 * Nearest text position to a point in page points: the nearest line, then the word
 * containing `x` (or the nearest one on that line). Reading order only.
 */
export function hitTestWord(words: readonly Word[], x: number, y: number): WordHit | null {
  if (!words.length) return null;
  const line = nearestLine(lineBoxes(words), y);
  if (!line) return null;
  // Below the line (or in the gap after it) the nearest reading-order position is its end;
  // above it, its start. Only inside the line does the pointer's x pick the word.
  if (y > line.bottom) {
    const index = line.to;
    return { index, offset: words[index]!.text.length, line: line.line };
  }
  if (y < line.top) return { index: line.from, offset: 0, line: line.line };
  let pick = line.from;
  let bestD = Infinity;
  for (let i = line.from; i <= line.to; i++) {
    const w = words[i]!;
    const d = x < w.x ? w.x - x : x > w.x + w.w ? x - (w.x + w.w) : 0;
    if (d < bestD) {
      bestD = d;
      pick = i;
    }
    if (d === 0) break;
  }
  return { index: pick, offset: offsetInWord(words[pick]!, x), line: line.line };
}

/**
 * Keep the endpoint on the anchor's side of the selection while the pointer keeps
 * moving in one direction: dragging down never ends above the anchor, dragging up
 * never ends below it. Returns the word index to use for the endpoint.
 */
export function clampDrag(anchorIndex: number, endIndex: number, down: boolean): number {
  if (down && endIndex < anchorIndex) return anchorIndex;
  if (!down && endIndex > anchorIndex) return anchorIndex;
  return endIndex;
}
