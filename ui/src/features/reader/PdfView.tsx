import { t } from "~/i18n";
/**
 * The PDF column (02A center, 03H pane): a native scroller with absolutely
 * positioned pages (only visible pages ± 2 are in the DOM; tiles for visible
 * pages, neighbours once scrolling settles; text layers for visible ± 1),
 * selection → glass selection pill, Area tool, ⌥-drag / Comment tool section
 * drafts, ⌘F match outlines and the floating pager pill (G = go to page).
 *
 * Scrolling touches no signal per frame except `visible`/`page` when they
 * change; margin notes follow through `state.emitScroll` (one transform).
 */
import { batch, createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, untrack } from "solid-js";
import { createPresence, toast } from "~/components";
import type { AnimationPlaybackControls } from "motion";
import { move, reducedMotion, setInstant } from "~/design/motion";
import { wheelZoomScale } from "~/design/zoom";
import {
  citationPages,
  citationText,
  citeTarget,
  loadCitationContext,
  normalizeQuote,
  projectTitle,
  rememberCopiedQuote,
  shortAuthorYear,
  type CopiedQuoteInput,
} from "~/features/research";
import { isTextTarget } from "~/shell/actions";
import type { HighlightColor, HighlightDto, ReaderDoc, TextLayer } from "~/ipc/client";
import { colorVar, highlightMeta, noteText, sectionAt } from "./format";
import {
  BASE_K,
  bounds,
  clientRectsToPdf,
  currentPage,
  dragRect,
  clampZoom,
  fitWidthZoom,
  MAX_ZOOM,
  MIN_ZOOM,
  readerFitZoom,
  layoutPages,
  nearestPage,
  pageColumn,
  rubberBetween,
  scrollTopFor,
  tileScale,
  toBox,
  visiblePages,
  withNeighbours,
  type Box,
  type Insets,
} from "./geometry";
import { PdfPage } from "./PdfPage";
import { markNavigation } from "./perf";
import { Pager, type PagerZoom } from "./Pager";
import { SelectionPill } from "./SelectionPill";
import { areaCopyKey, clampDrag, hitTestWord, selectionPageRange } from "./selection";
import type { ReaderState } from "./state";
import { lastColor, setLastColor, type PaperStore } from "./store";
import { contextOf, pageText, wordsOf, type Word } from "./textLayer";
import s from "./PdfView.module.css";

export type PdfViewProps = {
  store: PaperStore;
  doc: ReaderDoc;
  state: ReaderState;
  variant: "reader" | "pane";
  /** Zoom follows the column width (03H pane: the page fills the pane). */
  fit?: boolean;
  /** With `fit`: zoom relative to the fitted width (1 = page fills the pane; > 1 scrolls sideways). */
  fitScale?: number;
  /** With `fit`: commit a pinch as a new fit factor (the pane's `scale` signal). */
  onFitScale?: (factor: number) => void;
  /** With `fit`: factor range of the pane zoom (100–300 % of the fitted width). */
  fitScaleRange?: readonly [number, number];
  /** Zoom controls in the page pill (reader and 03H pane). */
  pagerZoom?: PagerZoom;
  /** 03H pane: look only — no new highlights, no pill; hovering a highlight shows its note. */
  readOnly?: boolean;
  initialPage?: number;
  initialY?: number;
  /** "Quote in Ch 3". */
  quoteLabel: string;
  /** `lastPage` is set when the quoted selection spans two pages. */
  onQuote: (h: HighlightDto, lastPage?: number) => void;
  /** Called once the first page is sharp (screen gates). */
  onReady?: () => void;
  /** Extra content inside the page column (03H margin badges). */
  pageOverlay?: (page: number) => unknown;
  /** Px the floating cards cover on each side of the column (reader: paper note / margin notes). */
  insets?: Insets;
  /** Open at fit-width (a fresh Reader visit; a kept zoom wins). */
  initialFit?: boolean;
};

type NewSelection = { page: number; lastPage: number; rects: Box[]; text: string };
type Pill = { kind: "new"; sel: NewSelection } | { kind: "existing"; id: string };

/** Left edge of the column inside the reader body (`[data-reader-body]`), for margin leaders. `width` only makes the caller re-run it on resize. */
function bodyOffset(el: HTMLElement | undefined, width: number): number {
  void width;
  const body = el?.closest("[data-reader-body]");
  if (!el || !body) return 0;
  return el.getBoundingClientRect().left - body.getBoundingClientRect().left;
}

const SIDE_PAD = 24;
const PANE_PAD = 25;

