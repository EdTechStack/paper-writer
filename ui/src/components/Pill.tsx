import { Show, splitProps, type JSX } from "solid-js";
import { t } from "~/i18n";
import { cx } from "./lib/overlay";
import { Tooltip } from "./Tooltip";
import s from "./Pill.module.css";

export type PillTone = "accent" | "accent-solid" | "accent-outline" | "neutral" | "success" | "warning" | "danger";
export type PillShape = "pill" | "pill-md" | "chip" | "tag" | "status";

export type PillProps = {
  tone?: PillTone;
  /**
   * `pill` 20 px ("Recommended", "Free"), `pill-md` 24 px (11B match chip),
   * `chip` (00B kind/engine), `tag` (00D mono tags), `status` (00B "✓ Submitted").
   */
  shape?: PillShape;
  mono?: boolean;
  icon?: JSX.Element;
  class?: string;
  children: JSX.Element;
} & Omit<JSX.HTMLAttributes<HTMLSpanElement>, "children">;

/** Badge / Pill (overview §7.5). */
export function Pill(props: PillProps) {
  const [local, rest] = splitProps(props, ["tone", "shape", "mono", "icon", "class", "children"]);
  return (
    <span
      class={cx(
        s.pill,
        s[`shape-${local.shape ?? "pill"}`],
        s[`tone-${local.tone ?? "accent"}`],
        local.mono && s.mono,
        local.class,
      )}
      {...rest}
    >
      {local.icon}
      {local.children}
    </span>
  );
}

/** Alias: some designs call these badges. */
export const Badge = Pill;

export const COMING_SOON_TOOLTIP = t("common.comingSoonTooltip");

/** COMING SOON pill with the LaTeX tooltip (overview §7.6). */
export function ComingSoonPill(props: { tooltip?: string; class?: string }) {
  return (
    <Tooltip content={props.tooltip ?? COMING_SOON_TOOLTIP}>
      <span class={cx(s.comingSoon, props.class)}>{t("common.comingSoon")}</span>
    </Tooltip>
  );
}

export const UNOFFICIAL_DISCLAIMER = t("common.unofficialDisclaimer");

/** "Unofficial" pill for community templates (overview §1.4), with the disclaimer tooltip. */
export function UnofficialPill(props: { disclaimer?: string | null; class?: string }) {
  return (
    <Tooltip content={props.disclaimer ?? UNOFFICIAL_DISCLAIMER}>
      <Pill shape="tag" tone="neutral" class={props.class}>
        {t("common.unofficial")}
      </Pill>
    </Tooltip>
  );
}

/** Optional trailing slot helper: renders the Coming soon pill when `when` is true. */
export function ComingSoonIf(props: { when?: boolean }) {
  return (
    <Show when={props.when}>
      <ComingSoonPill />
    </Show>
  );
}
