/**
 * Motion Lab, group B (lists, tables, grids): B1–B9 on small local fixtures
 * (dev only). These call `flip`, `insertRow`, `removeRow` directly; the real
 * Library roll-out is wave 2's `lists` slice.
 */
import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import {
  animate,
  fadeTo,
  flip,
  insertRow,
  move,
  reducedMotion,
  removeRow,
  setInstant,
  spring,
} from "~/design/motion";
import { createPresence } from "~/components/lib/presence";
import { cx } from "~/components/lib/overlay";
import { Chip, Line, Row } from "./shared";
import s from "../MotionLab.module.css";

type Item = { id: number; label: string };

const PAPERS: Item[] = Array.from({ length: 20 }, (_, i) => ({ id: i + 1, label: `Paper ${String(i + 1).padStart(2, "0")}` }));

function B1() {
  const [items, setItems] = createSignal(PAPERS);
  const [filtered, setFiltered] = createSignal(false);
  const visible = () => (filtered() ? items().filter((item) => item.id % 2 === 1) : items());
  let list!: HTMLDivElement;
  return (
    <Row
      code="B1"
      title="Filter / sort change"
      note="FLIP: rows that stay glide to their new place, leavers fade, newcomers fade in. Above 40 changed rows the list cross-fades."
      wide
      actions={
        <>
          <Chip on={filtered()} onClick={() => void flip(list, () => { setFiltered((v) => !v); })}>
            {filtered() ? "Show all" : "Filter odd rows"}
          </Chip>
          <Chip onClick={() => void flip(list, () => { setItems((prev) => [...prev].reverse()); })}>Reverse order</Chip>
        </>
      }
    >
      <div ref={list} class={s.numList} aria-label="Paper list">
        <For each={visible()}>
          {(item) => (
            <div class={s.numRow} data-flip-key={item.id}>
              <span class={s.rowIndex}>{item.id}</span>
              <span class={s.rowTitle}>{item.label}</span>
              <span class={s.rowMeta}>{item.id % 3 === 0 ? "PDF" : "Note"}</span>
            </div>
          )}
        </For>
      </div>
    </Row>
  );
}

function B2() {
  const [items, setItems] = createSignal<Item[]>(PAPERS.slice(0, 5));
  let next = 6;
  const rowEls = new Map<number, HTMLElement>();
  const flashEls = new Map<number, HTMLElement>();
  const add = () => {
    const id = next++;
    setItems((prev) => [{ id, label: `New paper ${id}` }, ...prev]);
    queueMicrotask(() => {
      const el = rowEls.get(id);
      if (el) insertRow(el, flashEls.get(id));
    });
  };
  return (
    <Row
      code="B2"
      title="Insert a row"
      note="Row expands from height 0 (allowed layout #2) and flashes accent-soft, fading over 1.2 s."
      actions={<Chip onClick={add}>Insert paper</Chip>}
    >
      <div class={s.numList}>
        <For each={items()}>
          {(item) => (
            <div ref={(el) => rowEls.set(item.id, el)} class={cx(s.numRow, s.insertRow)}>
              <span class={s.rowIndex}>{item.id}</span>
              <span class={s.rowTitle}>{item.label}</span>
              <div ref={(el) => flashEls.set(item.id, el)} class={s.insertFlash} aria-hidden="true" />
            </div>
          )}
        </For>
      </div>
    </Row>
  );
}

function B3() {
  const [items, setItems] = createSignal<Item[]>(PAPERS.slice(0, 5));
  const rowEls = new Map<number, HTMLElement>();
  const remove = (item: Item) => {
    const el = rowEls.get(item.id);
    if (!el) return;
    el.style.pointerEvents = "none";
    removeRow(el).finished.then(
      () => setItems((prev) => prev.filter((i) => i.id !== item.id)),
      () => setItems((prev) => prev.filter((i) => i.id !== item.id)),
    );
  };
  return (
    <Row
      code="B3"
      title="Remove a row"
      note="Row fades and collapses to 0 height; rows below close the gap. Undo re-inserts with B2."
      actions={<Chip onClick={() => items()[0] && remove(items()[0]!)} disabled={!items().length}>Remove first</Chip>}
    >
      <div class={s.numList}>
        <For each={items()}>
          {(item) => (
            <div ref={(el) => rowEls.set(item.id, el)} class={s.numRow}>
              <span class={s.rowIndex}>{item.id}</span>
              <span class={s.rowTitle}>{item.label}</span>
              <Chip onClick={() => remove(item)} label={`Remove ${item.label}`}>
                ×
              </Chip>
            </div>
          )}
        </For>
      </div>
    </Row>
  );
}

