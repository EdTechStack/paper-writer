/**
 * Perf script helper (dev only): a 10k-row virtual list that mirrors the
 * Library table's geometry (52 px rows, title + meta line) so `perf-scroll`
 * measures the same virtualizer and row paint the library uses.
 *
 * The rows are synthetic: the demo project has 128 papers on purpose. The
 * budget itself (120 fps, no dropped frames) is about the list, not the data.
 */

import { createEffect, For, type Component } from "solid-js";
import { createVirtualizer } from "@tanstack/solid-virtual";
import { render } from "solid-js/web";
import s from "./PerfListView.module.css";

const ROWS = 10_000;

const PerfList: Component<{
  count: number;
  onScroller: (el: HTMLDivElement) => void;
  onRendered: (n: number) => void;
}> = (props) => {
  let scroller!: HTMLDivElement;
  const virtualizer = createVirtualizer({
    get count() {
      return props.count;
    },
    getScrollElement: () => scroller,
    estimateSize: () => 52,
    overscan: 8,
  });
  const items = () => virtualizer.getVirtualItems();
  createEffect(() => props.onRendered(items().length));
  return (
    <div class={s.wrap} ref={(el) => ((scroller = el), props.onScroller(el))}>
      <div class={s.inner} style={{ height: `${virtualizer.getTotalSize()}px` }}>
        <For each={items()}>
          {(item) => (
            <div class={s.row} style={{ transform: `translateY(${item.start}px)`, height: `${item.size}px` }}>
              <span class={s.check} />
              <span class={s.title}>Retrieval augmented generation · paper {item.index + 1}</span>
              <span class={s.meta}>Abernathy et al. · 2020 · Cited in 3 · 12 highlights</span>
            </div>
          )}
        </For>
      </div>
    </div>
  );
};

export type LargeList = {
  rowHeight: number;
  scrollBy: (dy: number) => void;
  renderedRows: () => number;
  dispose: () => void;
};

/** Mount the list full-window (over the app) and return controls for the script. */
export function mountLargeList(count = ROWS): LargeList {
  const host = document.createElement("div");
  host.className = s.host!;
  document.body.append(host);
  let scroller: HTMLDivElement | null = null;
  let rendered = 0;
  const disposeRender = render(
    () => <PerfList count={count} onScroller={(el) => (scroller = el)} onRendered={(n) => (rendered = n)} />,
    host,
  );
  return {
    rowHeight: 52,
    scrollBy(dy) {
      if (scroller) scroller.scrollTop += dy;
    },
    renderedRows: () => rendered,
    dispose() {
      disposeRender();
      host.remove();
    },
  };
}
