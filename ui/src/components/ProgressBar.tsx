import { createEffect, on, onCleanup, onMount, type JSX } from "solid-js";
import { fadeTo, move, setInstant } from "~/design/motion";
import { cx } from "./lib/overlay";
import s from "./ProgressBar.module.css";

export type ProgressBarProps = {
  /** 0…1. Omit (or set `indeterminate`) for the sweeping loader (00A). */
  value?: number;
  indeterminate?: boolean;
  /** Bar height: 3 (overview default, 00A), 4 (11D rows). */
  height?: 3 | 4;
  /** `track` = `--c-track`, `row` = `--c-progress-track` (11D). */
  track?: "track" | "row";
  label?: string;
  class?: string;
  style?: JSX.CSSProperties;
};

/**
 * Thin progress bar (overview §7.5). The fill moves with `spring.snappy` via a
 * transform (never width), so updates are interruptible and cheap. D5: a
 * determinate value never jumps backwards; when it reaches done it fades out
 * after 400 ms (only when it actually finished while mounted).
 */
export function ProgressBar(props: ProgressBarProps) {
  let fill!: HTMLDivElement;
  let bar!: HTMLDivElement;
  const indeterminate = () => props.indeterminate || props.value === undefined;
  const pct = () => Math.min(1, Math.max(0, props.value ?? 0));
  const target = () => ({ x: `${(pct() - 1) * 100}%` });
  let shown = Math.min(1, Math.max(0, props.value ?? 0));
  let finished = props.value !== undefined && shown >= 1;
  let timer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => !indeterminate() && setInstant(fill, target()));
  onCleanup(() => clearTimeout(timer));
  createEffect(
    on(pct, (value) => {
      if (indeterminate()) return;
      const next = Math.max(shown, value);
      const justFinished = !finished && next >= 1;
      shown = next;
      move(fill, { x: `${(next - 1) * 100}%` }, "snappy");
      if (justFinished) {
        finished = true;
        timer = setTimeout(() => fadeTo(bar, { opacity: 0 }, "base"), 400);
      }
    }, { defer: true }),
  );

  return (
    <div
      ref={bar}
      class={cx(s.bar, props.track === "row" && s.row, indeterminate() && s.indeterminate, props.class)}
      style={{ height: `${props.height ?? 3}px`, ...props.style }}
      role="progressbar"
      aria-label={props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={indeterminate() ? undefined : Math.round(pct() * 100)}
    >
      <div ref={fill} class={s.fill} />
    </div>
  );
}