function B4() {
  const [select, setSelect] = createSignal(false);
  let checkCol!: HTMLDivElement;
  let rowsEl!: HTMLDivElement;
  onMount(() => {
    setInstant(checkCol, { x: -8, opacity: 0 });
    setInstant(rowsEl, { x: 0 });
  });
  createEffect(
    on(
      select,
      (value) => {
        move(checkCol, { x: value ? 0 : -8, opacity: value ? 1 : 0 }, "default");
        move(rowsEl, { x: value ? 18 : 0 }, "default");
      },
      { defer: true },
    ),
  );
  return (
    <Row
      code="B4"
      title="Select mode on / off"
      note="Checkbox column slides in from −8 px with fade; row content shifts on the same spring. The bottom bar enters with B6."
      actions={
        <Chip on={select()} onClick={() => setSelect((v) => !v)}>
          {select() ? "Leave Select mode" : "Enter Select mode"}
        </Chip>
      }
    >
      <div class={s.selectStage}>
        <div ref={checkCol} class={s.checkCol} aria-hidden="true">
          <span class={s.checkbox} />
          <span class={s.checkbox} />
          <span class={s.checkbox} />
        </div>
        <div ref={rowsEl} class={s.selectRows}>
          <For each={PAPERS.slice(0, 4)}>
            {(item) => (
              <div class={s.numRow}>
                <span class={s.rowIndex}>{item.id}</span>
                <span class={s.rowTitle}>{item.label}</span>
              </div>
            )}
          </For>
        </div>
      </div>
    </Row>
  );
}

function B5() {
  const [selected, setSelected] = createSignal<number | null>(null);
  return (
    <Row
      code="B5"
      title="Row selection / hover"
      note="No motion on the selection highlight (macOS tables jump; that is correct). Hover fill fades (fade.fast)."
    >
      <div class={s.numList}>
        <For each={PAPERS.slice(5, 10)}>
          {(item) => (
            <button
              type="button"
              class={cx(s.numRow, s.hoverRow)}
              data-selected={selected() === item.id}
              onPointerDown={() => setSelected(item.id)}
            >
              <span class={s.rowIndex}>{item.id}</span>
              <span class={s.rowTitle}>{item.label}</span>
            </button>
          )}
        </For>
      </div>
    </Row>
  );
}

function Bar(props: { open: boolean }) {
  const presence = createPresence(() => props.open, {
    enter: (el) => move(el, { y: [12, 0], opacity: [0, 1] }, "default"),
    exit: (el) => move(el, { y: 12, opacity: 0 }, "default"),
  });
  return (
    <Show when={presence.mounted()}>
      <div ref={presence.ref} class={s.bottomBar}>
        <span>3 selected</span>
        <span class={s.bottomDivider} />
        <span class={s.bottomMuted}>Add to collection</span>
      </div>
    </Show>
  );
}

function B6() {
  const [open, setOpen] = createSignal(false);
  return (
    <Row
      code="B6"
      title="Floating bottom bars"
      note="y 12→0 + fade (default), leaves the same way. Content changes inside a bar cross-fade."
      actions={
        <Chip on={open()} onClick={() => setOpen((v) => !v)}>
          {open() ? "Hide select bar" : "Show select bar"}
        </Chip>
      }
    >
      <div class={s.barStage}>
        <Bar open={open()} />
      </div>
    </Row>
  );
}

function B7() {
  const cards: HTMLDivElement[] = [];
  const replay = () => {
    cards.forEach((el, i) => {
      setInstant(el, { opacity: 0, y: 6 });
      if (reducedMotion()) fadeTo(el, { opacity: [0, 1] }, "base");
      else animate(el, { opacity: 1, y: 0 }, { ...spring.default, delay: Math.min(i, 5) * 0.024 });
    });
  };
  onMount(() => queueMicrotask(replay));
  return (
    <Row
      code="B7"
      title="Card grids first appear"
      note="Cards fade + rise 6 px with a 24 ms stagger, max 6 steps. Only on the first open per session, never on Back."
      actions={<Chip onClick={replay}>Replay grid</Chip>}
    >
      <div class={s.cardGrid}>
        <For each={Array.from({ length: 8 }, (_, i) => i + 1)}>
          {(n) => (
            <div ref={(el) => (cards[n - 1] = el)} class={s.gridCard}>
              <span class={s.gridThumb} />
              Project {n}
            </div>
          )}
        </For>
      </div>
    </Row>
  );
}

