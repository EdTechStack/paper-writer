/**
 * Pure geometry of the live preview (Issue 2 §3): page layout in CSS px,
 * virtualization window, current page, page-pill dots, zoom clamping with
 * rubber-banding, and scroll anchors (page + pt offset) that survive
 * recompiles, zoom and resizes. No DOM here (unit-tested).
 */
import { rubberband } from "~/design/motion";

export type PageDims = { width_pt: number; height_pt: number };

/** Cursor-sync bar geometry, pt, page-relative (normalized `CursorBoxDto`; specta types f64 as nullable). */
export type SyncBox = { page: number; x_pt: number; top_pt: number; bottom_pt: number };

export function toSyncBox(b: { page: number; x_pt: number | null; top_pt: number | null; bottom_pt: number | null }): SyncBox {
  return { page: b.page, x_pt: b.x_pt ?? 0, top_pt: b.top_pt ?? 0, bottom_pt: b.bottom_pt ?? b.top_pt ?? 0 };
}

/** Page size with A4 fallback for missing values. */
export function dimsOf(p: { width_pt: number | null; height_pt: number | null } | undefined): PageDims {
  return { width_pt: p?.width_pt || A4.width_pt, height_pt: p?.height_pt || A4.height_pt };
}

/** One page placed on the canvas. `page` = 0-based document page; x/y/w/h in content px. */
export type PageBox = { page: number; x: number; y: number; w: number; h: number };

export type Row = { top: number; height: number; boxes: PageBox[] };

export type Layout = {
  /** px per pt. */
  scale: number;
  rows: Row[];
  /** Content size (px). */
  width: number;
  height: number;
  gap: number;
};

export type LayoutOptions = {
  scale: number;
  /** Pages per row (1 = vertical list, 2 = 04A spread). */
  columns: 1 | 2;
  gap: number;
  padTop: number;
  padBottom: number;
  padX: number;
  /** Scroller size: content is at least this wide and, when `centerY`, vertically centered if shorter. */
  viewportWidth: number;
  viewportHeight: number;
  centerY?: boolean;
};

/** 100% zoom: the design's page scale (548 px for an A4 page, 595.28 pt wide; 03A/03C). */
export const BASE_SCALE = 548 / 595.28;
export const ZOOM_MIN = 0.5;
export const ZOOM_MAX = 4;
/** Fallback page size before the first compile (A4). */
export const A4: PageDims = { width_pt: 595.28, height_pt: 841.89 };

export function computeLayout(pages: { page: number; dims: PageDims }[], o: LayoutOptions): Layout {
  const rows: Row[] = [];
  let maxRowWidth = 0;
  for (let i = 0; i < pages.length; i += o.columns) {
    const chunk = pages.slice(i, i + o.columns);
    const boxes = chunk.map((p) => ({ page: p.page, x: 0, y: 0, w: p.dims.width_pt * o.scale, h: p.dims.height_pt * o.scale }));
    const rowWidth = boxes.reduce((s, b) => s + b.w, 0) + o.gap * (boxes.length - 1);
    maxRowWidth = Math.max(maxRowWidth, rowWidth);
    rows.push({ top: 0, height: Math.max(...boxes.map((b) => b.h)), boxes });
  }
  const width = Math.max(o.viewportWidth, maxRowWidth + 2 * o.padX);
  const inner = rows.reduce((s, r) => s + r.height, 0) + o.gap * Math.max(0, rows.length - 1);
  let top = o.padTop;
  if (o.centerY) {
    const free = o.viewportHeight - o.padBottom - inner;
    top = Math.max(o.padTop, free / 2);
  }
  for (const r of rows) {
    r.top = top;
    const rowWidth = r.boxes.reduce((s, b) => s + b.w, 0) + o.gap * (r.boxes.length - 1);
    let x = (width - rowWidth) / 2;
    for (const b of r.boxes) {
      b.x = x;
      b.y = top + (r.height - b.h) / 2;
      x += b.w + o.gap;
    }
    top += r.height + o.gap;
  }
  const height = rows.length ? top - o.gap + o.padBottom : o.padTop + o.padBottom;
  return { scale: o.scale, rows, width, height, gap: o.gap };
}

