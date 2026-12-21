import { type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { cx } from "./lib/overlay";
import s from "./Eyebrow.module.css";

export type EyebrowProps = {
  /**
   * `mono` UI 10.5 +0.08em (RESEARCH, CONTINUE WHERE YOU LEFT OFF),
   * `system` 11/500 +0.06em (10A sections), `sheet` 11/510 +0.08em (00C header),
   * `strong` 11/590 +0.06em (11G).
   */
  variant?: "mono" | "system" | "sheet" | "strong";
  as?: "div" | "h2" | "h3" | "h4" | "span";
  id?: string;
  class?: string;
  children: JSX.Element;
};

/** Section label (overview §7.2 "Eyebrow"). */
export function Eyebrow(props: EyebrowProps) {
  return (
    <Dynamic component={props.as ?? "div"} id={props.id} class={cx(s[props.variant ?? "mono"], props.class)}>
      {props.children}
    </Dynamic>
  );
}
