import { t } from "~/i18n";
/**
 * One PDF page of the reader column: instant low-res image, 512 px tiles at
 * the current scale (decoded off-screen, swapped in one frame; old tiles stay
 * CSS-scaled until then, so zooming never flashes blank), highlights
 * (`mix-blend-mode: multiply`), ⌘F matches and the transparent text layer.
 * Everything inside is laid out in pt and scaled by `k` with one transform.
 */
import { createEffect, createSignal, For, on, onCleanup, Show } from "solid-js";
import { paintIn } from "~/design/motion";
import type { FindHit, HighlightDto, TextLayer } from "~/ipc/client";
import { lowUrl, tilesFor, tileUrl, toBox, type Box, type PageBox, type Tile } from "./geometry";
import { retryDelay, retryUrl } from "./retry";
import { loadTextLayer, renderTextLayer } from "./textLayer";
import { notePageVisible } from "./perf";
import s from "./PdfView.module.css";

export type PageProps = {
  projectId: string;
  sha: string;
  box: PageBox;
  left: number;
  k: number;
  /** Tile scale string (`k × dpr`); `null` = low-res only (neighbour pages). */
  scale: string | null;
  /** Mount the text layer (visible pages ± 1). */
  text: boolean;
  highlights: readonly HighlightDto[];
  selected: string | null;
  hits: readonly FindHit[];
  activeHit: FindHit | null;
  /** Highlight ids created since the previous data load (C6 paint-in). */
  fresh?: ReadonlySet<string>;
  /** Section-note draft bracket (02A blue bracket). */
  draft: Box | null;
  /** Live Area-tool rectangle. */
  area: Box | null;
  /** Left edge of the text column (pt): section brackets sit 20 pt left of it. */
  textLeft?: number | null;
  onTextLayer?: (page: number, layer: TextLayer) => void;
  /** The page bitmap (low-res or tiles) painted — History Paper view gates its snapshot on it. */
  onReady?: () => void;
};

type TileSet = { scale: string; tiles: Tile[] };

const decode = (url: string) =>
  new Promise<void>((resolve, reject) => {
    const img = new Image();
    img.decoding = "async";
    img.src = url;
    if (typeof img.decode === "function") img.decode().then(resolve, reject);
    else {
      img.onload = () => resolve();
      img.onerror = reject;
    }
  });

