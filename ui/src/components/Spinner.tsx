import { cx } from "./lib/overlay";
import { t } from "~/i18n";
import s from "./Spinner.module.css";

export type SpinnerProps = {
  /** Rendered size in px (Paper: 20 in 11D rows). */
  size?: number;
  /** `accent` (11D), `onAccent` (inside primary buttons), `muted`. */
  tone?: "accent" | "onAccent" | "muted";
  label?: string;
  class?: string;
};

/** Arc spinner (11D "in progress"). Decorative loop, transform-only. */
export function Spinner(props: SpinnerProps) {
  const size = () => props.size ?? 20;
  return (
    <svg
      class={cx(s.spinner, props.tone && props.tone !== "accent" && s[props.tone], props.class)}
      width={size()}
      height={size()}
      viewBox="0 0 20 20"
      fill="none"
      role="status"
      aria-label={props.label ?? t("common.loading")}
    >
      <circle class={s.track} cx="10" cy="10" r="8" stroke-width="2" />
      <path class={s.arc} d="M10 2a8 8 0 0 1 8 8" stroke-width="2" stroke-linecap="round" />
    </svg>
  );
}
