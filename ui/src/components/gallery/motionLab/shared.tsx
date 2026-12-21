/**
 * Shared Lab furniture (dev only, Issue 5b gate 2). One card per catalogue row:
 * code badge, plain-words title, the mini fixture and its trigger buttons.
 */
import { Show, onCleanup, onMount, type JSX } from "solid-js";
import { bindPress, enterPopover, exitPopover } from "~/design/motion";
import { createPresence } from "~/components/lib/presence";
import { cx } from "~/components/lib/overlay";
import s from "../MotionLab.module.css";

export function Row(props: {
  code: string;
  title: string;
  note?: string;
  wide?: boolean;
  children?: JSX.Element;
  actions?: JSX.Element;
}) {
  return (
    <article data-motion-row={props.code} class={cx(s.card, props.wide && s.wide)}>
      <header class={s.cardHead}>
        <span class={s.code}>{props.code}</span>
        <span class={s.cardTitle}>{props.title}</span>
      </header>
      <Show when={props.note}>
        <p class={s.note}>{props.note}</p>
      </Show>
      <Show when={props.children}>
        <div class={s.fixture}>{props.children}</div>
      </Show>
      <Show when={props.actions}>
        <div class={s.actions}>{props.actions}</div>
      </Show>
    </article>
  );
}

/** Compact trigger used inside fixtures (real `Button` is 30 px and too tall for 37 rows). */
export function Chip(props: {
  children: JSX.Element;
  onClick?: () => void;
  on?: boolean;
  disabled?: boolean;
  label?: string;
}) {
  return (
    <button
      type="button"
      class={cx(s.chip, props.on && s.chipOn)}
      aria-label={props.label}
      aria-pressed={props.on}
      disabled={props.disabled}
      onClick={() => props.onClick?.()}
    >
      {props.children}
    </button>
  );
}

/** A floating bar / action that enters and leaves along the same path (B6, A5). */
export function PresenceBox(props: { open: boolean; class?: string; children: JSX.Element }) {
  const presence = createPresence(() => props.open, { enter: enterPopover, exit: exitPopover });
  return (
    <Show when={presence.mounted()}>
      <div ref={presence.ref} class={props.class}>
        {props.children}
      </div>
    </Show>
  );
}

/** A mini app window: title bar + optional sidebar + body. */
export function MiniWindow(props: {
  title?: JSX.Element;
  side?: JSX.Element;
  children: JSX.Element;
  class?: string;
  bar?: JSX.Element;
}) {
  return (
    <div class={cx(s.mini, props.class)}>
      <div class={s.miniBar}>
        <span class={s.traffic}>
          <i /> <i /> <i />
        </span>
        <div class={s.miniTitle}>{props.title}</div>
        <span class={s.miniBarEnd}>{props.bar}</span>
      </div>
      <div class={s.miniBody}>
        <Show when={props.side}>
          <div class={s.miniSide}>{props.side}</div>
        </Show>
        <div class={s.miniMain}>{props.children}</div>
      </div>
    </div>
  );
}

export function Line(props: { w?: string }) {
  return <span class={s.line} style={{ width: props.w ?? "100%" }} />;
}

/** A press target that is not a component (card row, tile). Scale 0.97 on press. */
export function PressCard(props: { children: JSX.Element; class?: string; onClick?: () => void }) {
  let ref!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(ref)));
  return (
    <button ref={ref} type="button" class={cx(s.pressCard, props.class)} onClick={() => props.onClick?.()}>
      {props.children}
    </button>
  );
}
