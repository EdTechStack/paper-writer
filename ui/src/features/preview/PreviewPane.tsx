/**
 * Live preview (Issue 2 §3, 2b §B1/§B5): Manuscript right pane (03A/03E/03G),
 * the stand-alone preview window with zoom (03C) and the 04A Document Settings
 * spread. Pages are compiled SVGs (`twpreview://`) decoded off-screen and
 * swapped atomically, with a transparent selectable text layer on the visible
 * pages; the list is virtualized; scroll position is anchored to the document
 * (page + pt) so recompiles, zoom and resizes never make it jump.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, type JSX } from "solid-js";
import type { AnimationPlaybackControls } from "motion";
import { IconButton, Spinner } from "~/components";
import { cx } from "~/components/lib/overlay";
import { fadeTo, move, reducedMotion, setInstant } from "~/design/motion";
import { wheelZoomScale } from "~/design/zoom";
import { t } from "~/i18n";
import { attachDragSelect } from "~/lib/dragSelect";
import { matchCommand, SHORTCUTS } from "~/shell/shortcuts";
import { startInstall } from "~/features/onboarding/install";
import { call, commands, type Jump, type PageTextDto } from "~/ipc/client";
import { relativeTime } from "~/features/projects/format";
import { useScreenReady } from "~/shell/screens";

const previewLabel = () => {
  const key = SHORTCUTS["view.preview-window"];
  return key ? t("preview.openWindow", { previewWindow: key }) : t("preview.openWindowPlain");
};
import { now } from "~/shell/stores";
import { cursorSync, editorNav, perfProbe, setPreviewNav, type PreviewNav } from "~/features/write/seams";
import { previewUrl, writeSession } from "~/features/write/session";
import { isLatexFile } from "~/features/write/model";
import { GAP_PAGE, type PreviewPaneProps } from "./api";
import { takeHint, PREVIEW_SELECT_HINT } from "./hints";
import { PointerArrow, PopOut, StaleClock } from "./icons";
import {
  A4,
  anchorAt,
  anchoredScroll,
  BASE_SCALE,
  boxOf,
  clamp,
  clampZoom,
  computeLayout,
  currentBox,
  fitWidthScale,
  positionOf,
  revealTarget,
  rowWindow,
  rubberZoom,
  visiblePages,
  ZOOM_MAX,
  ZOOM_MIN,
  zoomPercent,
  zoomStep,
  type Anchor,
  type Layout,
  type PageDims,
  type SyncBox,
  dimsOf,
  toSyncBox,
} from "./layout";
import { PageFrame } from "./PageFrame";
import { PagePill } from "./PagePill";
import { openExternal } from "./platform";
import { openPreviewWindow } from "~/features/write/previewWindow";
import { DecodeQueue, ImageCache } from "./swap";
import { findTextRange, loadPageText, selectedText } from "./textLayer";
import s from "./PreviewPane.module.css";

type Variant = PreviewPaneProps["variant"];

/** Canvas metrics per variant (Paper 03A pane, 03C tab, 04A spread). */
const METRICS: Record<Variant, { columns: 1 | 2; gap: number; padTop: number; padBottom: number; padX: number; centerY: boolean }> = {
  // 548 px page in a 630 px pane, directly under the 42 px header; room for the pill below the last page.
  pane: { columns: 1, gap: 16, padTop: 0, padBottom: 60, padX: 41, centerY: false },
  // Page centered in the preview window (03C): 548×775 at 100 % in a 696×832 canvas.
  window: { columns: 1, gap: 24, padTop: 28.5, padBottom: 28.5, padX: 24, centerY: true },
  // Two 340 px pages, 24 apart, centered above the 04A hint.
  spread: { columns: 2, gap: 24, padTop: 24, padBottom: 40, padX: 47, centerY: true },
  // New Project: one whole page above the pill.
  sample: { columns: 1, gap: 24, padTop: 24, padBottom: 60, padX: 40, centerY: true },
};

/** Viewport insets that count as "off-screen" for the sync bar (header shadow, page pill). */
const REVEAL_INSETS = { top: 8, bottom: 60 };

/** One decode queue for the whole window: at most 3 concurrent decodes (§11 risks). */
const queue = new DecodeQueue();

/** Demo/gallery hooks: page URLs as data: SVGs and canned cursor boxes instead of the engine. */
export type PreviewDemo = {
  url: (projectId: string, page: number, hash: string, png?: boolean) => string;
  cursorBoxes?: (projectId: string, path: string, offset: number) => SyncBox[];
  text?: (projectId: string, page: number, hash: string) => PageTextDto | null;
};
let demo: PreviewDemo | null = null;
export function setPreviewDemo(d: PreviewDemo | null) {
  demo = d;
}

