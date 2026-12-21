import { createEffect, createSignal, For, Match, on, onCleanup, onMount, Show, Switch, untrack, type JSX } from "solid-js";
import { createStore, produce } from "solid-js/store";
import { Portal } from "solid-js/web";
import { CheckCircleFilled, Info } from "~/design/icons";
import {
  bindPress,
  createVelocityTracker,
  drawCheck,
  enterToast,
  exitToast,
  flip,
  move,
  project,
  rubberband,
  setInstant,
  Swap,
} from "~/design/motion";
import { t } from "~/i18n";
import { cx, overlayRoot } from "./lib/overlay";
import s from "./Toast.module.css";

export type ToastAction = { label: string; onClick: () => void };

export type ToastOptions = {
  title: string;
  /** Second line, e.g. "PDF/A-2b validated · 42 pages". */
  meta?: string;
  /** Leading icon: success check (09B), info, error, or custom JSX. */
  tone?: "success" | "info" | "error";
  icon?: JSX.Element;
  /** Link-button actions ("Show in Finder", "Open"); the first is emphasized. */
  actions?: ToastAction[];
  /** Top-right timestamp (09B: "now"). */
  timestamp?: string;
  /** Auto-dismiss after ms (default 5000, rule 11). `null` keeps it until dismissed. */
  duration?: number | null;
};

type Item = ToastOptions & { id: string; leaving: boolean };

const [items, setItems] = createStore<Item[]>([]);
let seq = 0;

/**
 * Imperative toast API (overview §8 rule 11). Mount `<ToastHost />` once (the
 * shell does). `toast.show({...})` returns an id for `toast.dismiss(id)`.
 */
export const toast = {
  show(opts: ToastOptions): string {
    seq += 1;
    const id = `toast-${seq}`;
    setItems(produce((l) => void l.push({ ...opts, id, leaving: false })));
    return id;
  },
  /** Change a visible toast in place (progress → result, 09B). A new `duration` restarts its timer. */
  update(id: string, patch: Partial<ToastOptions>) {
    setItems((t) => t.id === id, patch);
  },
  dismiss(id: string) {
    setItems((t) => t.id === id, "leaving", true);
  },
  clear() {
    setItems(() => true, "leaving", true);
  },
  /** Current toasts (read-only, for tests). */
  list: () => items,
};

function remove(id: string) {
  const host = hostEl;
  if (!host) {
    setItems((l) => l.filter((t) => t.id !== id));
    return;
  }
  // A12: the toasts below glide up into the freed slot (FLIP).
  void flip(host, () => setItems((l) => l.filter((t) => t.id !== id)));
}

/** The mounted stack (FLIP container). */
let hostEl: HTMLDivElement | undefined;

/** Bottom-right stack of toasts (24 px from the window edges, 09B). */
export function ToastHost() {
  return (
    <Portal mount={overlayRoot()}>
      <div
        ref={(el) => (hostEl = el)}
        class={s.host}
        role="region"
        aria-label={t("common.notifications")}
        data-overlay-layer
      >
        <For each={items}>{(item) => <ToastCard item={item} />}</For>
      </div>
    </Portal>
  );
}

