import { createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { bindPress, move, setInstant } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./Toggle.module.css";

export type ToggleProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Accessible name (or use `labelledBy`). */
  label?: string;
  labelledBy?: string;
  disabled?: boolean;
  /** `md` 38×22 (11F, overview) · `sm` 34×20 (10A settings rows). */
  size?: "md" | "sm";
  class?: string;
};

const DIM = {
  md: { track: 38, pad: 2, knob: 18, stretched: 24 },
  sm: { track: 34, pad: 2, knob: 16, stretched: 21 },
} as const;

/**
 * Switch (overview §7.5): green when on; the knob slides with `spring.snappy`
 * and stretches while pressed (Apple detail), growing toward the travel side.
 */
export function Toggle(props: ToggleProps) {
  let knob!: HTMLSpanElement;
  let button!: HTMLButtonElement;
  const [pressed, setPressed] = createSignal(false);
  const dim = () => DIM[props.size ?? "md"];

  const target = () => {
    const d = dim();
    const w = pressed() ? d.stretched : d.knob;
    const inner = d.track - d.pad * 2;
    return { x: props.checked ? inner - w : 0, width: `${w}px` };
  };

  onMount(() => setInstant(knob, target()));
  onMount(() => onCleanup(bindPress(button, () => !!props.disabled)));
  createEffect(on([() => props.checked, pressed, dim], () => move(knob, target(), "snappy"), { defer: true }));

  const toggle = () => {
    if (!props.disabled) props.onChange(!props.checked);
  };

  return (
    <button
      ref={button}
      type="button"
      role="switch"
      aria-checked={props.checked}
      aria-label={props.label}
      aria-labelledby={props.labelledBy}
      disabled={props.disabled}
      class={cx(s.toggle, props.size === "sm" && s.sm, props.checked && s.on, props.class)}
      onPointerDown={(e) => e.button === 0 && !props.disabled && setPressed(true)}
      onPointerUp={() => setPressed(false)}
      onPointerLeave={() => setPressed(false)}
      onPointerCancel={() => setPressed(false)}
      onClick={toggle}
    >
      <span ref={knob} class={s.knob} />
    </button>
  );
}
