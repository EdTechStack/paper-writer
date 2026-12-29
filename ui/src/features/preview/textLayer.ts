/**
 * Selectable text layer of a preview page (Issue 2b §B1), like pdf.js: the
 * page's text runs (`engine_page_text`) become transparent, absolutely
 * positioned spans over the page image, so native selection, ⌘C and ⌘A work.
 *
 * Geometry is in pt (page-relative, top-left origin). The layer element is
 * `width_pt × height_pt` CSS px and scaled by the page scale (px per pt) with a
 * single `transform`, so zoom changes touch one style, not every span.
 *
 * Runs are split into words (each word keeps its trailing spaces) and every word
 * span is stretched horizontally to its exact width from `char_x`, so selection
 * edges land on the real glyph boundaries at any zoom (≤ 1 px at 100 %).
 */
import type { PageTextDto, TextRunDto } from "~/ipc/client";
import { registerTextLayer } from "~/lib/dragSelect";
import { timed } from "~/lib/perfMarks";

/** One word span, pt. */
export type TextSegment = {
  text: string;
  /** Index of the run in `PageTextDto.runs`. */
  run: number;
  line: number;
  x: number;
  y: number;
  w: number;
  h: number;
  size: number;
};

const num = (v: number | null | undefined, d = 0) => (typeof v === "number" && Number.isFinite(v) ? v : d);

/** Run geometry with specta's nullable floats resolved. */
function runBox(r: TextRunDto) {
  const size = num(r.size_pt, 10);
  return { x: num(r.x_pt), y: num(r.y_pt), w: num(r.width_pt), h: num(r.height_pt, size * 1.2) || size * 1.2, size };
}

/** Split runs into word segments (word + trailing whitespace), positioned with `char_x`. */
export function segmentsOf(text: PageTextDto): TextSegment[] {
  const out: TextSegment[] = [];
  text.runs.forEach((r, ri) => {
    const b = runBox(r);
    const chars = Array.from(r.text);
    if (!chars.length) return;
    const cx = r.char_x.map((v) => num(v, Number.NaN));
    const precise = cx.length === chars.length && cx.every((v) => Number.isFinite(v));
    if (!precise) {
      out.push({ text: r.text, run: ri, line: r.line, x: b.x, y: b.y, w: b.w, h: b.h, size: b.size });
      return;
    }
    let start = 0;
    while (start < chars.length) {
      let end = start;
      while (end < chars.length && !/\s/.test(chars[end]!)) end++;
      while (end < chars.length && /\s/.test(chars[end]!)) end++;
      if (end === start) end++;
      const x0 = cx[start]!;
      const x1 = end < chars.length ? cx[end]! : b.w;
      out.push({
        text: chars.slice(start, end).join(""),
        run: ri,
        line: r.line,
        x: b.x + x0,
        y: b.y,
        w: Math.max(0, x1 - x0),
        h: b.h,
        size: b.size,
      });
      start = end;
    }
  });
  return out;
}

/** A segment's rectangle in page px at `scale` (px per pt): what the user sees selected. */
export function segmentRect(seg: TextSegment, scale: number) {
  return { left: seg.x * scale, top: seg.y * scale, width: seg.w * scale, height: seg.h * scale };
}

// ── Measuring (horizontal fit) ───────────────────────────────────────────────

/** Font of the (invisible) layer text. Any font works: every span is stretched to its real width. */
export const LAYER_FONT = "sans-serif";

export type Measure = (text: string, sizePx: number) => number;

let ctx: OffscreenCanvasRenderingContext2D | null | undefined;
const widths = new Map<string, number>();

/** Width of `text` in `LAYER_FONT` at 100 px (canvas), estimated where no canvas exists (tests). */
function measure100(text: string): number {
  let w = widths.get(text);
  if (w !== undefined) return w;
  if (ctx === undefined) {
    ctx = typeof OffscreenCanvas !== "undefined" ? new OffscreenCanvas(1, 1).getContext("2d") : null;
    if (ctx) ctx.font = `100px ${LAYER_FONT}`;
  }
  w = ctx ? ctx.measureText(text).width : Array.from(text).length * 50;
  if (widths.size > 20_000) widths.clear();
  widths.set(text, w);
  return w;
}

export const defaultMeasure: Measure = (text, size) => (measure100(text) * size) / 100;

/** `scaleX` that stretches the span's natural width to the segment's width. */
export function fitScale(seg: TextSegment, measure: Measure = defaultMeasure): number {
  const natural = measure(seg.text, seg.size);
  if (!(natural > 0) || !(seg.w > 0)) return 1;
  return seg.w / natural;
}

// ── DOM ──────────────────────────────────────────────────────────────────────

/** Fill `layer` with one span per segment (replaces the previous content). */
export function renderTextLayer(layer: HTMLElement, text: PageTextDto, measure: Measure = defaultMeasure) {
  timed("preview.textLayer", () => {
    const frag = document.createDocumentFragment();
    const segments = segmentsOf(text);
    for (const seg of segments) {
      const span = document.createElement("span");
      span.textContent = seg.text;
      span.dataset.line = String(seg.line);
      span.dataset.run = String(seg.run);
      const st = span.style;
      st.left = `${seg.x}px`;
      st.top = `${seg.y}px`;
      st.height = `${seg.h}px`;
      st.lineHeight = `${seg.h}px`;
      st.fontSize = `${seg.size}px`;
      const k = fitScale(seg, measure);
      if (Math.abs(k - 1) > 1e-3) st.transform = `scaleX(${k.toFixed(4)})`;
      frag.append(span);
    }
    layer.replaceChildren(frag);
    registerTextLayer(layer, segments);
    layer.dataset.hash = text.hash;
  });
}