/** Scale that makes the widest row fill the viewport width minus `padX` on both sides. */
export function fitWidthScale(pages: PageDims[], viewportWidth: number, columns: 1 | 2, padX: number, gap: number): number {
  const widest = pages.length ? Math.max(...pages.map((p) => p.width_pt)) : A4.width_pt;
  const avail = viewportWidth - 2 * padX - gap * (columns - 1);
  return Math.max(0.05, avail / (columns * widest));
}

// ── Virtualization ───────────────────────────────────────────────────────────

/** First row whose bottom edge is below `y` (binary search). */
function firstRowBelow(rows: Row[], y: number): number {
  let lo = 0;
  let hi = rows.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (rows[mid]!.top + rows[mid]!.height <= y) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/**
 * Rows intersecting `[from, to]` (content px), widened by `overscan` px on both
 * sides. Returns an inclusive index range, or `null` when nothing intersects.
 */
export function rowWindow(layout: Layout, from: number, to: number, overscan = 0): [number, number] | null {
  const rows = layout.rows;
  if (!rows.length) return null;
  const a = firstRowBelow(rows, from - overscan);
  let b = a;
  while (b < rows.length && rows[b]!.top < to + overscan) b++;
  return b > a ? [a, b - 1] : null;
}

/** Document pages whose boxes intersect the viewport (for `engine_viewport`). */
export function visiblePages(layout: Layout, scrollTop: number, viewportHeight: number): number[] {
  const w = rowWindow(layout, scrollTop, scrollTop + viewportHeight);
  if (!w) return [];
  const out: number[] = [];
  for (let i = w[0]; i <= w[1]; i++) for (const b of layout.rows[i]!.boxes) out.push(b.page);
  return out;
}

/** The page under the viewport's center line (nearest when the line falls into a gap). */
export function currentBox(layout: Layout, scrollTop: number, viewportHeight: number): PageBox | null {
  const y = scrollTop + viewportHeight / 2;
  let best: PageBox | null = null;
  let bestDist = Infinity;
  for (const r of layout.rows) {
    const d = y < r.top ? r.top - y : y > r.top + r.height ? y - r.top - r.height : 0;
    if (d < bestDist) {
      bestDist = d;
      best = r.boxes[0] ?? null;
    }
    if (r.top > y) break;
  }
  return best;
}

export function boxOf(layout: Layout, page: number): PageBox | undefined {
  for (const r of layout.rows) for (const b of r.boxes) if (b.page === page) return b;
  return undefined;
}

// ── Page pill dots (03A) ─────────────────────────────────────────────────────

/** Number of dot slots in the pill (Paper 03A: 5 dots + the current capsule). */
export const DOT_SLOTS = 6;

/**
 * Dots represent relative position, not pages: `current` (0-based) of `total`
 * maps to one of `min(slots, total)` slots (first page → first dot, last → last).
 * 03A: page 23 of 42 → 4th of 6.
 */
export function pageDots(current: number, total: number, slots = DOT_SLOTS): { count: number; active: number } {
  const count = Math.max(0, Math.min(slots, total));
  if (count <= 1) return { count, active: 0 };
  const t = Math.min(1, Math.max(0, current / (total - 1)));
  return { count, active: Math.round(t * (count - 1)) };
}

// ── Zoom ─────────────────────────────────────────────────────────────────────

export function clampZoom(z: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, z));
}

/** How far (as a factor) a pinch may overshoot a limit before resistance stops it. */
const RUBBER_FACTOR = 1.25;

/**
 * Displayed zoom while pinching: 1:1 inside [50%, 400%], rubber-banded (in log
 * space, so it feels the same at both ends) past the limits.
 */
export function rubberZoom(raw: number): number {
  const dim = Math.log(RUBBER_FACTOR);
  if (raw > ZOOM_MAX) return ZOOM_MAX * Math.exp(rubberband(Math.log(raw / ZOOM_MAX), dim));
  if (raw < ZOOM_MIN) return ZOOM_MIN * Math.exp(rubberband(Math.log(raw / ZOOM_MIN), dim));
  return raw;
}

