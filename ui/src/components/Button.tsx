import { onCleanup, onMount, Show, splitProps, type JSX } from "solid-js";
import { bindPress } from "~/design/motion";
import { t } from "~/i18n";
import { ComingSoonPill } from "./Pill";
import { Spinner } from "./Spinner";
import { cx } from "./lib/overlay";
import s from "./Button.module.css";

export type ButtonVariant = "primary" | "secondary" | "plain" | "link" | "create";

export type ButtonProps = Omit<JSX.ButtonHTMLAttributes<HTMLButtonElement>, "disabled"> & {
  /**
   * `primary` accent pill · `secondary` white control pill · `plain` text button
   * · `link` inline text action (toast actions, "Show in Finder") ·
   * `create` 30 × 30 accent circle with a white "+" (needs `label`).
   */
  variant?: ButtonVariant;
  /** 30 control · 40 onboarding (280×40). */
  size?: 30 | 40;
  /** Link/plain color: accent (default for link), muted (`--c-text-3`), danger. */
  tone?: "accent" | "muted" | "danger";
  /** Accessible name and tooltip for icon-only variants (`create`). */
  label?: string;
  icon?: JSX.Element;
  trailing?: JSX.Element;
  /** Shows a spinner instead of the icon and blocks clicks (e.g. "Creating repository…"). */
  loading?: boolean;
  disabled?: boolean;
  /** Coming soon pattern (overview §7.6): disabled at 45% + COMING SOON pill. */
  comingSoon?: boolean;
  /** Stretch to the container width. */
  block?: boolean;
  width?: number;
};

/** Button (overview §7.5). Press feedback on pointer-down (scale 0.97). */
export function Button(props: ButtonProps) {
  const [local, rest] = splitProps(props, [
    "variant",
    "size",
    "tone",
    "label",
    "icon",
    "trailing",
    "loading",
    "disabled",
    "comingSoon",
    "block",
    "width",
    "class",
    "children",
    "type",
    "style",
    "onClick",
    "ref",
  ]);
  let ref!: HTMLButtonElement;
  const variant = () => local.variant ?? "primary";
  const inert = () => !!(local.disabled || local.comingSoon || local.loading);  onMount(() => onCleanup(bindPress(ref, inert)));

  const onClick: JSX.EventHandler<HTMLButtonElement, MouseEvent> = (e) => {
    if (inert()) {
      e.preventDefault();
      return;
    }
    const h = local.onClick;
    if (typeof h === "function") h(e);
    else if (Array.isArray(h)) h[0](h[1], e);
  };

  return (
    <button
      ref={(el) => {
        ref = el;
        (local.ref as ((el: HTMLButtonElement) => void) | undefined)?.(el);
      }}
      type={local.type ?? "button"}
      class={cx(
        s.button,
        s[variant()],
        s[`size${local.size ?? 30}`],
        local.tone && s[`tone-${local.tone}`],
        !!local.icon && s.withIcon,
        local.block && s.block,
        local.comingSoon && s.comingSoon,
        local.class,
      )}
      style={{ ...(local.width ? { width: `${local.width}px` } : {}), ...(local.style as JSX.CSSProperties) }}
      disabled={local.disabled}
      aria-label={local.label}
      aria-disabled={local.comingSoon || undefined}
      aria-busy={local.loading || undefined}
      title={local.label}
      onClick={onClick}
      {...rest}
    >
      <Show when={local.loading} fallback={local.icon}>
        <Spinner size={14} tone={variant() === "primary" ? "onAccent" : "accent"} label={t("common.working")} />
      </Show>
      <span class={s.label}>{local.children}</span>
      {local.trailing}
      <Show when={local.comingSoon}>
        <span class={s.pill}>
          <ComingSoonPill />
        </span>
      </Show>
    </button>
  );
}