/** Layer element size/transform for a page of `width_pt × height_pt` at `scale` px per pt. */
export function layerStyle(width_pt: number, height_pt: number, scale: number) {
  return { width: `${width_pt}px`, height: `${height_pt}px`, transform: `scale(${scale})` };
}

// ── Copy ─────────────────────────────────────────────────────────────────────

type Piece = { text: string; line: number; run: number; layer: Element };

/**
 * Plain text of `range` within the text layers under `root`, in reading order:
 * a line break between lines (and pages), a space between separated runs on a
 * line, trailing spaces of a line trimmed.
 */
export function selectedText(root: ParentNode, range: Range): string {
  const pieces: Piece[] = [];
  const spans = [...root.querySelectorAll<HTMLElement>("[data-text-layer]")]
    .filter((layer) => range.intersectsNode(layer))
    .flatMap((layer) => [...layer.querySelectorAll<HTMLElement>(":scope > span")]);
  for (const span of spans) {
    const t = span.firstChild;
    if (!t || t.nodeType !== Node.TEXT_NODE || !range.intersectsNode(t)) continue;
    const full = t.textContent ?? "";
    const from = range.startContainer === t ? range.startOffset : 0;
    const to = range.endContainer === t ? range.endOffset : full.length;
    if (to <= from) continue;
    pieces.push({ text: full.slice(from, to), line: Number(span.dataset.line), run: Number(span.dataset.run), layer: span.parentElement! });
  }
  return joinPieces(pieces);
}

export function joinPieces(pieces: { text: string; line: number; run: number; layer?: unknown }[]): string {
  let out = "";
  let prev: (typeof pieces)[number] | null = null;
  for (const p of pieces) {
    if (prev) {
      if (prev.layer !== p.layer || prev.line !== p.line) out = out.replace(/[ \t]+$/, "") + "\n";
      else if (prev.run !== p.run && !/\s$/.test(out) && !/^\s/.test(p.text)) out += " ";
    }
    out += p.text;
    prev = p;
  }
  return out.replace(/[ \t]+$/, "");
}

/** Plain text of a whole page (tests, ⌘A + ⌘C). */
export function pageTextString(text: PageTextDto): string {
  return joinPieces(segmentsOf(text).map((s) => ({ text: s.text, line: s.line, run: s.run })));
}

// ── Fetching (cache by page hash) ────────────────────────────────────────────

const cache = new Map<string, Promise<PageTextDto | null>>();
const CACHE_MAX = 64;

/**
 * Text of a page, cached by `projectId:page:hash` (a new hash = a new entry).
 * Failures resolve to `null` (an engine without `PageText`, a stale hash); a
 * failed entry is dropped so the next mount retries.
 */
export function loadPageText(
  projectId: string,
  page: number,
  hash: string,
  fetch: (projectId: string, page: number, hash: string) => Promise<PageTextDto | null>,
): Promise<PageTextDto | null> {
  const key = `${projectId}:${page}:${hash}`;
  let p = cache.get(key);
  if (p) {
    cache.delete(key);
    cache.set(key, p);
    return p;
  }
  p = fetch(projectId, page, hash).catch(() => null);
  cache.set(key, p);
  void p.then((r) => {
    if (r === null && cache.get(key) === p) setTimeout(() => cache.get(key) === p && cache.delete(key), 2000);
  });
  while (cache.size > CACHE_MAX) cache.delete(cache.keys().next().value!);
  return p;
}

export function clearPageTextCache() {
  cache.clear();
}

// ── Find (deep links) ────────────────────────────────────────────────────────

/**
 * Range of the first match of `pattern` in the text layers under `root`, read
 * as the copied text would be, with a space between lines and separated runs
 * (sentences match across line breaks). `null` if nothing matches.
 */
export function findTextRange(root: ParentNode, pattern: RegExp): Range | null {
  let flat = "";
  const at: [Text, number][] = [];
  let prev: HTMLElement | null = null;
  for (const span of root.querySelectorAll<HTMLElement>("[data-text-layer] > span")) {
    const t = span.firstChild;
    if (!t || t.nodeType !== Node.TEXT_NODE) continue;
    const text = t as Text;
    const separate = prev && (prev.parentElement !== span.parentElement || prev.dataset.line !== span.dataset.line || prev.dataset.run !== span.dataset.run);
    if (separate && !/\s$/.test(flat) && !/^\s/.test(text.data)) {
      const last = at[at.length - 1]!;
      flat += " ";
      at.push([last[0], last[1] + 1]);
    }
    const s = text.data;
    for (let i = 0; i < s.length; i++) at.push([text, i]);
    flat += s;
    prev = span;
  }
  const m = pattern.exec(flat);
  if (!m || !m[0].length) return null;
  const a = at[m.index]!;
  const b = at[m.index + m[0].length - 1]!;
  const r = document.createRange();
  r.setStart(a[0], a[1]);
  r.setEnd(b[0], Math.min(b[1] + 1, b[0].length));
  return r;
}
