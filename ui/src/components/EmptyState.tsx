import { Show, type JSX } from "solid-js";
import { cx } from "./lib/overlay";
import s from "./EmptyState.module.css";

export type EmptyStateProps = {
  /** Optional glyph in a soft accent tile. */
  icon?: JSX.Element;
  title?: string;
  /** 13 px muted text (overview §1.3 "Empty states"). */
  message: JSX.Element;
  /** One primary action. */
  action?: JSX.Element;
  /** `inline` inside a pane · `hero` big centered (no projects yet). */
  size?: "inline" | "hero";
  class?: string;
};

/** Centered empty state: optional icon, title, muted message, one action. */
export function EmptyState(props: EmptyStateProps) {
  return (
    <div class={cx(s.empty, props.size === "hero" && s.hero, props.class)} role="status">
      <Show when={props.icon}>
        <span class={s.icon}>{props.icon}</span>
      </Show>
      <Show when={props.title}>
        <div class={s.title}>{props.title}</div>
      </Show>
      <div class={s.message}>{props.message}</div>
      <Show when={props.action}>
        <div class={s.action}>{props.action}</div>
      </Show>
    </div>
  );
}