let navOwner: object | null = null;

export function PreviewPane(props: PreviewPaneProps) {
  const metrics = () => METRICS[props.variant];
  /** `null` for a sample document: it has no project. */
  const session = createMemo(() => (props.source ? null : writeSession(props.projectId)));
  const compile = () => session()?.compile() ?? null;
  const allPages = () => props.source?.pages() ?? compile()?.pages ?? [];
  const placeholder = () => allPages().length === 0;
  const stale = () => compile()?.stale ?? false;
  const latex = () => isLatexFile(session()?.info()?.main);
  const engineMissing = () => session()?.info()?.engine_installed === false;
  const engineStarting = () => !compile() && (engineState() === "starting" || engineState() === "restarting");
  const [installing, setInstalling] = createSignal(false);
  const installEngine = async () => {
    if (installing()) return;
    setInstalling(true);
    try {
      await startInstall([latex() ? "tex" : "typst-engine"]);
      await session()?.reload();
    } finally {
      setInstalling(false);
    }
  };

  // Keystroke → preview probe: a build whose pages all kept their hashes (e.g. a
  // trailing space) is already fully visible, although no image gets swapped.
  let lastHashes: string | null = null;
  createEffect(() => {
    const c = compile();
    if (!c || c.stale) return;
    const hashes = c.pages.map((p) => p.hash).join();
    if (hashes === lastHashes) perfProbe.pageSwapped();
    lastHashes = hashes;
  });

  /** Shown pages (document indices) with their sizes; placeholders before the first build. */
  const entries = createMemo<{ page: number; dims: PageDims }[]>(() => {
    const all = allPages();
    if (!all.length) return Array.from({ length: metrics().columns }, (_, i) => ({ page: i, dims: A4 }));
    const idx = props.pages ? props.pages(all) : all.map((_, i) => i);
    return idx
      .filter((i, k) => (i === GAP_PAGE ? idx.indexOf(GAP_PAGE) === k : i >= 0 && i < all.length))
      .map((i, k, shown) => {
        // The gap page takes the size of a real neighbour (the page after it, else before).
        const near = i === GAP_PAGE ? (shown.slice(k + 1).find((p) => p >= 0) ?? shown.slice(0, k).reverse().find((p) => p >= 0)) : i;
        return { page: i, dims: near == null ? A4 : dimsOf(all[near]) };
      });
  });

  const url = (page: number): string | null => {
    const info = allPages()[page];
    if (!info) return null;
    if (props.source) return props.source.url(page, info.hash, scale());
    // The pane decodes PNGs off the main thread, so typing stays smooth at fit
    // width; once the user zooms (pill, pinch, ⌘+) it switches to SVG so text stays sharp.
    // LaTeX pages are raster-only (`RenderFormat::Png`): always ask for PNG there.
    const png = latex() || (props.variant === "pane" && zoom() === null);
    return (demo?.url ?? previewUrl)(props.projectId, page, info.hash, png);
  };

  // ── Geometry ───────────────────────────────────────────────────────────────
  let root!: HTMLDivElement;
  let scroller!: HTMLDivElement;
  let content!: HTMLDivElement;
  const [size, setSize] = createSignal({ width: 0, height: 0 });
  /** `null` = fit width. Relative to `BASE_SCALE` (100% = the design's page size). */
  // eslint-disable-next-line solid/reactivity -- initial zoom per variant (03C opens at 100%, or the saved zoom)
  const [zoom, setZoom] = createSignal<number | null>(props.variant === "window" ? (props.initialZoom === undefined ? 1 : props.initialZoom) : null);
  const zoomable = () => props.variant !== "spread";

  const fit = createMemo(() => {
    const dims = entries().map((e) => e.dims);
    const width = fitWidthScale(dims, size().width, metrics().columns, metrics().padX, metrics().gap);
    if (!props.source) return width;
    const free = size().height - metrics().padTop - metrics().padBottom;
    return Math.max(0.05, Math.min(width, free / Math.max(...dims.map((d) => d.height_pt))));
  });
  const scale = createMemo(() => {
    const z = zoom();
    return !zoomable() || z === null ? fit() : z * BASE_SCALE;
  });
  const layout = createMemo<Layout>(() =>
    computeLayout(entries(), {
      ...metrics(),
      scale: scale(),
      viewportWidth: size().width,
      viewportHeight: size().height,
    }),
  );

  /** Last scroll offsets we know of (not clamped by a shrinking layout yet). */
  let pos = { left: 0, top: 0 };
  const [scrollTop, setScrollTop] = createSignal(0);
  /** Extra content range kept rendered while a spring scroll is in flight. */
  const [extra, setExtra] = createSignal<[number, number] | null>(null);

  const renderedPages = createMemo(() => {
    const rows = layout().rows;
    const h = size().height || 900;
    const top = scrollTop();
    const ex = extra();
    const windows = [rowWindow(layout(), top, top + h, h * 0.75), ex ? rowWindow(layout(), ex[0], ex[1]) : null];
    const pages = new Set<number>();
    for (const w of windows) if (w) for (let i = w[0]; i <= w[1]; i++) for (const b of rows[i]!.boxes) pages.add(b.page);
    return [...pages].sort((a, b) => a - b);
  });

  const current = createMemo(() => currentBox(layout(), scrollTop(), size().height)?.page ?? 0);
  const currentIndex = () => Math.max(0, entries().findIndex((e) => e.page === current()));
  createEffect(on(current, (p) => props.onPageChange?.(p)));
  createEffect(on(zoom, (z) => props.onZoomChange?.(z), { defer: true }));

  // ── Cursor sync (03A bar) ──────────────────────────────────────────────────
  const [bars, setBars] = createSignal<SyncBox[]>([]);

  /** Viewport point that should stay put when the layout changes: the sync bar if visible, else the top. */
  const defaultAnchorPoint = (l: Layout) => {
    const b = bars()[0];
    const box = b && boxOf(l, b.page);
    if (box) {
      const y = box.y + ((b.top_pt + b.bottom_pt) / 2) * l.scale - pos.top;
      if (y >= 0 && y <= size().height) return { x: box.x + b.x_pt * l.scale - pos.left, y };
    }
    return { x: size().width / 2, y: 0 };
  };

  let anchorPoint: { x: number; y: number } | null = null;
  let prevLayout: Layout | undefined;
  createEffect(
    on(layout, (l) => {
      const prev = prevLayout;
      prevLayout = l;
      if (!prev || !scroller) return;
      const point = anchorPoint ?? defaultAnchorPoint(prev);
      anchorPoint = null;
      const next = anchoredScroll(prev, l, pos, point, size());
      scroller.scrollLeft = next.left;
      scroller.scrollTop = next.top;
      pos = next;
      setScrollTop(next.top);
    }),
  );

  // ── Spring scrolling (rule 2: interruptible; transform-only) ───────────────
  let scrollAnim: AnimationPlaybackControls | null = null;

  const currentShift = () => {
    if (!scrollAnim) return 0;
    const t = getComputedStyle(content).transform;
    return t && t !== "none" ? new DOMMatrix(t).m42 : 0;
  };

  function stopScroll() {
    if (!scrollAnim) return;
    const shift = currentShift();
    scrollAnim.stop();
    scrollAnim = null;
    setInstant(content, { y: 0 });
    scroller.scrollTop = scroller.scrollTop - shift;
    setExtra(null);
  }

  /** Scroll so content y `target` is at the viewport top, with `spring.default`. */
  function scrollToY(target: number, animated = true) {
    stopScroll();
    const h = size().height;
    const y = clamp(target, 0, Math.max(0, layout().height - h));
    const from = scroller.scrollTop;
    if (Math.abs(y - from) < 1) return;
    if (!animated || reducedMotion()) {
      scroller.scrollTop = y;
      return;
    }
    // Long jumps: cut to 1.5 viewports before the target, animate the rest.
    const start = Math.abs(y - from) > 2 * h ? y - Math.sign(y - from) * 1.5 * h : from;
    setExtra([Math.min(start, y), Math.max(start, y) + h]);
    scroller.scrollTop = y;
    pos = { left: scroller.scrollLeft, top: y };
    setScrollTop(y);
    setInstant(content, { y: y - start });
    const c = move(content, { y: 0 }, "default");
    scrollAnim = c;
    void c.finished.then(() => {
      if (scrollAnim !== c) return;
      scrollAnim = null;
      setExtra(null);
    });
  }

  const revealPage = (page: number, animated = true) => {
    const b = boxOf(layout(), page);
    if (b) scrollToY(b.y - metrics().padTop, animated);
  };

  const goPage = (dir: 1 | -1) => {
    const list = entries();
    const i = clamp(currentIndex() + dir * metrics().columns, 0, list.length - 1);
    revealPage(list[i]!.page);
  };

  const revealBars = (list: SyncBox[]) => {
    const b = list[0];
    const box = b && boxOf(layout(), b.page);
    if (!box) return;
    const sc = layout().scale;
    const top = box.y + b.top_pt * sc;
    const bottom = box.y + b.bottom_pt * sc;
    const target = revealTarget(top, bottom, scroller.scrollTop - currentShift(), size().height, REVEAL_INSETS, box.y - metrics().padTop);
    if (target !== null) scrollToY(target);
  };

  // ── Zoom (⌘+/⌘−/⌘0, pill, pinch) ───────────────────────────────────────────
  const zoomValue = () => scale() / BASE_SCALE;
  let zoomAnim: AnimationPlaybackControls | null = null;

  function stopZoomAnim() {
    if (!zoomAnim) return;
    zoomAnim.stop();
    zoomAnim = null;
    setInstant(content, { scale: 1 });
  }

  /** Change zoom keeping `point` (viewport px) fixed; `fromScale` springs the visual change (transform only). */
  function applyZoom(z: number | null, point?: { x: number; y: number }, animate = true) {
    if (!zoomable()) return;
    stopZoomAnim();
    const old = scale();
    const p = point ?? { x: size().width / 2, y: size().height / 2 };
    stopScroll();
    anchorPoint = p;
    setZoom(z);
    anchorPoint = null;
    const next = scale();
    if (!animate || reducedMotion() || Math.abs(old / next - 1) < 0.001) return;
    content.style.transformOrigin = `${scroller.scrollLeft + p.x}px ${scroller.scrollTop + p.y}px`;
    // Explicit from → to in one animation (see PdfView: a separate instant jump
    // was not taken as the start once a spring had run).
    zoomAnim = move(content, { scale: [old / next, 1] }, "bouncy");
  }

  const zoomBy = (dir: 1 | -1) => applyZoom(zoomStep(zoomValue(), dir));

  /**
   * Pinch (owner review 5 #3): a gesture is GPU-only. The current bitmaps get
   * one transform about the finger point per frame; the layout changes once on
   * release. Setting the zoom per `gesturechange` re-laid out every page,
   * re-rastered the images and (with both event kinds) ran gesture and wheel at
   * once — that read as a freeze, then a jump.
   */
  type Pinch = { kind: "gesture" | "wheel"; start: number; raw: number; point: { x: number; y: number } };
  let pinch: Pinch | null = null;
  let pinchFrame = 0;
  let wheelEnd: ReturnType<typeof setTimeout> | undefined;
  /** Gesture ended (or wheel idle): commit the zoom once, then the next layout is sharp. */
  const PINCH_SETTLE_MS = 150;

  const pointIn = (e: { clientX: number; clientY: number }) => {
    const r = scroller.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };

  const paintPinch = () => {
    pinchFrame = 0;
    if (!pinch) return;
    const ratio = rubberZoom(pinch.raw) / zoomValue();
    content.style.transformOrigin = `${scroller.scrollLeft + pinch.point.x}px ${scroller.scrollTop + pinch.point.y}px`;
    content.style.transform = `scale(${ratio})`;
  };

  function beginPinch(kind: Pinch["kind"], e: { clientX: number; clientY: number }): Pinch {
    stopScroll();
    stopZoomAnim();
    clearTimeout(wheelEnd);
    pinch = { kind, start: zoomValue(), raw: zoomValue(), point: pointIn(e) };
    return pinch;
  }

  const pinchTo = (raw: number, point: { x: number; y: number }) => {
    if (!pinch) return;
    pinch.raw = clamp(raw, ZOOM_MIN * 0.5, ZOOM_MAX * 2);
    pinch.point = point;
    if (!pinchFrame) pinchFrame = requestAnimationFrame(paintPinch);
  };

  const endPinch = () => {
    if (!pinch) return;
    const point = pinch.point;
    const settled = clampZoom(rubberZoom(pinch.raw));
    pinch = null;
    if (pinchFrame) cancelAnimationFrame(pinchFrame);
    pinchFrame = 0;
    content.style.transform = "";
    content.style.transformOrigin = "";
    if (Math.abs(settled - zoomValue()) > 1e-4) applyZoom(settled, point, false);
  };

  type GestureEvent = UIEvent & { scale: number; clientX: number; clientY: number };
  const onGestureStart = (e: Event) => {
    // Always swallow the native pinch: the webview must never magnify the whole UI.
    e.preventDefault();
    if (!zoomable()) return;
    if (pinch?.kind === "wheel") endPinch();
    beginPinch("gesture", e as GestureEvent);
  };
  const onGestureChange = (e: Event) => {
    const g = e as GestureEvent;
    if (!pinch || pinch.kind !== "gesture") return;
    e.preventDefault();
    pinchTo(pinch.start * g.scale, pointIn(g));
  };
  const onGestureEnd = (e: Event) => {
    if (!pinch || pinch.kind !== "gesture") return;
    e.preventDefault();
    endPinch();
  };

  const onWheel = (e: WheelEvent) => {
    if (e.ctrlKey) {
      // Trackpad pinch on platforms without gesture events (and ⌃-wheel). WebKit
      // sends gesture events too; never run both handlers on one pinch.
      e.preventDefault();
      if (!zoomable() || pinch?.kind === "gesture") return;
      const wheel = pinch ?? beginPinch("wheel", e);
      pinchTo(wheel.raw * wheelZoomScale(e.deltaY, e.deltaMode, 0.01), pointIn(e));
      clearTimeout(wheelEnd);
      wheelEnd = setTimeout(endPinch, PINCH_SETTLE_MS);
      return;
    }
    stopScroll();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const mod = e.metaKey || e.ctrlKey;
    if (e.altKey && !mod && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      goPage(e.key === "ArrowUp" ? -1 : 1);
      return;
    }
    if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "a") {
      // ⌘A selects the current page's text (not the whole app).
      e.preventDefault();
      selectPage(current());
      return;
    }
    const id = matchCommand(e, "everywhere");
    if (!zoomable() || (id !== "view.zoom-in" && id !== "view.zoom-out" && id !== "view.zoom-reset")) return;
    e.preventDefault();
    if (id === "view.zoom-in") zoomBy(1);
    else if (id === "view.zoom-out") zoomBy(-1);
    else applyZoom(null);
  };

  const onScroll = () => {
    pos = { left: scroller.scrollLeft, top: scroller.scrollTop };
    setScrollTop(pos.top);
  };

  onMount(() => {
    const measure = () => setSize({ width: scroller.clientWidth, height: scroller.clientHeight });
    measure();
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(measure);
      ro.observe(scroller);
      onCleanup(() => ro.disconnect());
    }
    scroller.addEventListener("wheel", onWheel, { passive: false });
    scroller.addEventListener("gesturestart", onGestureStart);
    scroller.addEventListener("gesturechange", onGestureChange);
    scroller.addEventListener("gestureend", onGestureEnd);
    const stopOnGrab = () => stopScroll();
    scroller.addEventListener("pointerdown", stopOnGrab);
    onCleanup(attachDragSelect(scroller, () => !props.onPageClick && !props.source));
    onCleanup(() => {
      scroller.removeEventListener("wheel", onWheel);
      scroller.removeEventListener("gesturestart", onGestureStart);
      scroller.removeEventListener("gesturechange", onGestureChange);
      scroller.removeEventListener("gestureend", onGestureEnd);
      scroller.removeEventListener("pointerdown", stopOnGrab);
      clearTimeout(wheelEnd);
      if (pinchFrame) cancelAnimationFrame(pinchFrame);
      scrollAnim?.stop();
      zoomAnim?.stop();
      content.style.transform = "";
      content.style.transformOrigin = "";
    });

    props.source?.nav?.({ revealPage });
    if (props.variant !== "spread" && !props.source) {
      const owner = {};
      navOwner = owner;
      const nav: PreviewNav = { revealPage: (p) => revealPage(p) };
      setPreviewNav(nav);
      onCleanup(() => {
        if (navOwner === owner) {
          navOwner = null;
          setPreviewNav(null);
        }
      });
    }
  });

  // ── Engine viewport (pre-render visible pages), debounced 100 ms ───────────
  let viewportTimer: ReturnType<typeof setTimeout> | undefined;
  let lastViewport = "";
  /** Visible pages ± 1 (document indices). */
  const near = (pages: number[]) => {
    const max = allPages().length - 1;
    return [...new Set([pages[0]! - 1, ...pages, pages[pages.length - 1]! + 1])].filter((p) => p >= 0 && p <= max);
  };
  createEffect(
    on(
      () => (placeholder() || !size().height ? "" : visiblePages(layout(), scrollTop(), size().height).join(",")),
      (key) => {
        clearTimeout(viewportTimer);
        if (!key || key === lastViewport || props.source) return;
        viewportTimer = setTimeout(() => {
          lastViewport = key;
          // One page of look-ahead in both directions.
          if (!demo) void call(commands.engineViewport(props.projectId, near(key.split(",").map(Number))));
        }, 100);
      },
    ),
  );

  // Text layers (§B1) only on the visible pages ± 1, settled 100 ms after scrolling.
  const [textPages, setTextPages] = createSignal<ReadonlySet<number>>(new Set());
  let textTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(
      () => (placeholder() ? "" : visiblePages(layout(), scrollTop(), size().height || 900).join(",")),
      (key) => {
        clearTimeout(textTimer);
        if (!key) return;
        textTimer = setTimeout(() => setTextPages(new Set(near(key.split(",").map(Number)))), 100);
      },
    ),
  );
  onCleanup(() => clearTimeout(textTimer));

  // ── Cursor sync: debounce 60 ms → engine_jump_from_cursor ──────────────────
  let syncTimer: ReturnType<typeof setTimeout> | undefined;
  let syncSeq = 0;
  let lastRevealed = "";
  const mine = () => {
    const c = cursorSync();
    return c && c.projectId === props.projectId ? c : null;
  };

  createEffect(
    on(mine, (c) => {
      clearTimeout(syncTimer);
      if (!c || props.variant === "spread" || props.source) return;
      syncTimer = setTimeout(async () => {
        const seq = ++syncSeq;
        const r = demo?.cursorBoxes
          ? { ok: true as const, data: demo.cursorBoxes(props.projectId, c.path, c.offset) }
          : await call(commands.engineJumpFromCursor(props.projectId, c.path, c.offset));
        if (seq !== syncSeq || !r.ok) return;
        const list = r.data.map(toSyncBox);
        setBars(list);
        const key = `${c.path}:${c.offset}`;
        if (key !== lastRevealed) {
          lastRevealed = key;
          revealBars(list);
        }
      }, 60);
    }),
  );

  // Per-file scroll positions: leaving a file remembers where the preview was.
  const fileAnchors = new Map<string, Anchor>();
  let lastPath: string | null = null;
  createEffect(
    on(
      () => mine()?.path ?? null,
      (path) => {
        if (!path || path === lastPath) return;
        if (lastPath && scroller) {
          const a = anchorAt(layout(), pos.left, pos.top);
          if (a) fileAnchors.set(lastPath, a);
        }
        lastPath = path;
        const saved = fileAnchors.get(path);
        const p = saved && positionOf(layout(), saved);
        if (p && scroller) {
          stopScroll();
          scroller.scrollTop = p.y;
          onScroll();
        }
      },
    ),
  );

  onCleanup(() => {
    clearTimeout(syncTimer);
    clearTimeout(viewportTimer);
  });

  // ── Click to source / drag to select (§B1) ────────────────────────────────
  async function onPageClick(page: number, at: { x_pt: number; y_pt: number }, e: { primary: boolean }) {
    root.focus({ preventScroll: true });
    if (!allPages()[page] || props.source) return;
    // Document Settings (§B8): report the point, never jump to the source.
    if (props.onPageClick) {
      props.onPageClick({ page, x_pt: at.x_pt, y_pt: at.y_pt });
      return;
    }
    const res = await call(commands.engineJumpFromClick(props.projectId, page, at.x_pt, at.y_pt));
    if (!res.ok || !res.data) return;
    handleJump(res.data, e.primary);
  }

  const hash = (page: number) => allPages()[page]?.hash ?? null;
  const loadText = (page: number, h: string) =>
    loadPageText(props.projectId, page, h, async (pid, p, hh) => {
      if (demo) return demo.text?.(pid, p, hh) ?? null;
      const r = await call(commands.enginePageText(pid, p, hh));
      return r.ok ? r.data : null;
    });

  /** The selection, if it lies in this preview's text layers. */
  const ownSelection = () => {
    const sel = typeof getSelection === "function" ? getSelection() : null;
    if (!sel || sel.isCollapsed || !sel.rangeCount) return null;
    const r = sel.getRangeAt(0);
    return root.contains(r.commonAncestorContainer) ? r : null;
  };

  function selectPage(page: number) {
    const layer = root.querySelector(`[data-page="${page}"] [data-text-layer]`);
    const sel = getSelection();
    if (!layer || !sel || !layer.childNodes.length) return;
    const r = document.createRange();
    r.selectNodeContents(layer);
    sel.removeAllRanges();
    sel.addRange(r);
  }

  // ⌘C: plain text with line breaks between lines (the DOM order alone has none).
  const onCopy = (e: ClipboardEvent) => {
    const r = ownSelection();
    if (!r || !e.clipboardData) return;
    e.preventDefault();
    e.clipboardData.setData("text/plain", selectedText(root, r));
  };
  onMount(() => {
    document.addEventListener("copy", onCopy);
    onCleanup(() => document.removeEventListener("copy", onCopy));
  });

  // 03G: the first drag-select in a project shows the hint pill once.
  const [hint, setHint] = createSignal(false);
  let hintTimer: ReturnType<typeof setTimeout> | undefined;
  const hintable = () => props.variant !== "spread" && !props.onPageClick && !props.source;
  function showHint(sticky = false) {
    clearTimeout(hintTimer);
    setHint(true);
    if (!sticky) hintTimer = setTimeout(() => setHint(false), HINT_MS);
  }
  const onDrag = () => {
    if (!hintable() || !ownSelection()) return;
    void takeHint(props.projectId, PREVIEW_SELECT_HINT).then((first) => first && showHint());
  };
  onCleanup(() => clearTimeout(hintTimer));

  onMount(() => {
    if (props.variant === "spread" || props.source) return;
    const id = props.projectId;
    devPanes.set(id, { select: selectMatch, showHint: () => showHint(true) });
    onCleanup(() => devPanes.delete(id));
  });

  /** Dev/deep link (03G): select the first match of `pattern` in the text layers. */
  function selectMatch(pattern: RegExp): boolean {
    const r = findTextRange(root, pattern);
    const sel = getSelection();
    if (!r || !sel) return false;
    // Like a real drag: the preview takes focus (a focused editor would re-assert its own selection).
    root.focus({ preventScroll: true });
    sel.removeAllRanges();
    sel.addRange(r);
    return true;
  }


  function handleJump(jump: Jump, meta: boolean) {
    if (props.onJump?.(jump) === true) return;
    switch (jump.kind) {
      case "source":
        void editorNav.open({ path: jump.path, offset: jump.offset, flash: true });
        break;
      case "url":
        if (meta) void openExternal(jump.url);
        break;
      case "position": {
        const b = boxOf(layout(), jump.page);
        if (b) scrollToY(b.y + (jump.y_pt ?? 0) * layout().scale - size().height / 3);
        break;
      }
    }
  }

  // ── Screen-ready gate (snapshots) ──────────────────────────────────────────
  const [pending, setPending] = createSignal<ReadonlySet<number>>(new Set());
  const onPending = (page: number, waiting: boolean) =>
    setPending((set) => {
      if (set.has(page) === waiting) return set;
      const next = new Set(set);
      if (waiting) next.add(page);
      else next.delete(page);
      return next;
    });
  useScreenReady(() => {
    const sess = session();
    const info = sess?.info();
    const loaded = !sess || !!sess.error() || (!!info && (!info.engine_installed || !!compile()));
    // A compiled document has at least one mounted page image; LaTeX PNGs arrive
    // a frame later than the compile event.
    const imageReady = !allPages().length || !!root?.querySelector("[data-page] img");
    return loaded && size().width > 0 && pending().size === 0 && imageReady;
  });

  // ── Status chip (03E) ──────────────────────────────────────────────────────
  const [tick, setTick] = createSignal(0);
  const ticker = setInterval(() => setTick((t) => t + 1), 30_000);
  onCleanup(() => clearInterval(ticker));
  const builtAgo = () => {
    tick();
    return relativeTime(compile()?.built_at ?? null, now());
  };
  const engineState = () => session()?.status();

  const chip = (): JSX.Element => (
    <Show
      when={stale()}
      fallback={
        <Show when={engineState() === "restarting" || engineState() === "crashed"}>
          <span class={s.chip}>
            <Show when={engineState() === "restarting"} fallback={<StaleClock class={s.chipIcon} />}>
              <Spinner size={12} tone="muted" label={t("preview.restarting")} />
            </Show>
            <span class={s.chipText}>{engineState() === "restarting" ? t("preview.restarting") : t("preview.stopped")}</span>
            <Show when={engineState() === "crashed"}>
              <button type="button" class={s.chipAction} onClick={() => void call(commands.engineRestart(props.projectId))}>
                {t("preview.restart")}
              </button>
            </Show>
          </span>
        </Show>
      }
    >
      <span class={s.chip}>
        <StaleClock class={s.chipIcon} />
        <span class={s.chipText}>
          {t("preview.stale")}
          <Show when={builtAgo()}>
            <span class={s.chipMeta}> · {builtAgo()}</span>
          </Show>
        </span>
      </span>
    </Show>
  );

  const popOut = () => {
    if (props.onPopOut) props.onPopOut();
    else void openPreviewWindow(props.projectId);
  };

  const header = () => (
    <div class={s.header}>
      <Show
        when={props.header}
        fallback={
          <>
            <span class={s.title}>{t("preview.title")}</span>
            {chip()}
            <div class={s.spacer} />
            <IconButton
              class={s.popOut}
              variant="plain"
              label={previewLabel()}
              icon={<PopOut />}
              onClick={popOut}
            />
          </>
        }
      >
        {props.header}
      </Show>
    </div>
  );

  return (
    <div
      ref={root}
      class={cx(s.root, s[props.variant])}
      tabIndex={0}
      onKeyDown={onKeyDown}
      aria-label={t("preview.title")}
      data-stale={stale() ? "" : undefined}
    >
      <Show when={props.variant === "spread" && props.header}>
        <div class={s.spreadHeader}>{props.header}</div>
      </Show>
      <div class={s.canvas}>
        <Show when={props.variant === "pane"}>{header()}</Show>
        <div ref={scroller} class={s.scroller} tabIndex={0} aria-label={t("preview.pages")} onScroll={onScroll}>
          <div ref={content} class={s.content} style={{ width: `${layout().width}px`, height: `${layout().height}px` }}>
            <For each={renderedPages()}>
              {(page) => (
                <Show
                  when={page !== GAP_PAGE}
                  fallback={
                    <Show when={boxOf(layout(), page)}>
                      {(box) => (
                        <div
                          class={s.page}
                          data-page="gap"
                          aria-hidden="true"
                          style={{ left: `${box().x}px`, top: `${box().y}px`, width: `${box().w}px`, height: `${box().h}px` }}
                        />
                      )}
                    </Show>
                  }
                >
                <PageFrame
                  page={page}
                  box={() => boxOf(layout(), page)}
                  url={() => url(page)}
                  scale={scale}
                  bars={() => bars().filter((b) => b.page === page)}
                  stale={stale}
                  overlays={() => (props.overlays?.() ?? []).filter((o) => o.page === page)}
                  queue={queue}
                  cache={cache}
                  priority={() => Math.abs(page - current())}
                  onPending={onPending}
                  onClick={(p, at, e) => void onPageClick(p, at, e)}
                  onDrag={onDrag}
                  clickOnly={!!props.onPageClick}
                  hash={() => hash(page)}
                  textOn={() => !props.onPageClick && !props.source && textPages().has(page)}
                  loadText={loadText}
                />
                </Show>
              )}
            </For>
          </div>
        </div>
        <Show when={engineMissing()}>
          <div class={s.engineCard} role="status">
            <div class={s.engineTitle}>{t("preview.engineTitle")}</div>
            <div class={s.engineBody}>
              {latex()
                ? t("preview.engineBodyLatex")
                : t("preview.engineBody", { version: session()?.info()?.typst_version ?? "" })}
            </div>
            <div class={s.engineError}>
              <span class={s.engineErrorText}>{t("preview.downloadFailed")}</span>
              <span class={s.engineDot}>·</span>
              <button type="button" class={s.engineRetry} disabled={installing()} onClick={() => void installEngine()}>
                {installing() ? t("common.working") : t("preview.retry")}
              </button>
            </div>
          </div>
        </Show>
        <Show when={engineStarting()}>
          <div class={s.startingPill} role="status">
            <Spinner size={12} tone="muted" />
            <span>{t("preview.startingEngine")}</span>
          </div>
        </Show>
        <Show when={hint()}>
          <div class={s.hint} ref={(el) => fadeTo(el, { opacity: [0, 1] }, "base")} role="status">
            <PointerArrow class={s.hintIcon} size={14} />
            <span class={s.hintText}>{t("preview.hint")}</span>
          </div>
        </Show>
        <Show when={props.variant !== "spread" && !placeholder()}>
          <PagePill
            index={currentIndex()}
            count={entries().length}
            page={current() + 1}
            total={allPages().length}
            onPrev={() => goPage(-1)}
            onNext={() => goPage(1)}
            zoom={{
              percent: zoomPercent(scale()),
              canIn: zoomValue() < ZOOM_MAX - 1e-3,
              canOut: zoomValue() > ZOOM_MIN + 1e-3,
              onIn: () => zoomBy(1),
              onOut: () => zoomBy(-1),
              onSet: (p) => applyZoom(clampZoom(p / 100)),
            }}
          />
        </Show>
      </div>
    </div>
  );
}

/** Decoded images of this window's preview(s), so pages scrolled back show instantly. */
const cache = new ImageCache(48);

/** How long the 03G hint stays (then fades away for good). */
const HINT_MS = 5000;

/** Dev hooks of the mounted panes by project (03G deep link). */
const devPanes = new Map<string, { select: (pattern: RegExp) => boolean; showHint: () => void }>();

/** 03G deep link: select the first match of `pattern` in the project's preview (`false` until its text is there). */
export function previewDevSelect(projectId: string, pattern: RegExp): boolean {
  return devPanes.get(projectId)?.select(pattern) ?? false;
}

/** 03G deep link: show the hint pill (sticky). */
export function previewDevHint(projectId: string) {
  devPanes.get(projectId)?.showHint();
}
