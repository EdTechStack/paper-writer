import { createEffect, createSignal, For, onCleanup, onMount, Show, type Accessor } from "solid-js";
import { fadeTo } from "~/design/motion";
import type { PageTextDto } from "~/ipc/client";
import { perfProbe } from "~/features/write/seams";
import { t } from "~/i18n";
import type { PreviewOverlay } from "./api";
import { createPressTracker } from "./gestures";
import type { PageBox, SyncBox } from "./layout";
import { PageSlot, type DecodeQueue, type ImageCache } from "./swap";
import { renderTextLayer } from "./textLayer";
import { timed } from "~/lib/perfMarks";
import s from "./PreviewPane.module.css";

/** Gap between the cursor-sync bar and the paragraph's left edge (03A: 18 px at 548 px ≈ 19.5 pt). */
const BAR_GAP_PT = 19.5;

export type PageFrameProps = {
  page: number;
  box: Accessor<PageBox | undefined>;
  /** `null` = placeholder (no build yet). */
  url: Accessor<string | null>;
  scale: Accessor<number>;
  bars: Accessor<SyncBox[]>;
  stale: Accessor<boolean>;
  overlays: Accessor<PreviewOverlay[]>;
  queue: DecodeQueue;
  cache: ImageCache;
  priority: () => number;
  /** Reports whether this frame still waits for its first image (screen-ready gate). */
  onPending: (page: number, pending: boolean) => void;
  /** A click (moved < 4 px, not part of a double/triple click), pt page-relative. */
  onClick: (page: number, at: { x_pt: number; y_pt: number }, e: { metaKey: boolean }) => void;
  /** A drag on the page ended (text selection). */
  onDrag?: () => void;
  /** Clicks act at once, no text selection (Document Settings, §B8). */
  clickOnly?: boolean;
  /** Page hash of the image this frame shows (text layer key); `null` = placeholder. */
  hash?: Accessor<string | null>;
  /** Whether this page gets a text layer (visible ± 1 pages only). */
  textOn?: Accessor<boolean>;
  loadText?: (page: number, hash: string) => Promise<PageTextDto | null>;
};

/** One white page: decoded image (swapped atomically), skeleton until then, sync bar and overlays. */
export function PageFrame(props: PageFrameProps) {
  let frame!: HTMLDivElement;
  let holder!: HTMLDivElement;
  const [hasImage, setHasImage] = createSignal(false);

  // eslint-disable-next-line solid/reactivity -- queue and cache are fixed for the frame's lifetime
  const slot = new PageSlot(props.queue, props.cache, {
    mount: (decoded, fadeIn) => {
      // A cached image still shown by another preview (pop-out, other view) is cloned, not stolen.
      const img = decoded.isConnected && decoded.parentElement !== holder ? (decoded.cloneNode() as HTMLImageElement) : decoded;
      img.style.opacity = "";
      timed("preview.imageMount", () => holder.replaceChildren(img));
      setHasImage(true);
      props.onPending(props.page, false);
      if (fadeIn) fadeTo(img, { opacity: [0, 1] }, "base");
    },
    swapped: () => perfProbe.pageSwapped(),
    priority: () => props.priority(),
  });

  onMount(() => {
    createEffect(() => {
      const url = props.url();
      if (!url) return;
      if (slot.shown === null) props.onPending(props.page, true);
      slot.want(url);
    });
  });
  onCleanup(() => {
    clearTimeout(textTimer);
    slot.dispose();
    props.onPending(props.page, false);
  });

  // ── Text layer (§B1): fetched per page hash; the old layer stays until the new one is ready.
  // Rapid compiles (typing) cancel the pending render, so the DOM build never
  // lands between two keystrokes; it runs once the page hash settles.
  let layer!: HTMLDivElement;
  let textTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(() => {
    const hash = props.hash?.() ?? null;
    if (!hash || !props.textOn?.() || !props.loadText) return;
    if (layer?.dataset.hash === hash) return;
    clearTimeout(textTimer);
    textTimer = setTimeout(() => {
      const wanted = hash;
      void props.loadText!(props.page, wanted).then((text) => {
        if (!text || !layer || props.hash?.() !== wanted) return;
        renderTextLayer(layer, text);
      });
    }, 120);
  });

  // ── Click vs. drag vs. double/triple click ─────────────────────────────────
  const press = createPressTracker({
    capture: (e) => {
      const b = props.box();
      if (!b || !props.url() || !frame) return null;
      const r = frame.getBoundingClientRect();
      const sc = props.scale();
      const fx = r.width ? b.w / r.width : 1;
      const fy = r.height ? b.h / r.height : 1;
      return { x_pt: ((e.clientX - r.left) * fx) / sc, y_pt: ((e.clientY - r.top) * fy) / sc };
    },
    onClick: (at, e) => props.onClick(props.page, at, e),
    onDrag: () => props.onDrag?.(),
    // eslint-disable-next-line solid/reactivity -- fixed per frame
    immediate: props.clickOnly,
  });
  const onMouseDown = (e: MouseEvent) => {
    if (e.button !== 0) return;
    press.mousedown(e);
    // The release may happen outside the page (drag-selecting past its edge).
    window.addEventListener("mouseup", press.mouseup, { once: true, capture: true });
  };
  onCleanup(() => {
    press.cancel();
    window.removeEventListener("mouseup", press.mouseup, { capture: true });
  });

  const sc = () => props.scale();

  return (
    <Show when={props.box()}>
      {(box) => (
        <div
          ref={frame}
          class={s.page}
          classList={{ [s.skeleton!]: !hasImage(), [s.clickOnly!]: !!props.clickOnly }}
          style={{ left: `${box().x}px`, top: `${box().y}px`, width: `${box().w}px`, height: `${box().h}px` }}
          data-page={props.page}
          onMouseDown={onMouseDown}
        >
          <div ref={holder} class={s.image} role="img" aria-label={t("preview.page", { page: props.page + 1 })} />
          <div
            ref={layer}
            class={s.textLayer}
            data-text-layer
            style={{
              width: `${box().w / sc()}px`,
              height: `${box().h / sc()}px`,
              transform: `scale(${sc()})`,
            }}
          />
          <For each={props.bars()}>
            {(b) => (
              <div
                class={s.syncBar}
                classList={{ [s.syncBarStale!]: props.stale() }}
                style={{
                  left: `${Math.max(4, (b.x_pt - BAR_GAP_PT) * sc())}px`,
                  top: `${b.top_pt * sc()}px`,
                  height: `${Math.max(3, (b.bottom_pt - b.top_pt) * sc())}px`,
                }}
              />
            )}
          </For>
          <For each={props.overlays()}>
            {(o) => (
              <div
                class={s.overlay}
                classList={{ [s.overlayPage!]: o.kind === "page" }}
                data-overlay={o.kind ?? "field"}
                style={{
                  left: `${o.x_pt * sc()}px`,
                  top: `${o.y_pt * sc()}px`,
                  width: `${o.width_pt * sc()}px`,
                  height: `${o.height_pt * sc()}px`,
                }}
              >
                <Show when={o.label}>
                  <span class={s.overlayLabel}>{o.label}</span>
                </Show>
              </div>
            )}
          </For>
        </div>
      )}
    </Show>
  );
}
