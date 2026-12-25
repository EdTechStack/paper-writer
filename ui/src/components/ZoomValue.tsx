/**
 * Zoom percentage in a pager pill ("110%"). Clicking it turns it into a field:
 * type a number ("150" or "150%"), ↩ applies, Esc or leaving the field cancels.
 * The owner clamps it to its own range (Reader 50–200 %, Paper pane 100–300 %,
 * Preview 50–400 %).
 */
import { createSignal, Show } from "solid-js";
import { cx } from "./lib/overlay";
import s from "./ZoomValue.module.css";

/** "150", "150%", " 87.5 % " → 150 / 87.5; `null` for anything that is not a positive number. */
export function parsePercent(v: string): number | null {
  const n = Number.parseFloat(v.replace(",", ".").replaceAll("%", "").trim());
  return Number.isFinite(n) && n > 0 ? n : null;
}

export function ZoomValue(props: {
  /** Shown value in percent. */
  percent: number;
  onSet: (percent: number) => void;
  label: string;
  class?: string;
}) {
  const [editing, setEditing] = createSignal(false);
  let input: HTMLInputElement | undefined;
  const open = () => {
    setEditing(true);
    queueMicrotask(() => {
      input?.focus();
      input?.select();
    });
  };
  const submit = () => {
    const p = parsePercent(input?.value ?? "");
    setEditing(false);
    if (p !== null) props.onSet(p);
  };
  return (
    <Show
      when={editing()}
      fallback={
        <button type="button" class={props.class} title={props.label} aria-label={`${props.label}: ${props.percent}%`} onClick={open}>
          {props.percent}%
        </button>
      }
    >
      <input
        ref={input}
        class={cx(s.input)}
        inputmode="decimal"
        aria-label={props.label}
        value={String(props.percent)}
        onKeyDown={(e) => {
          if (e.key === "Enter") submit();
          else if (e.key === "Escape") setEditing(false);
          e.stopPropagation();
        }}
        onBlur={() => setEditing(false)}
      />
    </Show>
  );
}
