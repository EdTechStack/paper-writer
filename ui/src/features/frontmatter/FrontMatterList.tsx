import { createEffect, createMemo, createSignal, For, Match, on, onCleanup, Show, Switch } from "solid-js";
import { MenuPopover } from "~/components/Menu";
import { Toggle } from "~/components/Toggle";
import { Tooltip } from "~/components/Tooltip";
import { BookOpenSmall } from "~/design/icons";
import {
  createVelocityTracker,
  move,
  reducedMotion,
  rubberband,
  setInstant,
  snapTarget,
} from "~/design/motion";
import type { FrontMatterRow } from "~/ipc/client";
import { t } from "~/i18n";
import { comboLabel } from "~/shell/keyboardMap";
import type { FormContext } from "./context";
import { Grip, InfoSmall } from "./icons";
import {
  AFTER_EYEBROW,
  BEFORE_EYEBROW,
  chaptersLabel,
  currentTarget,
  dropOffsets,
  insertionIndex,
  languageChoices,
  languagesLabel,
  MAIN_TEXT,
  movePart,
  partBlocks,
  partTargets,
  sameTarget,
  stepTarget,
  type BlockBox,
  type PartTarget,
} from "./model";
import s from "./FrontMatterList.module.css";

/** Fixed keys of this list (the reading queue has its own, changeable ones). */
const MOVE_KEYS = ["ArrowUp", "ArrowDown"].map((code) => comboLabel({ code, alt: true, bare: true })).join(" / ");

/** Pointer travel before a press on a row becomes a drag (px). */
const DRAG_SLOP = 3;

type Drag = {
  key: string;
  el: HTMLElement;
  pointerId: number;
  startY: number;
  /** Block ids / elements / layout boxes at drag start (eyebrows and the main-text row included). */
  blocks: string[];
  blockEls: HTMLElement[];
  boxes: BlockBox[];
  from: number;
  /** Allowed drop positions (reading order) and the dragged row's offset to each. */
  targets: PartTarget[];
  landings: number[];
  home: PartTarget;
  at: number;
  dy: number;
  started: boolean;
  tracker: ReturnType<typeof createVelocityTracker>;
};

/** Deep-link aid (04A): show `key` lifted mid-drag `dy` px from its place, the gap open at `target`. */
type StaticDrag = {
  key: string;
  target: PartTarget;
  dy: (els: { row: HTMLElement; main: HTMLElement }) => number;
};
const [staticDrag, setStaticDrag] = createSignal<StaticDrag | null>(null);
export function requestStaticDrag(spec: StaticDrag | null) {
  setStaticDrag(spec);
}

/**
 * DOCUMENT PARTS (Issue 2b §B9, Paper 04A): one list in reading order, the
 * parts "Before the main text", the fixed "Main text · N chapters" row, the
 * parts "After the main text". Movable rows drag 1:1 (pointer capture, grab
 * offset kept) within and across both groups; every other block (rows,
 * eyebrows, the main-text row) shifts with `spring.default` to open the gap
 * where the row will land; the drop snaps to the target nearest the
 * projected end point with `spring.momentum`. Positions a part's `placement`
 * forbids are never offered, so the row rubber-bands at that boundary.
 * ⌥↑ / ⌥↓ on a handle move by one position, crossing the main text too.
 */
