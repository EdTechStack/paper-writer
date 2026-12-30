/**
 * Drag selection over the transparent text layers of page images (live Preview
 * and paper reader).
 *
 * WebKit's own hit test falls back to an earlier span as soon as the pointer
 * leaves the glyph boxes (between two lines, in a margin), so the selection
 * flickers back to text the user already passed. Here the pointer always maps to
 * the nearest line of its own column and to the character under its x position,
 * like Preview.app. The browser still handles clicks, double and triple clicks.
 */

/** One span of a text layer in page points; `line` groups the spans of a line. */
export type TextBox = { text: string; x: number; y: number; w: number; h: number; line: number };

export type TextHit = {
  /** Index into the boxes (= the layer's child spans, same order). */
  index: number;
  /** Character offset inside the box's text. */
  offset: number;
};

type Line = { x0: number; x1: number; top: number; bottom: number; from: number; to: number };

/** Boxes of each rendered text layer, in the order of its child spans. */
const layers = new WeakMap<Element, readonly TextBox[]>();
const lineCache = new WeakMap<readonly TextBox[], Line[]>();

/** Tell the selection which box each child span of `layer` shows. */
export function registerTextLayer(layer: Element, boxes: readonly TextBox[]): void {
  layers.set(layer, boxes);
}

function linesOf(boxes: readonly TextBox[]): Line[] {
  let lines = lineCache.get(boxes);
  if (lines) return lines;
  lines = [];
  let id: number | null = null;
  boxes.forEach((b, i) => {
    const last = lines![lines!.length - 1];
    if (last && id === b.line) {
      last.x0 = Math.min(last.x0, b.x);
      last.x1 = Math.max(last.x1, b.x + b.w);
      last.top = Math.min(last.top, b.y);
      last.bottom = Math.max(last.bottom, b.y + b.h);
      last.to = i;
    } else {
      lines!.push({ x0: b.x, x1: b.x + b.w, top: b.y, bottom: b.y + b.h, from: i, to: i });
      id = b.line;
    }
  });
  lineCache.set(boxes, lines);
  return lines;
}

/** Distance from `v` to the range `a…b` (0 inside). */
const gap = (v: number, a: number, b: number) => (v < a ? a - v : v > b ? v - b : 0);

/** How far left of a column its text still counts as pointed at, pt. */
const COLUMN_SLOP = 6;

/** The lines of the pointer's column: a line in the other column never wins, however close its height is. */
function linesInColumn(lines: readonly Line[], x: number): Line[] {
  const beside = (a: Line, b: Line) => {
    const room = Math.max(a.bottom - a.top, b.bottom - b.top);
    return a.top - b.bottom <= room && b.top - a.bottom <= room;
  };
  return lines.filter(
    (l) =>
      !lines.some((other) => {
        if (other === l || !beside(l, other)) return false;
        // `other` starts right of `l` and the pointer already reached it.
        if (other.x0 >= l.x1) return other.x0 - COLUMN_SLOP <= x;
        // `l` starts right of the pointer and `other` covers the space left of it.
        if (l.x0 >= other.x1) return l.x0 - COLUMN_SLOP > x;
        return false;
      }),
  );
}

/** Character offset inside `box` for a pointer at `x`. */
function offsetIn(box: TextBox, x: number): number {
  const length = box.text.length;
  if (!(box.w > 0)) return 0;
  return Math.max(0, Math.min(length, Math.round(((x - box.x) / box.w) * length)));
}

/** Nearest text position to a point in page points. */
export function hitTestText(boxes: readonly TextBox[], x: number, y: number): TextHit | null {
  const lines = linesInColumn(linesOf(boxes), x);
  let line: Line | undefined;
  for (const l of lines) if (!line || gap(y, l.top, l.bottom) < gap(y, line.top, line.bottom)) line = l;
  if (!line) return null;
  // Well past the last line = the end of the text, well before the first one = its start.
  const height = line.bottom - line.top;
  if (y > line.bottom + height && !lines.some((l) => l.top > line.top)) {
    return { index: line.to, offset: boxes[line.to]!.text.length };
  }
  if (y < line.top - height && !lines.some((l) => l.top < line.top)) return { index: line.from, offset: 0 };
  let index = line.from;
  for (let i = line.from; i <= line.to; i++) {
    const b = boxes[i]!;
    const best = boxes[index]!;
    if (gap(x, b.x, b.x + b.w) < gap(x, best.x, best.x + best.w)) index = i;
  }
  return { index, offset: offsetIn(boxes[index]!, x) };
}

