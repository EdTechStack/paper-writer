import { createEffect, on, onCleanup, onMount, Show, type JSX } from "solid-js";
import { CheckBold } from "~/design/icons";
import { bindPress, move, setInstant } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./Checkbox.module.css";

export type CheckboxProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Visible label (clickable). Without it, pass `ariaLabel`. */
  children?: JSX.Element;
  ariaLabel?: string;
  disabled?: boolean;
  class?: string;
};

/**
 * Checkbox (not drawn in Paper; follows the Radio language): 16 px, radius 4,
 * accent fill with a white check when on.
 */
export function Checkbox(props: CheckboxProps) {
  let mark!: HTMLSpanElement;
  let box!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(box, () => !!props.disabled)));
  onMount(() => setInstant(mark, { scale: props.checked ? 1 : 0.5, opacity: props.checked ? 1 : 0 }));
  createEffect(
    on(
      () => props.checked,
      (c) => move(mark, { scale: c ? 1 : 0.5, opacity: c ? 1 : 0 }, "snappy"),
      { defer: true },
    ),
  );
  const toggle = () => !props.disabled && props.onChange(!props.checked);
  return (
    <label class={cx(s.wrap, props.disabled && s.disabled, props.class)}>
      <button
        ref={box}
        type="button"
        role="checkbox"
        aria-checked={props.checked}
        aria-label={props.ariaLabel}
        disabled={props.disabled}
        class={cx(s.box, props.checked && s.checked)}
        onClick={toggle}
      >
        <span ref={mark} class={s.mark}>
          <CheckBold size={10} strokeWidth={1.9} color="var(--c-bg)" />
        </span>
      </button>
      <Show when={props.children}>
        <span class={s.label}>{props.children}</span>
      </Show>
    </label>
  );
}