/** ⌘+ / ⌘− steps (Preview.app-like). */
const ZOOM_STEPS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

export function zoomStep(z: number, dir: 1 | -1): number {
  const eps = 0.01;
  if (dir > 0) return ZOOM_STEPS.find((s) => s > z + eps) ?? ZOOM_MAX;
  return [...ZOOM_STEPS].reverse().find((s) => s < z - eps) ?? ZOOM_MIN;
}

export function zoomPercent(scale: number): number {
  return Math.round((scale / BASE_SCALE) * 100);
}

// ── Scroll anchors ───────────────────────────────────────────────────────────

/** A position in the document independent of zoom/layout: page + pt offset. */
export type Anchor = { page: number; xPt: number; yPt: number };

/** Document position under a content point (nearest page when in a gap). */
export function anchorAt(layout: Layout, x: number, y: number): Anchor | null {
  let best: PageBox | null = null;
  let bestDist = Infinity;
  for (const r of layout.rows) {
    const dy = y < r.top ? r.top - y : y > r.top + r.height ? y - r.top - r.height : 0;
    for (const b of r.boxes) {
      const dx = x < b.x ? b.x - x : x > b.x + b.w ? x - b.x - b.w : 0;
      const d = dy * 1e4 + dx; // rows first, then the nearest column
      if (d < bestDist) {
        bestDist = d;
        best = b;
      }
    }
  }
  if (!best) return null;
  return { page: best.page, xPt: (x - best.x) / layout.scale, yPt: (y - best.y) / layout.scale };
}

/** Content point of an anchor; falls back to the nearest existing page (pages removed by an edit). */
export function positionOf(layout: Layout, a: Anchor): { x: number; y: number } | null {
  let box = boxOf(layout, a.page);
  if (!box) {
    let best: PageBox | null = null;
    for (const r of layout.rows) for (const b of r.boxes) if (!best || Math.abs(b.page - a.page) < Math.abs(best.page - a.page)) best = b;
    if (!best) return null;
    box = best;
    return { x: box.x + a.xPt * layout.scale, y: box.page < a.page ? box.y + box.h : box.y };
  }
  return { x: box.x + a.xPt * layout.scale, y: box.y + a.yPt * layout.scale };
}

/**
 * New scroll offsets that keep `anchorPoint` (viewport px) over the same
 * document position after a layout change. Clamped to the scrollable range.
 */
export function anchoredScroll(
  prev: Layout,
  next: Layout,
  scroll: { left: number; top: number },
  anchorPoint: { x: number; y: number },
  viewport: { width: number; height: number },
): { left: number; top: number } {
  const a = anchorAt(prev, scroll.left + anchorPoint.x, scroll.top + anchorPoint.y);
  if (!a) return scroll;
  const p = positionOf(next, a);
  if (!p) return scroll;
  return {
    left: clamp(p.x - anchorPoint.x, 0, Math.max(0, next.width - viewport.width)),
    top: clamp(p.y - anchorPoint.y, 0, Math.max(0, next.height - viewport.height)),
  };
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/**
 * Scroll target that brings `[top, bottom]` (content px) into view, or `null`
 * when it is already fully visible inside the insets (auto-scroll only if off-screen).
 */
export function revealTarget(
  top: number,
  bottom: number,
  scrollTop: number,
  viewportHeight: number,
  insets: { top: number; bottom: number } = { top: 0, bottom: 0 },
  /** Scroll offset that shows the range's page from its top edge. */
  pageTop?: number,
): number | null {
  const visTop = scrollTop + insets.top;
  const visBottom = scrollTop + viewportHeight - insets.bottom;
  if (top >= visTop && bottom <= visBottom) return null;
  // Prefer showing the page from its top (03A) when the range fits that way.
  if (pageTop !== undefined && top >= pageTop + insets.top && bottom <= pageTop + viewportHeight - insets.bottom) return Math.max(0, pageTop);
  // Otherwise place the range a third down the viewport (reading position).
  return Math.max(0, top - (viewportHeight - insets.bottom) / 3);
}
