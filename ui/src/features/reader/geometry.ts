/**
 * Pure geometry of the PDF reader (02A, 03H): page layout, `twpdf://` tile
 * grids, viewport → page mapping, selection rects → PDF rects. Everything here
 * is unit-tested; the components only apply the numbers.
 *
 * Units: PDF geometry is in page points (top-left origin, 0-based pages, as in
 * IPC). `k` = CSS px per pt. At zoom 100 % a US-letter page (612 pt) is 620 px
 * wide (issue §5.2 "pages 620 wide at 100%"). Tiles are 512 device px at
 * `scale = k × devicePixelRatio` (overview §6).
 */
import type { PageSize, Rect } from "~/ipc/client";
import { rubberband } from "~/design/motion";

export const TILE = 512;
/** CSS px per pt at zoom 1 (620 px for a 612 pt page). */
export const BASE_K = 620 / 612;
export const MIN_ZOOM = 0.5;
/** Owner (3b §B2): max 200 %. */
export const MAX_ZOOM = 2;
/** Zoom steps of ⌘+ / ⌘− and the toolbar pill. */
export const ZOOM_STEPS = [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2] as const;
/** Gap between pages and the column's top padding (02A: page starts 28 px below the toolbar). */
export const PAGE_GAP = 24;
export const COLUMN_PAD_TOP = 28;
export const COLUMN_PAD_BOTTOM = 72;

const n = (v: number | null | undefined, d: number) => (typeof v === "number" && Number.isFinite(v) && v > 0 ? v : d);

/** Page size in pt with specta's nullable floats resolved (US letter when unknown). */
export function pageSize(p: PageSize | undefined): { w: number; h: number } {
  return { w: n(p?.w, 612), h: n(p?.h, 792) };
}

export type PageBox = { page: number; top: number; height: number; width: number; w: number; h: number };

/** Vertical stack of pages at `k` px/pt: tops (CSS px, content coordinates) and sizes. */
export function layoutPages(pages: readonly PageSize[], k: number, gap = PAGE_GAP, padTop = COLUMN_PAD_TOP): {
  boxes: PageBox[];
  height: number;
  maxWidth: number;
} {
  let y = padTop;
  let maxWidth = 0;
  const boxes = pages.map((p, page) => {
    const { w, h } = pageSize(p);
    const box = { page, top: y, height: h * k, width: w * k, w, h };
    y += box.height + gap;
    maxWidth = Math.max(maxWidth, box.width);
    return box;
  });
  return { boxes, height: (boxes.length ? y - gap : y) + COLUMN_PAD_BOTTOM, maxWidth };
}