export function FrontMatterList(props: { ctx: FormContext }) {
  const rows = () => props.ctx.store.form()?.front_matter ?? [];
  const blocks = createMemo(() => partBlocks(rows()), undefined, {
    equals: (a, b) => a.length === b.length && a.every((k, i) => k === b[i]),
  });
  const rowOf = (key: string) => rows().find((r) => r.key === key);
  const frozen = () => props.ctx.store.frozen();
  const els = new Map<string, HTMLElement>();
  const [dragging, setDragging] = createSignal<string | null>(null);
  let drag: Drag | null = null;
  let section: HTMLElement | undefined;

  const update = (key: string, patch: Partial<FrontMatterRow>) =>
    void props.ctx.store.setRows(rows().map((r) => (r.key === key ? { ...r, ...patch } : r)));

  const register = (key: string) => (el: HTMLElement) => {
    els.set(key, el);
    onCleanup(() => els.get(key) === el && els.delete(key));
  };

  /** Commit a new order with a FLIP from every block's current on-screen position. */
  const commit = (key: string, target: PartTarget, dragged?: { el: HTMLElement; velocity: number }) => {
    const before = new Map<string, number>();
    for (const [k, el] of els) before.set(k, el.getBoundingClientRect().top);
    void props.ctx.store.setRows(movePart(rows(), key, target)); // optimistic patch applies synchronously → DOM reorders now
    for (const el of els.values()) setInstant(el, { y: 0 });
    for (const [k, el] of els) {
      const delta = (before.get(k) ?? 0) - el.getBoundingClientRect().top;
      if (Math.abs(delta) < 0.5) continue;
      setInstant(el, { y: delta });
      if (dragged?.el === el) move(el, { y: 0 }, "momentum", dragged.velocity);
      else move(el, { y: 0 }, "default");
    }
  };

  /** Measure the list and prepare a drag of `key` (null if it can't move). */
  const begin = (key: string): Omit<Drag, "pointerId" | "startY" | "tracker"> | null => {
    const list = rows();
    const home = currentTarget(list, key);
    const ids = blocks();
    const blockEls = ids.map((b) => els.get(b));
    if (!home || blockEls.some((e) => !e)) return null;
    const boxes = blockEls.map((e) => ({ top: e!.offsetTop, height: e!.offsetHeight }));
    const from = ids.indexOf(key);
    const targets = partTargets(list, key);
    const landings = targets.map((t) => dropOffsets(boxes, from, insertionIndex(ids, list, key, t))[from]!);
    return {
      key,
      el: blockEls[from]!,
      blocks: ids,
      blockEls: blockEls as HTMLElement[],
      boxes,
      from,
      targets,
      landings,
      home,
      at: targets.findIndex((t) => sameTarget(t, home)),
      dy: 0,
      started: false,
    };
  };

  /** Open the gap at target `k`: every other block springs to its offset. */
  const openGap = (
    d: Pick<Drag, "blocks" | "blockEls" | "boxes" | "from" | "targets" | "key">,
    k: number,
    instant = false,
  ) => {
    const offsets = dropOffsets(d.boxes, d.from, insertionIndex(d.blocks, rows(), d.key, d.targets[k]!));
    d.blockEls.forEach(
      (el, i) =>
        i !== d.from &&
        (instant ? setInstant(el, { y: offsets[i]! }) : move(el, { y: offsets[i]! }, "default")),
    );
  };

  const nearest = (landings: number[], dy: number) =>
    landings.reduce((best, l, k) => (Math.abs(l - dy) < Math.abs(landings[best]! - dy) ? k : best), 0);

  const onPointerDown = (e: PointerEvent, key: string) => {
    const row = rowOf(key);
    if (!row?.movable || frozen() || e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button:not([data-grip]), [role=switch], input")) return;
    const d = begin(key);
    if (!d) return;
    drag = { ...d, pointerId: e.pointerId, startY: e.clientY, tracker: createVelocityTracker() };
    drag.tracker.push(e.clientY);
    d.el.setPointerCapture?.(e.pointerId);
  };

  const onPointerMove = (e: PointerEvent) => {
    const d = drag;
    if (!d || e.pointerId !== d.pointerId) return;
    const raw = e.clientY - d.startY;
    if (!d.started) {
      if (Math.abs(raw) < DRAG_SLOP) return;
      d.started = true;
      setDragging(d.key);
    }
    d.tracker.push(e.clientY);
    const min = Math.min(...d.landings);
    const max = Math.max(...d.landings);
    const h = d.boxes[d.from]!.height;
    d.dy = raw < min ? min + rubberband(raw - min, h) : raw > max ? max + rubberband(raw - max, h) : raw;
    setInstant(d.el, { y: d.dy });
    const k = nearest(d.landings, d.dy);
    if (k !== d.at) {
      d.at = k;
      openGap(d, k);
    }
  };

  const onPointerUp = (e: PointerEvent) => {
    const d = drag;
    if (!d || e.pointerId !== d.pointerId) return;
    drag = null;
    d.el.releasePointerCapture?.(e.pointerId);
    if (!d.started) return;
    setDragging(null);
    // The release is a sample too: holding still before letting go means no fling.
    if (e.type !== "pointercancel") d.tracker.push(e.clientY);
    const velocity = e.type === "pointercancel" ? 0 : d.tracker.velocity();
    const k = d.landings.indexOf(snapTarget(d.dy, velocity, d.landings));
    const target = d.targets[k];
    if (!target || sameTarget(target, d.home)) {
      // Back home: everyone returns, the dragged row carries its velocity.
      d.blockEls.forEach((el) => el !== d.el && move(el, { y: 0 }, "default"));
      move(d.el, { y: 0 }, "momentum", velocity);
      return;
    }
    commit(d.key, target, { el: d.el, velocity });
  };

  onCleanup(() => (drag = null));

  const keyboardMove = (e: KeyboardEvent, key: string) => {
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    const target = stepTarget(rows(), key, e.key === "ArrowUp" ? -1 : 1);
    if (!target) return;
    commit(key, target);
    queueMicrotask(() => els.get(key)?.querySelector<HTMLElement>("[data-grip]")?.focus());
  };

  // A page click found these parts: bring the first row into view (the view clears the highlight).
  createEffect(
    on(
      () => props.ctx.highlightKeys()[0],
      (key) => {
        if (key)
          els.get(key)?.scrollIntoView?.({ block: "nearest", behavior: reducedMotion() ? "auto" : "smooth" });
      },
    ),
  );

  // Deep link: a deterministic mid-drag frame.
  createEffect(() => {
    const spec = staticDrag();
    if (!spec || !rows().length) return;
    queueMicrotask(() => {
      const d = begin(spec.key);
      const main = els.get(MAIN_TEXT);
      const k = d ? d.targets.findIndex((t) => sameTarget(t, spec.target)) : -1;
      if (!d || !main || k < 0) return;
      setDragging(spec.key);
      setInstant(d.el, { y: spec.dy({ row: d.el, main }) });
      openGap(d, k, true);
      section?.scrollIntoView?.({ block: "end" });
    });
  });
  onCleanup(() => setStaticDrag(null));

  const row = (key: string) => () => rowOf(key)!;

  return (
    <section ref={section} class={s.section} aria-labelledby="fm-document-parts">
      <div class={s.header}>
        <h2 id="fm-document-parts" class={s.eyebrow}>
          {t("frontmatter.documentParts")}
        </h2>
        <Show when={rows().some((r) => r.movable)}>
          <span class={s.hint}>{t("frontmatter.dragToReorder")}</span>
        </Show>
      </div>
      <div class={s.list} role="list">
        <For each={blocks()}>
          {(key) => (
            <Switch
              fallback={
                <Show when={rowOf(key)}>
                  <PartRow key={key} row={row(key)} />
                </Show>
              }
            >
              <Match when={key === BEFORE_EYEBROW}>
                <div ref={register(key)} class={s.group} role="presentation">
                  <span class={s.groupLabel}>{t("frontmatter.beforeMainText")}</span>
                </div>
              </Match>
              <Match when={key === AFTER_EYEBROW}>
                <div
                  ref={register(key)}
                  class={s.group}
                  classList={{ [s.groupAfter!]: true }}
                  role="presentation"
                >
                  <span class={s.groupLabel}>{t("frontmatter.afterMainText")}</span>
                </div>
              </Match>
              <Match when={key === MAIN_TEXT}>
                <div ref={register(key)} class={s.main} role="listitem" data-row="main-text">
                  <span class={s.mainIcon} aria-hidden="true">
                    <BookOpenSmall />
                  </span>
                  <span class={s.mainLabel}>
                    {t("frontmatter.mainText")}{" "}
                    <span class={s.mainCount}>
                      · {chaptersLabel(props.ctx.store.form()?.chapter_count ?? 0)}
                    </span>
                  </span>
                  <span class={s.mainPages}>{props.ctx.mainTextPages()}</span>
                </div>
              </Match>
            </Switch>
          )}
        </For>
      </div>
    </section>
  );

  function PartRow(p: { key: string; row: () => FrontMatterRow }) {
    return (
      <div
        ref={register(p.key)}
        role="listitem"
        class={s.row}
        classList={{
          [s.off!]: !p.row().enabled,
          [s.movable!]: p.row().movable && !frozen(),
          [s.dragging!]: dragging() === p.key,
          [s.highlight!]: props.ctx.highlightKeys().includes(p.key),
        }}
        data-row={p.key}
        data-side={p.row().side}
        onPointerDown={(e) => onPointerDown(e, p.key)}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
      >
        <Show when={p.row().movable} fallback={<span class={s.gripSlot} aria-hidden="true" />}>
          <button
            type="button"
            data-grip
            class={s.grip}
            aria-label={`Move ${p.row().label} (${MOVE_KEYS})`}
            disabled={frozen()}
            onKeyDown={(e) => keyboardMove(e, p.key)}
          >
            <Grip />
          </button>
        </Show>
        <span class={s.label}>
          {p.row().label}
          <Show when={p.row().hint}>
            <Tooltip content={p.row().hint!}>
              <span class={s.info} role="img" tabIndex={0} aria-label={p.row().hint!}>
                <InfoSmall />
              </span>
            </Tooltip>
          </Show>
        </span>
        <Show when={p.row().languages}>
          <LanguageMenu
            row={p.row()}
            disabled={frozen()}
            onChange={(selected) => update(p.key, { languages: { ...p.row().languages!, selected } })}
          />
        </Show>
        <Show when={p.row().depth}>
          <DepthStepper
            row={p.row()}
            disabled={frozen()}
            onChange={(value) => update(p.key, { depth: { ...p.row().depth!, value } })}
          />
        </Show>
        <Toggle
          size="sm"
          checked={p.row().enabled}
          label={p.row().label}
          disabled={frozen()}
          onChange={(enabled) => update(p.key, { enabled })}
        />
      </div>
    );
  }
}

function LanguageMenu(props: {
  row: FrontMatterRow;
  disabled: boolean;
  onChange: (selected: string[]) => void;
}) {
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;
  const current = () => props.row.languages!.selected;
  const choices = () => languageChoices(props.row.languages!.options);
  return (
    <>
      <button
        ref={trigger}
        type="button"
        class={s.inline}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={`${props.row.label} languages: ${languagesLabel(current())}`}
        disabled={props.disabled}
        onClick={() => setOpen((o) => !o)}
      >
        {languagesLabel(current())}
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        width={160}
        label={`${props.row.label} languages`}
        items={choices().map((c) => ({
          id: c.join("+"),
          label: languagesLabel(c),
          checked: c.join("+") === current().join("+"),
        }))}
        onSelect={(id) => props.onChange(id.split("+"))}
      />
    </>
  );
}

function DepthStepper(props: { row: FrontMatterRow; disabled: boolean; onChange: (value: number) => void }) {
  const d = () => props.row.depth!;
  return (
    <div class={s.stepper} role="group" aria-label={t("frontmatter.depthGroup", { label: props.row.label })}>
      <button
        type="button"
        class={s.step}
        aria-label={t("frontmatter.decreaseDepth")}
        disabled={props.disabled || d().value <= d().min}
        onClick={() => props.onChange(d().value - 1)}
      >
        −
      </button>
      <span class={s.depth} aria-live="polite">
        {t("frontmatter.depth", { value: d().value })}
      </span>
      <button
        type="button"
        class={s.step}
        aria-label={t("frontmatter.increaseDepth")}
        disabled={props.disabled || d().value >= d().max}
        onClick={() => props.onChange(d().value + 1)}
      >
        +
      </button>
    </div>
  );
}