export function PdfPage(props: PageProps) {
  const [shown, setShown] = createSignal<TileSet | null>(null);
  const [lowReady, setLowReady] = createSignal(false);
  const [lowAttempt, setLowAttempt] = createSignal(0);
  const [tileAttempt, setTileAttempt] = createSignal(0);
  const [lowFailed, setLowFailed] = createSignal(false);
  const [tilesFailed, setTilesFailed] = createSignal(false);
  let textEl: HTMLDivElement | undefined;
  let lowTimer: ReturnType<typeof setTimeout> | undefined;
  let tileTimer: ReturnType<typeof setTimeout> | undefined;
  let alive = true;
  onCleanup(() => {
    alive = false;
    clearTimeout(lowTimer);
    clearTimeout(tileTimer);
  });

  // Tiles: decode the full set of the new scale, then swap in one frame. A transient
  // failure (cold PDFium render, timed-out request) retries the immutable URL instead
  // of leaving the page blank until the paper is reopened (owner review 4b #3).
  createEffect(
    on(
      [() => props.scale, tileAttempt],
      ([scale, attempt]) => {
        if (!scale) return;
        const tiles = tilesFor(props.box.w, props.box.h, Number(scale));
        if (shown()?.scale === scale && shown()!.tiles.length === tiles.length) return;
        const urls = tiles.map((t) =>
          retryUrl(tileUrl(props.projectId, props.sha, props.box.page, scale, t.tx, t.ty), attempt),
        );
        void Promise.allSettled(urls.map(decode)).then((res) => {
          if (!alive || props.scale !== scale) return;
          const ok = tiles.filter((_, i) => res[i]!.status === "fulfilled");
          if (ok.length) {
            setShown({ scale, tiles: ok });
            notePageVisible(props.box.page, "tiles");
            props.onReady?.();
          }
          if (ok.length === tiles.length) {
            setTilesFailed(false);
            return;
          }
          const delay = retryDelay(attempt);
          if (delay === null) {
            setTilesFailed(ok.length === 0);
            return;
          }
          tileTimer = setTimeout(() => setTileAttempt((a) => a + 1), delay);
        });
      },
    ),
  );

  createEffect(
    on(
      () => props.text,
      (on) => {
        if (!on) return;
        const page = props.box.page;
        void loadTextLayer(props.projectId, props.sha, page).then((layer) => {
          if (!alive || !layer || !textEl) return;
          renderTextLayer(textEl, layer);
          props.onTextLayer?.(page, layer);
        });
      },
    ),
  );

  const layer = () => ({ width: `${props.box.w}px`, height: `${props.box.h}px`, transform: `scale(${props.k})` });

  return (
    <div
      class={s.page}
      data-page={props.box.page}
      style={{ top: `${props.box.top}px`, left: `${props.left}px`, width: `${props.box.width}px`, height: `${props.box.height}px` }}
    >
      <img
        class={s.low}
        classList={{ [s.lowReady!]: lowReady() }}
        src={retryUrl(lowUrl(props.projectId, props.sha, props.box.page), lowAttempt())}
        alt=""
        draggable={false}
        onLoad={() => {
          setLowReady(true);
          setLowFailed(false);
          notePageVisible(props.box.page, "low");
          // Low-res only pages (neighbours); sharp pages report once their tiles are decoded.
          if (!props.scale) props.onReady?.();
        }}
        onError={() => {
          setLowReady(false);
          const delay = retryDelay(lowAttempt());
          if (delay === null) setLowFailed(true);
          else lowTimer = setTimeout(() => setLowAttempt((a) => a + 1), delay);
        }}
      />
      <Show when={shown()}>
        {(set) => (
          <div class={s.layer} style={layer()}>
            <For each={set().tiles}>
              {(t) => (
                <img
                  class={s.tile}
                  src={tileUrl(props.projectId, props.sha, props.box.page, set().scale, t.tx, t.ty)}
                  alt=""
                  draggable={false}
                  style={{ left: `${t.x}px`, top: `${t.y}px`, width: `${t.w}px`, height: `${t.h}px` }}
                />
              )}
            </For>
          </div>
        )}
      </Show>
      <div class={s.layer} style={layer()}>
        <For each={props.highlights}>
          {(h) => (
            <Show
              when={h.kind !== "section"}
              fallback={<SectionBracket rects={h.rects.map(toBox)} left={props.textLeft} selected={props.selected === h.id} />}
            >
              <For each={h.rects}>
                {(r) => {
                  const b = toBox(r);
                  return (
                    <div
                      ref={(el) => {
                        // C6: only a highlight created by this change paints in; existing
                        // ones (also after a data reload or page remount) stay put.
                        if (!props.fresh?.has(h.id) || el.dataset.painted) return;
                        el.dataset.painted = "1";
                        el.style.transformOrigin = "left center";
                        el.style.transform = "scaleX(0)";
                        queueMicrotask(() => paintIn(el, "left"));
                      }}
                      class={s.hl}
                      classList={{ [s.hlSelected!]: props.selected === h.id, [s.hlArea!]: h.kind === "area" }}
                      data-highlight={h.id}
                      data-color={h.color}
                      style={{ left: `${b.x0}px`, top: `${b.y0}px`, width: `${b.x1 - b.x0}px`, height: `${b.y1 - b.y0}px` }}
                    />
                  );
                }}
              </For>
            </Show>
          )}
        </For>
        <For each={props.hits}>
          {(hit) => (
            <For each={hit.rects}>
              {(r) => {
                const b = toBox(r);
                return (
                  <div
                    class={s.hit}
                    classList={{ [s.hitActive!]: props.activeHit === hit }}
                    style={{ left: `${b.x0 - 1}px`, top: `${b.y0 - 1}px`, width: `${b.x1 - b.x0 + 2}px`, height: `${b.y1 - b.y0 + 2}px` }}
                  />
                );
              }}
            </For>
          )}
        </For>
        <Show when={props.draft}>{(d) => <SectionBracket rects={[d()]} left={props.textLeft} selected />}</Show>
        <Show when={props.area}>
          {(a) => (
            <div
              class={s.areaDraft}
              style={{ left: `${a().x0}px`, top: `${a().y0}px`, width: `${a().x1 - a().x0}px`, height: `${a().y1 - a().y0}px` }}
            />
          )}
        </Show>
      </div>
      <Show when={props.text}>
        <div ref={textEl} class={s.text} data-text-layer style={layer()} />
      </Show>
      <Show when={!lowReady() && !shown() && (lowFailed() || tilesFailed())}>
        <div class={s.pageError} role="alert">
          <span>{t("research.page")} {props.box.page + 1} {t("research.couldnTBeShown")}</span>
          <button
            type="button"
            onClick={() => {
              setLowFailed(false);
              setTilesFailed(false);
              setLowAttempt((a) => a + 1);
              setTileAttempt((a) => a + 1);
            }}
          >
            {t("research.tryAgain")}
          </button>
        </div>
      </Show>
    </div>
  );
}

/** 2 px accent bracket left of the paragraph (02A section note). */
function SectionBracket(props: { rects: Box[]; left?: number | null; selected: boolean }) {
  const b = () => {
    const r = props.rects;
    return {
      x0: Math.min(props.left ?? Infinity, ...r.map((x) => x.x0)),
      y0: Math.min(...r.map((x) => x.y0)),
      y1: Math.max(...r.map((x) => x.y1)),
    };
  };
  return (
    <div
      class={s.bracket}
      classList={{ [s.bracketSelected!]: props.selected }}
      style={{ left: `${b().x0 - 20}px`, top: `${b().y0 - 2}px`, height: `${b().y1 - b().y0 + 4}px` }}
    />
  );
}