function B8() {
  const [loading, setLoading] = createSignal(false);
  const [content, setContent] = createSignal(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let contentEl: HTMLDivElement | undefined;
  onCleanup(() => clearTimeout(timer));
  const load = () => {
    setLoading(true);
    setContent(false);
    clearTimeout(timer);
    timer = setTimeout(() => {
      setLoading(false);
      setContent(true);
      queueMicrotask(() => contentEl && fadeTo(contentEl, { opacity: [0, 1] }, "base"));
    }, reducedMotion() ? 0 : 150);
  };
  return (
    <Row
      code="B8"
      title="Skeleton → content"
      note="Skeleton only if loading takes > 150 ms; content cross-fades in (fade.base) with no layout jump. Spinners only after 300 ms."
      actions={<Chip onClick={load}>Load rows</Chip>}
    >
      <div class={s.loadStage}>
        <Show when={loading()}>
          <div class={s.skeleton} aria-label="Loading rows">
            <Line w="88%" />
            <Line w="72%" />
            <Line w="80%" />
            <Line w="64%" />
          </div>
        </Show>
        <Show when={content()}>
          <div ref={contentEl} class={s.loadedRows}>
            <For each={PAPERS.slice(10, 14)}>
              {(item) => (
                <div class={s.numRow}>
                  <span class={s.rowIndex}>{item.id}</span>
                  <span class={s.rowTitle}>{item.label}</span>
                </div>
              )}
            </For>
          </div>
        </Show>
        <Show when={!loading() && !content()}>
          <span class={s.emptyHint}>Press “Load rows”.</span>
        </Show>
      </div>
    </Row>
  );
}

function DragList() {
  const [rows, setRows] = createSignal(PAPERS.slice(0, 5));
  const [drag, setDrag] = createSignal<{ id: number; y: number; start: number } | null>(null);
  let list!: HTMLDivElement;
  const down = (e: PointerEvent, item: Item) => {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    setDrag({ id: item.id, y: 0, start: e.clientY });
  };
  const dragMove = (e: PointerEvent) => {
    const d = drag();
    if (!d) return;
    setDrag({ ...d, y: e.clientY - d.start });
  };
  const drop = () => {
    const d = drag();
    if (!d) return;
    const from = rows().findIndex((r) => r.id === d.id);
    const step = Math.round(d.y / 27);
    const to = Math.max(0, Math.min(rows().length - 1, from + step));
    setDrag(null);
    if (to === from) return;
    queueMicrotask(() =>
      void flip(list, () => {
        setRows((prev) => {
          const next = [...prev];
          const [item] = next.splice(from, 1);
          if (item) next.splice(to, 0, item);
          return next;
        });
      }),
    );
  };
  return (
    <div
      ref={list}
      class={s.dragList}
      onPointerMove={dragMove}
      onPointerUp={drop}
      onPointerCancel={drop}
      aria-label="Reorder rows"
    >
      <For each={rows()}>
        {(item, i) => (
          <div
            class={cx(s.dragRow, drag()?.id === item.id && s.dragging)}
            style={{
              transform: drag()?.id === item.id ? `translateY(${drag()!.y}px)` : undefined,
              "z-index": drag()?.id === item.id ? 2 : undefined,
            }}
            data-flip-key={item.id}
          >
            <span
              class={s.dragHandle}
              role="button"
              tabindex={0}
              aria-label={`Drag ${item.label}`}
              onPointerDown={(e) => down(e, item)}
            >
              ⋮⋮
            </span>
            <span class={s.rowIndex}>{i() + 1}</span>
            {item.label}
          </div>
        )}
      </For>
    </div>
  );
}

function B9() {
  return (
    <Row
      code="B9"
      title="Drag reorder"
      note="1:1 tracking, rubber band, momentum drop. Neighbours make room with default."
      actions={<span class={s.note}>Drag the ⋮⋮ handle</span>}
    >
      <DragList />
    </Row>
  );
}

export function ListFixtures() {
  return (
    <>
      <B1 />
      <B2 />
      <B3 />
      <B4 />
      <B5 />
      <B6 />
      <B7 />
      <B8 />
      <B9 />
    </>
  );
}
