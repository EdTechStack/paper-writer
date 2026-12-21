import { createSignal, onCleanup, onMount, Show, type JSX } from "solid-js";
import { ChevronDown, ChevronUpDownSmall } from "~/design/icons";
import { bindPress } from "~/design/motion";
import { t } from "~/i18n";
import { MenuPopover } from "./Menu";
import { cx } from "./lib/overlay";
import s from "./Select.module.css";

export type SelectOption<T extends string> = {
  value: T;
  label: string;
  subtitle?: string;
  icon?: JSX.Element;
  trailing?: JSX.Element;
  disabled?: boolean;
  comingSoon?: boolean;
};

export type SelectProps<T extends string> = {
  options: readonly SelectOption<T>[];
  value: T;
  onChange: (value: T) => void;
  /** Accessible name. */
  label: string;
  /**
   * `popup` white popup button 26 high (10A "JetBrains Mono ⌃⌄") · `inline`
   * bare value + chevron (00C "Template  Uni Münster ⌄").
   */
  variant?: "popup" | "inline";
  /** Mono value text (10A font select). */
  mono?: boolean;
  /** Extra content after the value in the trigger (e.g. an Unofficial pill). */
  adornment?: JSX.Element;
  disabled?: boolean;
  menuWidth?: number;
  class?: string;
};

/** Select = trigger + glass Menu popover (overview §7.5). */
export function Select<T extends string>(props: SelectProps<T>) {
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;
  onMount(() => onCleanup(bindPress(trigger, () => !!props.disabled)));
  const current = () => props.options.find((o) => o.value === props.value);
  const inline = () => props.variant === "inline";

  return (
    <>
      <button
        ref={trigger}
        type="button"
        class={cx(s.trigger, inline() ? s.inline : s.popup, props.mono && s.mono, props.class)}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={`${props.label}: ${current()?.label ?? ""}`}
        disabled={props.disabled}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <span class={s.value}>{current()?.label ?? t("common.choose")}</span>
        {props.adornment}
        <Show when={inline()} fallback={<ChevronUpDownSmall class={s.chevron} />}>
          <ChevronDown class={s.chevron} />
        </Show>
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement={inline() ? "bottom-end" : "bottom-start"}
        width={props.menuWidth ?? 240}
        label={props.label}
        items={props.options.map((o) => ({
          id: o.value,
          label: o.label,
          subtitle: o.subtitle,
          icon: o.icon,
          trailing: o.trailing,
          disabled: o.disabled,
          comingSoon: o.comingSoon,
          checked: o.value === props.value,
        }))}
        onSelect={(id) => props.onChange(id as T)}
      />
    </>
  );
}