/** Index of the first box whose bottom is below `y` (binary search). */
function firstBelow(boxes: readonly PageBox[], y: number): number {
  let lo = 0;
  let hi = boxes.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (boxes[mid]!.top + boxes[mid]!.height < y) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

/** Pages intersecting `[scrollTop, scrollTop + viewport)`. */
export function visiblePages(boxes: readonly PageBox[], scrollTop: number, viewport: number): number[] {
  const out: number[] = [];
  for (let i = firstBelow(boxes, scrollTop); i < boxes.length; i++) {
    const b = boxes[i]!;
    if (b.top >= scrollTop + viewport) break;
    out.push(b.page);
  }
  return out;
}

/**
 * The "current" page: the one covering the line 35 % down the viewport (what
 * the reader is looking at), else the nearest one.
 */
export function currentPage(boxes: readonly PageBox[], scrollTop: number, viewport: number): number {
  if (!boxes.length) return 0;
  const probe = scrollTop + viewport * 0.35;
  const i = Math.min(firstBelow(boxes, probe), boxes.length - 1);
  return boxes[i]!.page;
}

/** Scroll position that shows `page` at the top (optionally at a pt offset inside it). */
export function scrollTopFor(boxes: readonly PageBox[], page: number, k: number, yPt = 0, margin = COLUMN_PAD_TOP): number {
  const b = boxes[Math.max(0, Math.min(page, boxes.length - 1))];
  if (!b) return 0;
  return Math.max(0, b.top + yPt * k - margin);
}

/** Page nearest to content y (between pages, above the first / below the last). */
export function nearestPage(boxes: readonly PageBox[], y: number): number {
  if (!boxes.length) return 0;
  let best = boxes[0]!.page;
  let bestD = Infinity;
  for (const b of boxes) {
    const d = y < b.top ? b.top - y : y > b.top + b.height ? y - (b.top + b.height) : 0;
    if (d < bestD) {
      bestD = d;
      best = b.page;
    }
  }
  return best;
}

/** Visible pages ± `extra` (text layers, tiles), clamped to the document. */
export function withNeighbours(pages: readonly number[], count: number, extra = 1): number[] {
  if (!pages.length) return [];
  const lo = Math.max(0, pages[0]! - extra);
  const hi = Math.min(count - 1, pages[pages.length - 1]! + extra);
  const out: number[] = [];
  for (let p = lo; p <= hi; p++) out.push(p);
  return out;
}

// ── Zoom & tiles ─────────────────────────────────────────────────────────────

export function clampZoom(z: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
}

/** How far (as a factor) a pinch may overshoot a limit before resistance stops it. */
const RUBBER_FACTOR = 1.25;

/**
 * Displayed zoom while pinching: 1:1 inside `[lo, hi]`, rubber-banded in log
 * space past the limits (so it feels the same at both ends). The 03H pane
 * passes its fit-relative range; the reader its 50–200 %.
 */
export function rubberBetween(raw: number, lo: number, hi: number): number {
  const dim = Math.log(RUBBER_FACTOR);
  if (raw > hi) return hi * Math.exp(rubberband(Math.log(raw / hi), dim));
  if (raw < lo) return lo * Math.exp(rubberband(Math.log(raw / lo), dim));
  return raw;
}

/** Reader pinch range (50–200 %). */
export function rubberZoom(raw: number): number {
  return rubberBetween(raw, MIN_ZOOM, MAX_ZOOM);
}

/** Next zoom step up (+1) or down (−1) from `z`. */
export function stepZoom(z: number, dir: 1 | -1): number {
  if (dir > 0) return ZOOM_STEPS.find((s) => s > z + 1e-3) ?? MAX_ZOOM;
  return [...ZOOM_STEPS].reverse().find((s) => s < z - 1e-3) ?? MIN_ZOOM;
}

/** Zoom that makes the widest page fill `available` px (⌘0 "fit width", the 03H pane). */
export function fitWidthZoom(pages: readonly PageSize[], available: number): number {
  const w = pages.reduce((m, p) => Math.max(m, pageSize(p).w), 0) || 612;
  return clampZoom(available / (w * BASE_K));
}

/** Fit-width of the Reader page, keeping the floating cards their space (02A/02E). */
export function readerFitZoom(
  pages: readonly PageSize[],
  viewWidth: number,
  insets: Insets = { left: 0, right: 0 },
  pad = 25,
): number {
  return fitWidthZoom(pages, Math.max(200, viewWidth - pad * 2 - insets.left - insets.right));
}

/** Tile scale for the URL: `k × dpr` with 2 decimals (the cache key; overview §6). */
export function tileScale(k: number, dpr: number): string {
  return (Math.round(k * dpr * 100) / 100).toFixed(2);
}

export type Tile = {
  tx: number;
  ty: number;
  /** Position/size in page pt (the tile layer is scaled by `k`). */
  x: number;
  y: number;
  w: number;
  h: number;
};

/** Tiles of a `w × h` pt page at `scale` device px per pt (edge tiles are smaller, like `render_tile`). */
export function tilesFor(w: number, h: number, scale: number): Tile[] {
  const pw = Math.ceil(w * scale);
  const ph = Math.ceil(h * scale);
  const out: Tile[] = [];
  for (let ty = 0; ty * TILE < ph; ty++) {
    for (let tx = 0; tx * TILE < pw; tx++) {
      const bw = Math.min(TILE, pw - tx * TILE);
      const bh = Math.min(TILE, ph - ty * TILE);
      out.push({ tx, ty, x: (tx * TILE) / scale, y: (ty * TILE) / scale, w: bw / scale, h: bh / scale });
    }
  }
  return out;
}

const windows = typeof navigator !== "undefined" && /Windows/i.test(navigator.userAgent);

/** `twpdf://<project>/<sha>/<page>/<scale>/<tx>_<ty>.png` (WebView2: `http://twpdf.localhost/…`). */
export function tileUrl(projectId: string, sha: string, page: number, scale: string, tx: number, ty: number): string {
  return `${pdfBase(projectId)}/${sha}/${page}/${scale}/${tx}_${ty}.png`;
}

/** Instant low-res page (scale 0.25). */
export function lowUrl(projectId: string, sha: string, page: number): string {
  return `${pdfBase(projectId)}/${sha}/${page}/low.png`;
}

/** First-page thumbnail (01D inspector). */
export function thumbUrl(projectId: string, sha: string): string {
  return windows ? `http://twthumb.localhost/paper/${projectId}/${sha}` : `twthumb://paper/${projectId}/${sha}`;
}

function pdfBase(projectId: string): string {
  return windows ? `http://twpdf.localhost/${projectId}` : `twpdf://${projectId}`;
}

// ── Selection ↔ PDF rects ────────────────────────────────────────────────────

export type ClientRect = { left: number; top: number; right: number; bottom: number };

/**
 * Viewport rects of a selection (`Range.getClientRects()`, one per word span)
 * → PDF rects on the page whose box is at `origin` (viewport px) at `k`:
 * merged per line (rects whose vertical centres are within half a line), so a
 * highlight is one rect per line, like the design.
 */
export function clientRectsToPdf(rects: readonly ClientRect[], origin: { left: number; top: number }, k: number): Box[] {
  const pts = rects
    .filter((r) => r.right - r.left > 0.5 && r.bottom - r.top > 0.5)
    .map((r) => ({
      x0: (r.left - origin.left) / k,
      y0: (r.top - origin.top) / k,
      x1: (r.right - origin.left) / k,
      y1: (r.bottom - origin.top) / k,
    }))
    .sort((a, b) => a.y0 - b.y0 || a.x0 - b.x0);
  return mergeLines(pts);
}

/** A PDF rect with numbers only (specta exports `f32` as `number | null`). */
export type Box = { x0: number; y0: number; x1: number; y1: number };

export function toBox(r: Rect): Box {
  return { x0: r.x0 ?? 0, y0: r.y0 ?? 0, x1: r.x1 ?? 0, y1: r.y1 ?? 0 };
}

/** Merge rects on the same line into one (by vertical overlap). */
export function mergeLines(rects: readonly Rect[]): Box[] {
  const out: Box[] = [];
  for (const r of rects.map(toBox)) {
    const last = out[out.length - 1];
    if (last) {
      const h = Math.min(last.y1 - last.y0, r.y1 - r.y0);
      const overlap = Math.min(last.y1, r.y1) - Math.max(last.y0, r.y0);
      if (overlap > h * 0.5) {
        last.x0 = Math.min(last.x0, r.x0);
        last.x1 = Math.max(last.x1, r.x1);
        last.y0 = Math.min(last.y0, r.y0);
        last.y1 = Math.max(last.y1, r.y1);
        continue;
      }
    }
    out.push({ ...r });
  }
  return out.map((r) => ({ x0: round2(r.x0), y0: round2(r.y0), x1: round2(r.x1), y1: round2(r.y1) }));
}

const round2 = (v: number) => Math.round(v * 100) / 100;

/** Bounding box of rects (pt). */
export function bounds(rects: readonly Rect[]): Box | null {
  if (!rects.length) return null;
  return rects.map(toBox).reduce((a, r) => ({
    x0: Math.min(a.x0, r.x0),
    y0: Math.min(a.y0, r.y0),
    x1: Math.max(a.x1, r.x1),
    y1: Math.max(a.y1, r.y1),
  }));
}

/** Where a highlight's leader line starts: right end of its first line, vertically centred (pt). */
export function leaderAnchor(rects: readonly Rect[]): { x: number; y: number } | null {
  const boxes = rects.map(toBox);
  const first = [...boxes].sort((a, b) => a.y0 - b.y0 || a.x0 - b.x0)[0];
  if (!first) return null;
  const line = boxes.filter((r) => Math.abs(r.y0 - first.y0) < (first.y1 - first.y0) / 2);
  const x1 = Math.max(...line.map((r) => r.x1));
  return { x: x1, y: (first.y0 + first.y1) / 2 };
}

/** Normalised rectangle from two drag corners (Area tool), clamped to the page. */
export function dragRect(a: { x: number; y: number }, b: { x: number; y: number }, w: number, h: number): Box {
  const c = (v: number, max: number) => Math.min(max, Math.max(0, v));
  return {
    x0: round2(c(Math.min(a.x, b.x), w)),
    y0: round2(c(Math.min(a.y, b.y), h)),
    x1: round2(c(Math.max(a.x, b.x), w)),
    y1: round2(c(Math.max(a.y, b.y), h)),
  };
}

// ── Horizontal layout under the floating cards (02A / 02C) ───────────────────

/** Space the floating cards cover on each side of the reading area (02A: paper note 12 + 318 + 12, margin notes 330). */
export type Insets = { left: number; right: number };

/**
 * Width of the scroll content and left edge of a page `pageWidth` px wide in a
 * reading area `viewWidth` px wide whose sides are covered by `insets`.
 * The page is centred in the window when it fits between the cards (02A);
 * otherwise the content grows so that every part of the page can be scrolled
 * out from under the cards (02C, up to 200 %): never clipped.
 */
export function pageColumn(viewWidth: number, pageWidth: number, insets: Insets, pad = 24): { contentWidth: number; left: number } {
  const centred = (viewWidth - pageWidth) / 2;
  if (centred >= insets.left + pad / 2 && centred >= insets.right + pad / 2) return { contentWidth: viewWidth, left: Math.round(centred) };
  const contentWidth = Math.max(viewWidth, Math.ceil(pageWidth + insets.left + insets.right + 2 * pad));
  const free = contentWidth - insets.left - insets.right - pageWidth;
  return { contentWidth, left: Math.round(insets.left + free / 2) };
}