export function PdfView(props: PdfViewProps) {
  let scroller!: HTMLDivElement;
  let columnEl: HTMLDivElement | undefined;
  let contentEl: HTMLDivElement | undefined;
  const st = props.state;
  const [size, setSize] = createSignal({ w: 860, h: 800 });
  const [dpr, setDpr] = createSignal(typeof window !== "undefined" ? window.devicePixelRatio || 1 : 1);
  const [settled, setSettled] = createSignal(true);
  const [pill, setPill] = createSignal<Pill | null>(null);
  const [area, setArea] = createSignal<{ page: number; box: Box } | null>(null);
  const [hovered, setHovered] = createSignal<string | null>(null);
  const texts = new Map<number, TextLayer>();

  // C6: highlight ids that appeared since the last data load paint in; existing
  // ones (first open, reload, a page remounting when scrolled back) do not.
  let knownHighlights: Set<string> | undefined;
  const freshHighlights = createMemo(() => {
    const ids = new Set((props.store.highlights().data ?? []).map((h) => h.id));
    const fresh = new Set<string>();
    if (knownHighlights) for (const id of ids) if (!knownHighlights.has(id)) fresh.add(id);
    knownHighlights = ids;
    return fresh;
  });
  // Consume the set after the page refs ran, so a page mounting later (scroll
  // back) does not replay the paint for highlights that were already there.
  createEffect(on(() => props.store.highlights().data, () => {
    const fresh = freshHighlights();
    queueMicrotask(() => fresh.clear());
  }, { defer: true }));

  const pages = () => props.doc.pages;
  // Fit-width leaves the floating reader cards their space (02A/02E), so the
  // page is not tiny on first open; a pane's own `fit` has no insets.
  const fitBase = () =>
    props.fit ? fitWidthZoom(pages(), Math.max(200, size().w - PANE_PAD * 2)) : readerFitZoom(pages(), size().w, props.insets, PANE_PAD);
  const fitZoom = () => clampZoom(fitBase() * (props.fitScale ?? 1));
  createEffect(() => {
    if (props.fit) st.setZoom(fitZoom());
  });
  const k = createMemo(() => st.zoom() * BASE_K);
  const layout = createMemo(() => layoutPages(pages(), k(), props.fit ? 20 : undefined, props.fit ? 0 : undefined));
  // Floating cards (02A/02C) cover the sides: the page centres in the window and scrolls out from under them when wider.
  const column = createMemo(() => pageColumn(size().w, layout().maxWidth, props.insets ?? { left: 0, right: 0 }, SIDE_PAD));
  const contentWidth = () => column().contentWidth;
  const lefts = createMemo(() => layout().boxes.map((b) => column().left + Math.round((layout().maxWidth - b.width) / 2)));
  const scale = createMemo(() => tileScale(k(), dpr()));

  const rendered = createMemo(() => withNeighbours(st.visible(), pages().length, 2));
  const textPages = createMemo(() => new Set(withNeighbours(st.visible(), pages().length, 1)));
  const tilePages = createMemo(() => new Set(settled() ? withNeighbours(st.visible(), pages().length, 1) : st.visible()));

  createEffect(() =>
    st.setGeometry({
      boxes: layout().boxes,
      k: k(),
      lefts: lefts(),
      offsetLeft: bodyOffset(columnEl, size().w),
      width: size().w,
      viewport: size().h,
    }),
  );

  // ── Scroll → visible pages, current page, listeners ────────────────────────
  let anchor = { page: 0, yPt: 0 };
  let raf = 0;
  let settleTimer: ReturnType<typeof setTimeout> | undefined;
  let zoomTimer: ReturnType<typeof setTimeout> | undefined;
  const frame = () => {
    raf = 0;
    const top = scroller.scrollTop;
    const h = scroller.clientHeight;
    const boxes = layout().boxes;
    const page = currentPage(boxes, top, h);
    const b = boxes[page];
    if (b) anchor = { page, yPt: (top + h * 0.35 - b.top) / k() };
    batch(() => {
      st.setVisible(visiblePages(boxes, top, h));
      if (st.page() !== page) st.setPage(page);
    });
    st.emitScroll({ top, left: scroller.scrollLeft });
  };
  const onScroll = () => {
    if (!raf) raf = requestAnimationFrame(frame);
    if (settled()) setSettled(false);
    clearTimeout(settleTimer);
    settleTimer = setTimeout(() => setSettled(true), 180);
  };

  // Wheel / pinch zoom anchors the page point under the pointer; the toolbar and keyboard
  // keep the reading position (the line 35 % down stays put).
  /** How long after the last zoom event the sharp tiles are requested (zoom settle). */
  const ZOOM_SETTLE_MS = 150;
  let zoomAnchor: { page: number; xPt: number; yPt: number; clientX: number; clientY: number } | null = null;
  const anchorAtPointer = (clientX: number, clientY: number) => {
    const rect = scroller.getBoundingClientRect();
    const cx = scroller.scrollLeft + (clientX - rect.left);
    const cy = scroller.scrollTop + (clientY - rect.top);
    const page = nearestPage(layout().boxes, cy);
    const b = layout().boxes[page];
    if (!b) return;
    zoomAnchor = {
      page,
      xPt: (cx - (lefts()[page] ?? 0)) / k(),
      yPt: (cy - b.top) / k(),
      clientX,
      clientY,
    };
  };
  // Pager zoom (−, +, typed value) springs; see the `k` effect below.
  const pagerZoom = (): PagerZoom | undefined => {
    const z = props.pagerZoom;
    if (!z) return undefined;
    return {
      ...z,
      onOut: () => (st.springNextZoom(), z.onOut()),
      onIn: () => (st.springNextZoom(), z.onIn()),
      onSet: (p) => (st.springNextZoom(), z.onSet(p)),
    };
  };
  let zoomSpring: AnimationPlaybackControls | null = null;

  createEffect(
    on(
      k,
      (kNow, kBefore) => {
        const spring = st.takeZoomSpring();
        // Keep the old (scaled) tiles until the zoom gesture settles, then request sharp
        // tiles for the new scale — no tile storm while pinching. The same window tells the
        // margin cards to jump to their slots instead of springing on every pinch event.
        setSettled(false);
        st.setZooming(true);
        clearTimeout(settleTimer);
        clearTimeout(zoomTimer);
        settleTimer = setTimeout(() => setSettled(true), ZOOM_SETTLE_MS);
        zoomTimer = setTimeout(() => st.setZooming(false), ZOOM_SETTLE_MS);
        const a = zoomAnchor;
        zoomAnchor = null;
        if (a) {
          const b = layout().boxes[a.page];
          if (!b) return;
          const rect = scroller.getBoundingClientRect();
          scroller.scrollTop = b.top + a.yPt * k() - (a.clientY - rect.top);
          scroller.scrollLeft = (lefts()[a.page] ?? 0) + a.xPt * k() - (a.clientX - rect.left);
          frame();
          return;
        }
        const b = layout().boxes[anchor.page];
        if (!b) return;
        scroller.scrollTop = b.top + anchor.yPt * k() - scroller.clientHeight * 0.35;
        scroller.scrollLeft = (contentWidth() - scroller.clientWidth) / 2;
        frame();
        // A zoom from a control springs (with a small bounce) from the old size
        // about the anchor: the layout already has the new size, the content
        // layer starts scaled back to the old one (one GPU transform).
        if (spring && kBefore && contentEl && !reducedMotion()) {
          zoomSpring?.stop();
          contentEl.style.transformOrigin = `${scroller.scrollLeft + scroller.clientWidth / 2}px ${scroller.scrollTop + scroller.clientHeight * 0.35}px`;
          // One animation with explicit from → to: a separate instant jump was
          // not seen as the start after the first spring (later clicks stood still).
          zoomSpring = move(contentEl, { scale: [kBefore / kNow, 1] }, "bouncy");
        }
      },
      { defer: true },
    ),
  );

  /**
   * Pinch (owner review 5 #3): while the fingers move, only the existing
   * bitmaps get one GPU transform about the finger point; the layout, the page
   * boxes and the tile requests stay put. On release the zoom is committed once
   * (old tiles stay sharp-scaled until the tiles of the new scale are decoded).
   * Before, every `gesturechange` re-laid out the pages and requested a full
   * tile grid at the new scale — a PDFium request storm that read as a freeze.
   */
  type Pinch = { kind: "gesture" | "wheel"; start: number; raw: number; point: { x: number; y: number } };
  let pinch: Pinch | null = null;
  let pinchFrame = 0;
  let wheelEnd: ReturnType<typeof setTimeout> | undefined;

  const pinchBounds = (): readonly [number, number] => {
    if (!props.fit) return [MIN_ZOOM, MAX_ZOOM];
    // Fit factors of the pane (100–300 %), intersected with the absolute zoom clamp
    // the ink layout uses, so the release never snaps to a different size.
    const [lo, hi] = props.fitScaleRange ?? [1, 3];
    const base = fitBase();
    return [Math.max(MIN_ZOOM, base * lo), Math.min(MAX_ZOOM, base * hi)];
  };

  const pointIn = (e: { clientX: number; clientY: number }) => {
    const r = scroller.getBoundingClientRect();
    return { x: scroller.scrollLeft + e.clientX - r.left, y: scroller.scrollTop + e.clientY - r.top };
  };

  const paintPinch = () => {
    pinchFrame = 0;
    if (!pinch) return;
    const [lo, hi] = pinchBounds();
    st.setPinch({ ratio: rubberBetween(pinch.raw, lo, hi) / st.zoom(), x: pinch.point.x, y: pinch.point.y });
  };

  function beginPinch(kind: Pinch["kind"], e: { clientX: number; clientY: number }): Pinch {
    clearTimeout(wheelEnd);
    // A pinch takes over the content transform from a running zoom spring.
    zoomSpring?.stop();
    zoomSpring = null;
    pinch = { kind, start: st.zoom(), raw: st.zoom(), point: pointIn(e) };
    return pinch;
  }

  const pinchTo = (raw: number, point: { x: number; y: number }) => {
    if (!pinch) return;
    const [lo, hi] = pinchBounds();
    pinch.raw = Math.min(hi * 2, Math.max(lo / 2, raw));
    pinch.point = point;
    if (!pinchFrame) pinchFrame = requestAnimationFrame(paintPinch);
  };

  const endPinch = () => {
    if (!pinch) return;
    const p = pinch;
    const [lo, hi] = pinchBounds();
    const settled = Math.min(hi, Math.max(lo, rubberBetween(p.raw, lo, hi)));
    pinch = null;
    if (pinchFrame) cancelAnimationFrame(pinchFrame);
    pinchFrame = 0;
    st.setPinch(null);
    if (Math.abs(settled - st.zoom()) < 1e-4) return;
    const rect = scroller.getBoundingClientRect();
    anchorAtPointer(p.point.x - scroller.scrollLeft + rect.left, p.point.y - scroller.scrollTop + rect.top);
    if (props.fit) {
      const base = fitBase();
      props.onFitScale?.(base > 0 ? settled / base : 1);
    } else {
      st.setZoom(settled);
    }
  };

  // The transform is one style write on the content layer (all pages and text layers together).
  createEffect(() => {
    const p = st.pinch();
    if (!contentEl) return;
    // Promote the layer while pinching, so the frames only rescale the existing
    // bitmap on the compositor instead of re-rastering every page at each step.
    contentEl.style.willChange = p ? "transform" : "";
    contentEl.style.transformOrigin = p ? `${p.x}px ${p.y}px` : "";
    contentEl.style.transform = p ? `scale(${p.ratio})` : "";
  });

  const goTo = (page: number, yPt?: number) => {
    const p = Math.max(0, Math.min(page, pages().length - 1));
    markNavigation(p);
    const boxes = layout().boxes;
    scroller.scrollTop = yPt === undefined ? scrollTopFor(boxes, p, k(), 0, props.fit ? 0 : undefined) : scrollTopFor(boxes, p, k(), yPt, scroller.clientHeight * 0.3);
    frame();
  };
  st.setGoTo(goTo);

  onMount(() => {
    const ro = new ResizeObserver(() => {
      setSize({ w: scroller.clientWidth, h: scroller.clientHeight });
      setDpr(window.devicePixelRatio || 1);
    });
    ro.observe(scroller);
    setSize({ w: scroller.clientWidth || 860, h: scroller.clientHeight || 800 });
    // Fit the zoom before the first scroll, so the start page is not re-anchored after a zoom jump.
    if (props.fit || props.initialFit) st.setZoom(fitZoom());
    scroller.scrollLeft = (contentWidth() - scroller.clientWidth) / 2;
    const start = () => goTo(props.initialPage ?? props.doc.last_page, props.initialY);
    if (props.fit || props.initialFit) queueMicrotask(start);
    else start();

    // Trackpad pinch (gesture events and/or ⌃/⌘-wheel) zooms with the GPU transform; one commit on release.
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      if (pinch?.kind === "gesture") return;
      const wheel = pinch ?? beginPinch("wheel", e);
      pinchTo(wheel.raw * wheelZoomScale(e.deltaY, e.deltaMode, 0.0025), pointIn(e));
      clearTimeout(wheelEnd);
      wheelEnd = setTimeout(endPinch, ZOOM_SETTLE_MS);
    };
    const onGestureStart = (e: Event) => {
      // Always swallow the native pinch: the webview must never magnify the whole UI.
      e.preventDefault();
      if (pinch?.kind === "wheel") endPinch();
      beginPinch("gesture", e as MouseEvent);
    };
    const onGestureChange = (e: Event) => {
      if (!pinch || pinch.kind !== "gesture") return;
      e.preventDefault();
      const g = e as Event & { scale?: number; clientX?: number; clientY?: number };
      const rect = scroller.getBoundingClientRect();
      const x = g.clientX ?? rect.left + scroller.clientWidth / 2;
      const y = g.clientY ?? rect.top + scroller.clientHeight / 2;
      pinchTo(pinch.start * (g.scale ?? 1), pointIn({ clientX: x, clientY: y }));
    };
    const onGestureEnd = (e: Event) => {
      if (!pinch || pinch.kind !== "gesture") return;
      e.preventDefault();
      endPinch();
    };
    scroller.addEventListener("wheel", onWheel, { passive: false });
    scroller.addEventListener("gesturestart", onGestureStart);
    scroller.addEventListener("gesturechange", onGestureChange);
    scroller.addEventListener("gestureend", onGestureEnd);
    onCleanup(() => {
      ro.disconnect();
      cancelAnimationFrame(raf);
      cancelAnimationFrame(pinchFrame);
      clearTimeout(settleTimer);
      clearTimeout(zoomTimer);
      clearTimeout(wheelEnd);
      st.setPinch(null);
      scroller.removeEventListener("wheel", onWheel);
      scroller.removeEventListener("gesturestart", onGestureStart);
      scroller.removeEventListener("gesturechange", onGestureChange);
      scroller.removeEventListener("gestureend", onGestureEnd);
    });
  });

  // ── Pointer: selection, highlight hit-test, Area tool ──────────────────────
  let down: { x: number; y: number; page: number | null; alt: boolean } | null = null;

  const pageAt = (x: number, y: number): { page: number; el: HTMLElement } | null => {
    const el = document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-page]");
    return el ? { page: Number(el.dataset.page), el } : null;
  };
  const toPt = (el: HTMLElement, x: number, y: number) => {
    const r = el.getBoundingClientRect();
    return { x: (x - r.left) / k(), y: (y - r.top) / k() };
  };
  const highlightAt = (x: number, y: number): string | null => {
    const els = document.elementsFromPoint?.(x, y) ?? [];
    for (const el of els) {
      const id = (el as HTMLElement).dataset?.highlight;
      if (id) return id;
    }
    return null;
  };

  /** Text-layer caret under a point (⌥-drag builds its own selection: WebKit starts none while ⌥ is held). */
  const caretAt = (x: number, y: number): { node: Node; offset: number } | null => {
    const r = document.caretRangeFromPoint?.(x, y);
    const el = r && (r.startContainer.nodeType === 1 ? (r.startContainer as Element) : r.startContainer.parentElement);
    return r && el?.closest("[data-text-layer]") && scroller.contains(el) ? { node: r.startContainer, offset: r.startOffset } : null;
  };
  let altAnchor: { node: Node; offset: number } | null = null;

  // Our own drag selection (owner review 4b #5): the pointer maps to the nearest text
  // position in reading order, so whitespace below a line never makes the endpoint jump above.
  type TextPos = { page: number; index: number; offset: number; node: Node };
  let dragAnchor: (TextPos & { clientY: number }) | null = null;

  const wordsOn = (page: number): Word[] => {
    const layer = texts.get(page);
    return layer ? wordsOf(layer) : [];
  };
  const spanText = (page: number, index: number): Node | null => {
    const el = scroller.querySelector<HTMLElement>(`[data-page="${page}"] [data-text-layer]`);
    const span = el?.children[index] as HTMLElement | undefined;
    return span?.firstChild ?? null;
  };
  const textPosOn = (page: number, x: number, y: number): TextPos | null => {
    const el = scroller.querySelector<HTMLElement>(`[data-page="${page}"]`);
    const words = wordsOn(page);
    if (!el || !words.length) return null;
    const p = toPt(el, x, y);
    const hit = hitTestWord(words, p.x, p.y);
    if (!hit) return null;
    const node = spanText(page, hit.index);
    if (!node) return null;
    return { page, index: hit.index, offset: Math.min(hit.offset, node.textContent?.length ?? hit.offset), node };
  };
  /** Page under the pointer, else the nearest text page above/below it (gaps between pages). */
  const textPageAt = (x: number, y: number, fallback: number): number | null => {
    const hit = pageAt(x, y);
    if (hit && texts.has(hit.page)) return hit.page;
    const rect = scroller.getBoundingClientRect();
    const cy = scroller.scrollTop + (y - rect.top);
    const boxes = layout().boxes;
    let best: number | null = null;
    let bestD = Infinity;
    for (const b of boxes) {
      if (!texts.has(b.page)) continue;
      const d = cy < b.top ? b.top - cy : cy > b.top + b.height ? cy - (b.top + b.height) : 0;
      if (d < bestD) {
        bestD = d;
        best = b.page;
      }
    }
    return best ?? (texts.has(fallback) ? fallback : null);
  };
  const textPosAt = (x: number, y: number, fallback: number): TextPos | null => {
    const page = textPageAt(x, y, fallback);
    return page === null ? null : textPosOn(page, x, y);
  };

  const onPointerDown = (e: PointerEvent) => {
    if (e.button !== 0) return;
    const hit = pageAt(e.clientX, e.clientY);
    down = { x: e.clientX, y: e.clientY, page: hit?.page ?? null, alt: e.altKey };
    altAnchor = null;
    dragAnchor = null;
    if (props.readOnly) return;
    if (!e.altKey && st.tool() !== "area" && hit) {
      const pos = textPosOn(hit.page, e.clientX, e.clientY);
      if (pos) dragAnchor = { ...pos, clientY: e.clientY };
    }
    if (e.altKey && st.tool() !== "area" && hit) {
      altAnchor = caretAt(e.clientX, e.clientY);
      if (altAnchor) {
        e.preventDefault();
        window.getSelection()?.collapse(altAnchor.node, altAnchor.offset);
      }
    }
    if (st.tool() === "area" && hit) {
      e.preventDefault();
      scroller.setPointerCapture?.(e.pointerId);
      const p = toPt(hit.el, e.clientX, e.clientY);
      const b = layout().boxes[hit.page]!;
      setArea({ page: hit.page, box: dragRect(p, p, b.w, b.h) });
    }
  };

  const onPointerMove = (e: PointerEvent) => {
    const a = area();
    if (a && down) {
      const el = scroller.querySelector<HTMLElement>(`[data-page="${a.page}"]`);
      if (!el) return;
      const b = layout().boxes[a.page]!;
      setArea({ page: a.page, box: dragRect(toPt(el, down.x, down.y), toPt(el, e.clientX, e.clientY), b.w, b.h) });
      return;
    }
    if (altAnchor && down) {
      const to = caretAt(e.clientX, e.clientY);
      if (to) window.getSelection()?.setBaseAndExtent(altAnchor.node, altAnchor.offset, to.node, to.offset);
      return;
    }
    if (dragAnchor && down && e.buttons === 1) {
      const to = textPosAt(e.clientX, e.clientY, dragAnchor.page);
      if (to) {
        const draggingDown = e.clientY >= dragAnchor.clientY;
        const cmp = to.page - dragAnchor.page || to.index - dragAnchor.index;
        // Moving down never ends above the anchor (and vice versa); keep the last valid
        // selection instead of letting WebKit snap to an earlier line.
        if ((draggingDown && cmp < 0) || (!draggingDown && cmp > 0)) {
          e.preventDefault();
          return;
        }
        const index = to.page === dragAnchor.page ? clampDrag(dragAnchor.index, to.index, draggingDown) : to.index;
        const node = index === to.index ? to.node : spanText(dragAnchor.page, index);
        if (node) {
          const offset = index === to.index ? to.offset : dragAnchor.offset;
          window.getSelection()?.setBaseAndExtent(dragAnchor.node, dragAnchor.offset, node, offset);
          e.preventDefault();
        }
        return;
      }
    }
    if (e.buttons === 0) setHovered(highlightAt(e.clientX, e.clientY));
  };

  const onPointerUp = (e: PointerEvent) => {
    const start = down;
    down = null;
    altAnchor = null;
    dragAnchor = null;
    const a = area();
    if (a) {
      setArea(null);
      if (a.box.x1 - a.box.x0 > 4 && a.box.y1 - a.box.y0 > 4) void createArea(a.page, a.box);
      return;
    }
    if (!start || props.readOnly) return;
    const moved = Math.hypot(e.clientX - start.x, e.clientY - start.y);
    const sel = window.getSelection();
    if (sel && !sel.isCollapsed && sel.rangeCount && moved >= 2) {
      const ns = readSelection(sel.getRangeAt(0));
      if (!ns) return;
      if (st.tool() === "comment" || start.alt || e.altKey) {
        sel.removeAllRanges();
        openSectionDraft(ns);
      } else {
        st.setSelected(null);
        setPill({ kind: "new", sel: ns });
      }
      return;
    }
    if (moved < 4) {
      const id = highlightAt(e.clientX, e.clientY);
      st.setSelected(id);
      setPill(id ? { kind: "existing", id } : null);
    }
  };

  /** Remember the copied selection (clean text on the clipboard; source in memory). */
  function rememberSelection(ns: NewSelection) {
    const detail = props.store.detail().data;
    const layer = texts.get(ns.page);
    const ctx = layer ? contextOf(pageText(layer), ns.text) : { prefix: "", suffix: "" };
    const b = bounds(ns.rects);
    return rememberCopiedQuote({
      projectId: props.store.projectId,
      citekey: props.doc.citekey,
      text: ns.text,
      clipboard: ns.text,
      page: ns.page,
      lastPage: ns.lastPage,
      rects: ns.rects,
      section: b ? sectionAt(props.doc.sections, ns.page, b.y0) : null,
      prefix: ctx.prefix,
      suffix: ctx.suffix,
      color: lastColor(),
      highlightId: null,
      area: false,
      paperTitle: detail?.row.title ?? props.doc.citekey,
      paperShort: detail ? shortAuthorYear(detail.authors, detail.row.authors_short, detail.row.year) : props.doc.citekey,
      sourceProjectTitle: projectTitle(props.store.projectId),
    });
  }

  /** Prepared citation of the selected area highlight (made when it is selected). */
  type PreparedArea = { id: string; clipboard: string; input: CopiedQuoteInput };
  let preparedArea: PreparedArea | null = null;
  let areaSeq = 0;

  async function prepareAreaCopy(h: HighlightDto): Promise<PreparedArea | null> {
    const detail = props.store.detail().data;
    const target = await citeTarget(props.store.projectId);
    const context = target ? await loadCitationContext(props.store.projectId, target.path) : null;
    if (!context) return null;
    const pages = await citationPages(props.store.projectId, h.citekey, h.page);
    const text = citationText({ context, keys: [h.citekey], pages, quote: null });
    return {
      id: h.id,
      clipboard: text,
      input: {
        projectId: props.store.projectId,
        citekey: props.doc.citekey,
        text: "",
        clipboard: text,
        page: h.page,
        lastPage: h.page,
        rects: h.rects,
        section: h.section,
        prefix: "",
        suffix: "",
        color: h.color,
        highlightId: h.id,
        area: true,
        paperTitle: detail?.row.title ?? props.doc.citekey,
        paperShort: detail ? shortAuthorYear(detail.authors, detail.row.authors_short, detail.row.year) : props.doc.citekey,
        sourceProjectTitle: projectTitle(props.store.projectId),
      },
    };
  }

  function copyFailed() {
    toast.show({ title: t("research.quote.copyFailed"), tone: "error" });
  }

  /** Write the citation at once (inside the key gesture); remember the source only on success. */
  function copyAreaHighlight(h: HighlightDto) {
    const p = preparedArea;
    if (!p || p.id !== h.id) {
      copyFailed();
      return;
    }
    try {
      const write = navigator.clipboard?.writeText(p.clipboard);
      if (!write) {
        copyFailed();
        return;
      }
      void Promise.resolve(write).then(
        () => rememberCopiedQuote(p.input),
        () => copyFailed(),
      );
    } catch {
      copyFailed();
    }
  }

  /** The selection's rects on its first page, in pt; `lastPage` remembers a two-page range. */
  function readSelection(range: Range): NewSelection | null {
    const rangePages = selectionPageRange(range);
    const startEl = (range.startContainer.nodeType === 1 ? range.startContainer : range.startContainer.parentElement) as Element | null;
    const pageEl = startEl?.closest<HTMLElement>("[data-page]");
    if (!pageEl || !rangePages) return null;
    const { page, lastPage } = rangePages;
    const layerEl = pageEl.querySelector("[data-text-layer]");
    const origin = pageEl.getBoundingClientRect();
    const spans = layerEl ? [...layerEl.children] : [];
    const rects: DOMRect[] = [];
    for (const span of spans) {
      const t = span.firstChild;
      if (!t || !range.intersectsNode(t)) continue;
      const sub = document.createRange();
      sub.selectNodeContents(t);
      if (range.compareBoundaryPoints(Range.START_TO_START, sub) > 0) sub.setStart(range.startContainer, range.startOffset);
      if (range.compareBoundaryPoints(Range.END_TO_END, sub) < 0) sub.setEnd(range.endContainer, range.endOffset);
      // Drop the word's trailing space so the highlight ends at the glyphs.
      const str = t.textContent ?? "";
      if (sub.endContainer === t) while (sub.endOffset > sub.startOffset && /\s/.test(str[sub.endOffset - 1]!)) sub.setEnd(t, sub.endOffset - 1);
      if (sub.collapsed) continue;
      rects.push(sub.getBoundingClientRect());
    }
    const pdfRects = clientRectsToPdf(
      rects.map((r) => ({ left: r.left, top: r.top, right: r.right, bottom: r.bottom })),
      { left: origin.left, top: origin.top },
      k(),
    );
    const text = normalizeQuote(range.toString());
    if (!pdfRects.length || !text) return null;
    return { page, lastPage, rects: pdfRects, text };
  }

  function openSectionDraft(ns: NewSelection) {
    const b = bounds(ns.rects)!;
    st.setDraft({ page: ns.page, rects: ns.rects, text: ns.text, section: sectionAt(props.doc.sections, ns.page, b.y0) });
    setPill(null);
  }

  // ── Actions ────────────────────────────────────────────────────────────────
  async function createFrom(ns: NewSelection, color: HighlightColor): Promise<HighlightDto | null> {
    window.getSelection()?.removeAllRanges();
    setPill(null);
    const b = bounds(ns.rects)!;
    const layer = texts.get(ns.page);
    const ctx = layer ? contextOf(pageText(layer), ns.text) : { prefix: "", suffix: "" };
    return props.store.createHighlight({
      page: ns.page,
      color,
      kind: "text",
      text: ns.text,
      rects: ns.rects,
      prefix: ctx.prefix,
      suffix: ctx.suffix,
      section: sectionAt(props.doc.sections, ns.page, b.y0),
      note: null,
    });
  }

  async function createArea(page: number, box: Box) {
    const h = await props.store.createHighlight({
      page,
      color: lastColor(),
      kind: "area",
      text: "",
      rects: [box],
      prefix: "",
      suffix: "",
      section: sectionAt(props.doc.sections, page, box.y0),
      note: null,
    });
    if (h) st.setSelected(h.id);
  }

  const pillHighlight = () => {
    const p = pill();
    return p?.kind === "existing" ? (props.store.highlights().data ?? []).find((h) => h.id === p.id) ?? null : null;
  };

  const act = {
    color: async (c: HighlightColor) => {
      const p = pill();
      setLastColor(c);
      if (p?.kind === "new") await createFrom(p.sel, c);
      else if (p?.kind === "existing") void props.store.updateHighlight(p.id, { color: c });
    },
    note: async () => {
      const p = pill();
      if (p?.kind === "new") {
        const h = await createFrom(p.sel, lastColor());
        if (h) batch(() => (st.setSelected(h.id), st.setEditing(h.id)));
      } else if (p?.kind === "existing") {
        st.setEditing(p.id);
        setPill(null);
      }
    },
    quote: async () => {
      const p = pill();
      if (p?.kind === "new") {
        const h = await createFrom(p.sel, lastColor());
        if (h) props.onQuote(h, p.sel.lastPage);
      } else if (p?.kind === "existing") {
        const h = pillHighlight();
        setPill(null);
        if (h) props.onQuote(h);
      }
    },
    remove: () => {
      const p = pill();
      if (p?.kind !== "existing") return;
      setPill(null);
      st.setSelected(null);
      void props.store.deleteHighlight(p.id);
    },
  };

  // Selection disappears (click elsewhere, typing) → hide the "new" pill.
  onMount(() => {
    const onSel = () => {
      const p = untrack(pill);
      if (p?.kind === "new" && window.getSelection()?.isCollapsed) setPill(null);
    };
    document.addEventListener("selectionchange", onSel);
    onCleanup(() => document.removeEventListener("selectionchange", onSel));
  });
  // ⌘C in the paper: clean plain text on the clipboard and the source in memory.
  onMount(() => {
    const onCopy = (e: ClipboardEvent) => {
      const sel = window.getSelection();
      if (!sel || sel.isCollapsed || !sel.rangeCount) return;
      const range = sel.getRangeAt(0);
      if (!scroller.contains(range.commonAncestorContainer)) return;
      const ns = readSelection(range);
      if (!ns) return;
      e.preventDefault();
      e.clipboardData?.setData("text/plain", ns.text);
      rememberSelection(ns);
    };
    document.addEventListener("copy", onCopy);
    onCleanup(() => document.removeEventListener("copy", onCopy));
  });

  // ⌘C on a selected area highlight copies its citation only.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!areaCopyKey(e)) return;
      const p = pill();
      if (p?.kind !== "existing") return;
      const sel = window.getSelection();
      if (sel && !sel.isCollapsed) return;
      const h = (props.store.highlights().data ?? []).find((x) => x.id === p.id);
      if (!h || h.kind !== "area") return;
      e.preventDefault();
      copyAreaHighlight(h);
    };
    window.addEventListener("keydown", onKey, true);
    onCleanup(() => window.removeEventListener("keydown", onKey, true));
  });

  // Area highlights get their citation when selected, so ⌘C writes the clipboard at once.
  createEffect(() => {
    const id = st.selected();
    const list = props.store.highlights().data ?? [];
    const h = id ? list.find((x) => x.id === id) : null;
    const seq = ++areaSeq;
    preparedArea = null;
    if (!h || h.kind !== "area") return;
    void prepareAreaCopy(h).then((p) => {
      if (seq !== areaSeq) return;
      if (p && p.id === h.id) preparedArea = p;
    });
  });

  // Selecting a card in the margin shows its pill too.
  createEffect(
    on(st.selected, (id) => {
      const p = untrack(pill);
      if (!id) {
        if (p?.kind === "existing") setPill(null);
      } else if (p?.kind !== "existing" || p.id !== id) setPill({ kind: "existing", id });
    }),
  );

  // Shortcuts while the pill shows: 1–4 colors, N note, Q quote, ⌫ delete, Esc.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      const p = pill();
      if (!p || e.metaKey || e.ctrlKey || e.altKey || isTextTarget(e.target)) return;
      const colors: HighlightColor[] = ["yellow", "green", "blue", "pink"];
      const n = Number(e.key);
      if (n >= 1 && n <= 4) void act.color(colors[n - 1]!);
      else if (e.key === "n" || e.key === "N") void act.note();
      else if (e.key === "q" || e.key === "Q") void act.quote();
      else if ((e.key === "Backspace" || e.key === "Delete") && p.kind === "existing") act.remove();
      else if (e.key === "Escape") {
        setPill(null);
        st.setSelected(null);
        window.getSelection()?.removeAllRanges();
      } else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    onCleanup(() => window.removeEventListener("keydown", onKey, true));
  });

  /** 03H: the hovered highlight's note, under the highlight (content px). */
  const hoverNote = createMemo(() => {
    const id = props.readOnly ? hovered() : null;
    const h = id ? (props.store.highlights().data ?? []).find((x) => x.id === id) : null;
    const text = h ? noteText(h.note, h.note_cites) : null;
    if (!h || (!text && !h.note_cites.length)) return null;
    const box = layout().boxes[h.page];
    const b = bounds(h.rects.map(toBox));
    if (!box || !b) return null;
    const left = lefts()[h.page] ?? 0;
    const width = Math.min(300, Math.max(200, contentWidth() - 32));
    const x = Math.max(8, Math.min(left + b.x0 * k(), contentWidth() - width - 8));
    return { h, text, x, y: box.top + b.y1 * k() + 6, width };
  });

  /** Pill anchor in content px: centre of the selection's top edge. */
  const pillAt = createMemo(() => {
    const p = pill();
    let page: number;
    let rects: Box[];
    if (!p) return null;
    if (p.kind === "new") {
      page = p.sel.page;
      rects = p.sel.rects;
    } else {
      const h = pillHighlight();
      if (!h) return null;
      page = h.page;
      rects = h.rects.map(toBox);
    }
    const box = layout().boxes[page];
    const b = bounds(rects);
    if (!box || !b) return null;
    const left = lefts()[page] ?? 0;
    const x = left + ((b.x0 + b.x1) / 2) * k();
    const top = box.top + b.y0 * k();
    const below = top - 52 < scroller.scrollTop;
    return { x, y: below ? box.top + b.y1 * k() + 10 : top - 46, origin: below ? "top" : "bottom" };
  });

  // B6: the selection pill rises y 12 → 0 and fades; closing plays it back.
  // Keep the last anchors while it leaves, so the exit is in place.
  const [lastPill, setLastPill] = createSignal<Pill | null>(null);
  const [lastAt, setLastAt] = createSignal<{ x: number; y: number; origin: string } | null>(null);
  createEffect(() => {
    const p = pill();
    if (p) setLastPill(p);
    const a = pillAt();
    if (a) setLastAt(a);
  });
  const pillPresence = createPresence(() => pillAt() !== null, {
    enter: (el) => {
      setInstant(el, { y: 12, opacity: 0 });
      return move(el, { y: 0, opacity: 1 }, "default");
    },
    exit: (el) => move(el, { y: 12, opacity: 0 }, "default"),
  });
  const shownPillAt = () => (pillPresence.mounted() && lastPill() ? lastAt() : null);

  const hits = (page: number) => st.find().hits.filter((h) => h.page === page);
  const activeHit = () => st.find().hits[st.find().active] ?? null;
  createEffect(
    on(activeHit, (h) => {
      if (h) {
        const b = bounds(h.rects);
        goTo(h.page, b?.y0 ?? 0);
      }
    }),
  );

  const highlightsOf = (page: number) => (props.store.highlights().data ?? []).filter((h) => h.page === page);
  let readyFired = false;

  return (
    <div ref={columnEl} class={s.column} classList={{ [s.pane!]: props.variant === "pane" }}>
      <div
        ref={scroller}
        class={s.scroller}
        tabIndex={0}
        aria-label={t("research.paperPages")}
        classList={{ [s.areaTool!]: st.tool() === "area", [s.hovering!]: !!hovered() }}
        onScroll={onScroll}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
      >
        <div ref={contentEl} class={s.content} style={{ width: `${contentWidth()}px`, height: `${layout().height}px` }}>
          <For each={rendered()}>
            {(page) => (
              <>
                <PdfPage
                  projectId={props.doc.project_id}
                  sha={props.doc.sha}
                  box={layout().boxes[page]!}
                  left={lefts()[page] ?? 0}
                  k={k()}
                  scale={tilePages().has(page) ? scale() : null}
                  text={textPages().has(page) && st.tool() !== "area"}
                  highlights={highlightsOf(page)}
                  fresh={freshHighlights()}
                  selected={st.selected() ?? hovered()}
                  hits={hits(page)}
                  activeHit={activeHit()}
                  draft={st.draft()?.page === page ? bounds(st.draft()!.rects) : null}
                  area={area()?.page === page ? area()!.box : null}
                  textLeft={st.textRight()[page]?.left ?? null}
                  onTextLayer={(p, l) => {
                    texts.set(p, l);
                    const ws = wordsOf(l);
                    if (ws.length) {
                      const edges = { left: Math.min(...ws.map((w) => w.x)), right: Math.max(...ws.map((w) => w.x + w.w)) };
                      st.setTextRight((m) => ({ ...m, [p]: edges }));
                    }
                    if (!readyFired && p === st.page()) {
                      readyFired = true;
                      props.onReady?.();
                    }
                  }}
                />
                {props.pageOverlay?.(page) as never}
              </>
            )}
          </For>
          <Show when={hoverNote()}>
            {(n) => (
              <div class={s.hoverNote} style={{ left: `${n().x}px`, top: `${n().y}px`, width: `${n().width}px` }} role="tooltip">
                <span class={s.hoverNoteBar} style={{ background: colorVar(n().h.color) }} />
                <span class={s.hoverNoteBody}>
                  <span class={s.hoverNoteMeta}>{highlightMeta(n().h)}</span>
                  <Show when={n().text}>{(t) => <span class={s.hoverNoteText}>{t()}</span>}</Show>
                  <Show when={n().h.note_cites[0]}>{(c) => <span class={s.hoverNoteCite}>@{c()}</span>}</Show>
                </span>
              </div>
            )}
          </Show>
          <Show when={shownPillAt()}>
            {(at) => (
              <SelectionPill
                ref={pillPresence.ref}
                x={at().x}
                y={at().y}
                origin={at().origin as "top" | "bottom"}
                mode={lastPill()!.kind}
                color={pillHighlight()?.color ?? null}
                quoteLabel={props.quoteLabel}
                onColor={(c) => void act.color(c)}
                onNote={() => void act.note()}
                onQuote={() => void act.quote()}
                onDelete={act.remove}
              />
            )}
          </Show>
        </div>
      </div>
      <Pager variant={props.variant} page={st.page()} count={pages().length} onGo={(p) => goTo(p)} zoom={pagerZoom()} />
    </div>
  );
}