/** Text position under (or nearest to) a client point, over all text layers in `root`. */
export function textPointAt(root: ParentNode, x: number, y: number): { node: Node; offset: number } | null {
  let best: { el: HTMLElement; rect: DOMRect; boxes: readonly TextBox[] } | null = null;
  let bestGap = Infinity;
  for (const el of root.querySelectorAll<HTMLElement>("[data-text-layer]")) {
    const boxes = layers.get(el);
    if (!boxes?.length) continue;
    const rect = el.getBoundingClientRect();
    const d = Math.hypot(gap(x, rect.left, rect.right), gap(y, rect.top, rect.bottom));
    if (d < bestGap) {
      bestGap = d;
      best = { el, rect, boxes };
    }
  }
  if (!best) return null;
  const scale = best.rect.width / best.el.offsetWidth || 1;
  const hit = hitTestText(best.boxes, (x - best.rect.left) / scale, (y - best.rect.top) / scale);
  const node = hit && best.el.children[hit.index]?.firstChild;
  return node ? { node, offset: Math.min(hit.offset, node.textContent?.length ?? 0) } : null;
}

/** Pixels per frame while the pointer is held past an edge of the scroller. */
const edgeSpeed = (past: number) => Math.sign(past) * Math.min(24, 2 + Math.abs(past) / 6);

/**
 * Select text by dragging on the pages in `scroller`. `enabled` refuses a press
 * (another tool, a modifier). Returns the function that removes the listeners.
 */
export function attachDragSelect(scroller: HTMLElement, enabled: (e: MouseEvent) => boolean = () => true): () => void {
  let anchor: { node: Node; offset: number } | null = null;
  let point = { x: 0, y: 0 };
  let frame = 0;

  const extend = () => {
    const to = textPointAt(scroller, point.x, point.y);
    if (anchor && to) window.getSelection()?.setBaseAndExtent(anchor.node, anchor.offset, to.node, to.offset);
  };
  /** Past the top or bottom edge the pages scroll on under the pointer. */
  const edgeScroll = () => {
    frame = 0;
    if (!anchor) return;
    const r = scroller.getBoundingClientRect();
    const past = point.y < r.top ? point.y - r.top : point.y > r.bottom ? point.y - r.bottom : 0;
    if (!past) return;
    scroller.scrollTop += edgeSpeed(past);
    extend();
    frame = requestAnimationFrame(edgeScroll);
  };
  const stop = () => {
    anchor = null;
    cancelAnimationFrame(frame);
    frame = 0;
    window.removeEventListener("mousemove", onMove, true);
    window.removeEventListener("mouseup", stop, true);
  };
  const onMove = (e: MouseEvent) => {
    if (!(e.buttons & 1)) return stop();
    // Without this the browser extends the selection with its own hit test right after us.
    e.preventDefault();
    point = { x: e.clientX, y: e.clientY };
    extend();
    if (!frame) frame = requestAnimationFrame(edgeScroll);
  };
  const onDown = (e: MouseEvent) => {
    stop();
    if (e.button !== 0 || e.detail > 1 || e.shiftKey || !enabled(e)) return;
    if (!(e.target as Element | null)?.closest?.("[data-page]")) return;
    anchor = textPointAt(scroller, e.clientX, e.clientY);
    if (!anchor) return;
    window.addEventListener("mousemove", onMove, true);
    window.addEventListener("mouseup", stop, true);
  };

  scroller.addEventListener("mousedown", onDown);
  return () => {
    stop();
    scroller.removeEventListener("mousedown", onDown);
  };
}
