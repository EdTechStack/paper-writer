import { createEffect, For, on } from "solid-js";
import { move, setInstant } from "~/design/motion";
import { t } from "~/i18n";
import { cx } from "./lib/overlay";
import s from "./ProgressDots.module.css";

export type ProgressDotsProps = {
  count: number;
  /** 0-based active index. */
  index: number;
  /** `steps` onboarding dots 6→18 (11A–11G), `pager` 5→18 (03A page pill). */
  variant?: "steps" | "pager";
  label?: string;
  class?: string;
};

/**
 * Step dots. The active dot morphs its width with `spring.default` (overview
 * §8 rule 5); colors cross-fade.
 */
export function ProgressDots(props: ProgressDotsProps) {
  const dots: HTMLDivElement[] = [];
  const small = () => (props.variant === "pager" ? 5 : 6);

  createEffect(
    on(
      () => props.index,
      (index, prev) => {
        dots.forEach((d, i) => {
          const to = { width: `${i === index ? 18 : small()}px` };
          if (prev === undefined) setInstant(d, to);
          else move(d, to);
        });
      },
    ),
  );

  return (
    <div
      class={cx(s.dots, props.variant === "pager" && s.pager, props.class)}
      role="progressbar"
      aria-label={props.label ?? t("common.progress")}
      aria-valuemin={1}
      aria-valuemax={props.count}
      aria-valuenow={props.index + 1}
    >
      <For each={Array.from({ length: props.count })}>
        {(_, i) => <div ref={(el) => (dots[i()] = el)} class={cx(s.dot, i() === props.index && s.active)} />}
      </For>
    </div>
  );
}
