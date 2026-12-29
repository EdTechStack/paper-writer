/**
 * Transparent text layer of a PDF page (issue §5.1): `reader_text_layer`
 * words become absolutely positioned spans in pt over the page (the layer is
 * scaled by `k` with one transform), so native selection, ⌘C and find work.
 * Every word keeps a trailing space (also at line ends), so `Range.toString()`
 * reads as running text; each span is stretched to its word's exact width.
 */
import { defaultMeasure, type Measure } from "~/features/preview/textLayer";
import { call, commands, type TextLayer } from "~/ipc/client";
import { registerTextLayer } from "~/lib/dragSelect";

export type Word = { text: string; x: number; y: number; w: number; h: number; line: number };

/** Words of a page with nullable floats resolved, in reading order. */
export function wordsOf(layer: TextLayer): Word[] {
  const out: Word[] = [];
  layer.lines.forEach((l, line) => {
    const y0 = l.y0 ?? 0;
    const y1 = l.y1 ?? y0 + 10;
    for (const w of l.words) {
      const x0 = w.x0 ?? 0;
      const x1 = w.x1 ?? x0;
      if (!w.text) continue;
      out.push({ text: w.text, x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(1, y1 - y0), line });
    }
  });
  return out;
}

/** Plain text of a page (prefix/suffix of new highlights). */
export function pageText(layer: TextLayer): string {
  return wordsOf(layer)
    .map((w) => w.text)
    .join(" ");
}

/** ~`n` characters before/after `text` on the page (anchoring context of a new highlight). */
export function contextOf(page: string, text: string, n = 32): { prefix: string; suffix: string } {
  const norm = (s: string) => s.replace(/\s+/g, " ").trim();
  const p = norm(page);
  const t = norm(text);
  const i = t ? p.indexOf(t) : -1;
  if (i < 0) return { prefix: "", suffix: "" };
  return { prefix: p.slice(Math.max(0, i - n), i), suffix: p.slice(i + t.length, i + t.length + n) };
}

/** Fill `el` with one span per word (replaces previous content). */
export function renderTextLayer(el: HTMLElement, layer: TextLayer, measure: Measure = defaultMeasure) {
  const frag = document.createDocumentFragment();
  const words = wordsOf(layer);
  for (const w of words) {
    const span = document.createElement("span");
    span.textContent = `${w.text} `;
    const size = w.h * 0.86;
    const st = span.style;
    st.left = `${w.x}px`;
    st.top = `${w.y}px`;
    st.height = `${w.h}px`;
    st.lineHeight = `${w.h}px`;
    st.fontSize = `${size}px`;
    const natural = measure(w.text, size);
    if (natural > 0 && w.w > 0) st.transform = `scaleX(${(w.w / natural).toFixed(4)})`;
    frag.append(span);
  }
  el.replaceChildren(frag);
  registerTextLayer(el, words);
}

// ── Cache (per PDF page; text never changes for a sha) ───────────────────────

const cache = new Map<string, Promise<TextLayer | null>>();
const MAX = 96;

export function loadTextLayer(projectId: string, sha: string, page: number): Promise<TextLayer | null> {
  const k = `${sha}:${page}`;
  let p = cache.get(k);
  if (!p) {
    p = call(commands.readerTextLayer(projectId, sha, page)).then((r) => {
      if (!r.ok) cache.delete(k);
      return r.ok ? r.data : null;
    });
    if (cache.size >= MAX) cache.delete(cache.keys().next().value!);
    cache.set(k, p);
  }
  return p;
}

export function clearTextLayerCacheForTests() {
  cache.clear();
}