function ToastCard(props: { item: Item }) {
  let el!: HTMLDivElement;
  let iconEl!: HTMLSpanElement;
  const [hover, setHover] = createSignal(false);
  const [dragging, setDragging] = createSignal(false);
  let remaining = untrack(() => (props.item.duration === undefined ? 5000 : props.item.duration));
  let started = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const stopTimer = () => {
    if (timer !== undefined && remaining !== null) remaining -= performance.now() - started;
    clearTimeout(timer);
    timer = undefined;
  };
  const startTimer = () => {
    if (remaining === null || timer !== undefined) return;
    started = performance.now();
    timer = setTimeout(() => toast.dismiss(props.item.id), Math.max(0, remaining));
  };

  onMount(() => {
    enterToast(el);
    startTimer();
    // D3: the success check draws itself in (instant mode lands on the end state).
    if (!props.item.icon && (!props.item.tone || props.item.tone === "success")) {
      const svg = iconEl.querySelector("svg");
      if (svg) drawCheck(svg);
    }
  });
  onCleanup(() => clearTimeout(timer));

  // `toast.update` with a new duration (e.g. a sticky progress toast that finished).
  createEffect(
    on(
      () => props.item.duration,
      (d) => {
        clearTimeout(timer);
        timer = undefined;
        remaining = d === undefined ? 5000 : d;
        if (!hover() && !dragging()) startTimer();
      },
      { defer: true },
    ),
  );

  // Pause on hover / while dragging (rule 11).
  createEffect(() => (hover() || dragging() ? stopTimer() : startTimer()));

  createEffect(() => {
    if (!props.item.leaving) return;
    clearTimeout(timer);
    exitToast(el).finished.then(() => remove(props.item.id));
  });

  // Swipe right to dismiss, with velocity hand-off; resistance to the left.
  const tracker = createVelocityTracker();
  let startX = 0;
  let dx = 0;
  const onPointerDown = (e: PointerEvent) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    el.setPointerCapture(e.pointerId);
    startX = e.clientX;
    dx = 0;
    tracker.reset();
    tracker.push(0);
    setDragging(true);
  };
  const onPointerMove = (e: PointerEvent) => {
    if (!dragging()) return;
    dx = e.clientX - startX;
    tracker.push(dx);
    const width = el.getBoundingClientRect().width || el.offsetWidth;
    const shown = dx < 0 ? rubberband(dx, width) : dx;
    setInstant(el, { x: shown });
  };
  const onPointerUp = () => {
    if (!dragging()) return;
    setDragging(false);
    const v = tracker.velocity();
    const width = el.getBoundingClientRect().width || el.offsetWidth;
    if (dx + project(v) > width * 0.5) {
      clearTimeout(timer);
      exitToast(el, { x: width + 48, velocity: v }).finished.then(() => remove(props.item.id));
    } else {
      move(el, { x: 0 }, Math.abs(v) > 200 ? "momentum" : "default", v);
    }
  };

  return (
    <div
      ref={el}
      class={s.toast}
      role="status"
      aria-live="polite"
      data-flip-key={props.item.id}
      onPointerEnter={() => setHover(true)}
      onPointerLeave={() => setHover(false)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
    >
      <span ref={iconEl} class={s.icon}>
        <Switch fallback={<CheckCircleFilled color="var(--c-success)" />}>
          <Match when={props.item.icon}>{props.item.icon}</Match>
          <Match when={props.item.tone === "info"}>
            <Info size={28} color="var(--c-accent)" />
          </Match>
          <Match when={props.item.tone === "error"}>
            <span class={s.error}>!</span>
          </Match>
        </Switch>
      </span>
      <div class={s.body}>
        <div class={s.head}>
          <span class={s.title}>
            {/* A12: in-place updates cross-fade their text. */}
            <Swap key={props.item.title} class={s.textSwap}>
              {() => props.item.title}
            </Swap>
          </span>
          <Show when={props.item.timestamp}>
            <span class={s.time}>{props.item.timestamp}</span>
          </Show>
        </div>
        <Show when={props.item.meta}>
          <span class={s.meta}>
            <Swap key={props.item.meta ?? ""} class={s.textSwap}>
              {() => props.item.meta}
            </Swap>
          </span>
        </Show>
        <Show when={props.item.actions?.length}>
          <div class={s.actions}>
            <For each={props.item.actions}>
              {(a, i) => (
                <button
                  ref={(el) => onCleanup(bindPress(el))}
                  type="button"
                  class={cx(s.action, i() === 0 && s.strong)}
                  onClick={() => {
                    a.onClick();
                    toast.dismiss(props.item.id);
                  }}
                >
                  {a.label}
                </button>
              )}
            </For>
          </div>
        </Show>
      </div>
    </div>
  );
}
