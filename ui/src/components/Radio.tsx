import { createEffect, For, on, onCleanup, onMount, Show, type JSX } from "solid-js";
import { bindPress, move, setInstant } from "~/design/motion";
import { ComingSoonPill } from "./Pill";
import { cx } from "./lib/overlay";
import s from "./Radio.module.css";

/**
 * Bare radio circle. 16 px (00C rows) or 20 px (11C/11E cards): unselected =
 * white with a 1.5 px `--c-text-5` ring; selected = accent fill with a white dot
 * that pops in with `spring.snappy`. Purely visual: the row/card owns the role.
 */
export function Radio(props: { checked: boolean; size?: 16 | 20; class?: string }) {
  let dot!: HTMLSpanElement;
  onMount(() => setInstant(dot, { scale: props.checked ? 1 : 0 }));
  createEffect(on(() => props.checked, (c) => move(dot, { scale: c ? 1 : 0 }, "snappy"), { defer: true }));
  return (
    <span class={cx(s.radio, (props.size ?? 16) === 20 && s.lg, props.checked && s.checked, props.class)} aria-hidden="true">
      <span ref={dot} class={s.dot} />
    </span>
  );
}

export type RadioOption<T extends string> = {
  value: T;
  title: string;
  /** Secondary line(s). */
  description?: JSX.Element;
  /** Inline after the title ("Recommended" text in 00C, a Pill in 11C/11E). */
  badge?: JSX.Element;
  /** Leading glyph before the title (11E GitHub mark / laptop). */
  icon?: JSX.Element;
  /** Extra content under the description (11C size line, 11E checklist). */
  extra?: JSX.Element;
  disabled?: boolean;
  /** Coming soon pattern (overview §7.6). */
  comingSoon?: boolean;
};

export type RadioGroupProps<T extends string> = {
  options: readonly RadioOption<T>[];
  value: T;
  onChange: (value: T) => void;
  label: string;
  /** `row` hairline-separated rows (00C "Write in") · `card` option cards (11C, 11E). */
  variant?: "row" | "card";
  class?: string;
};

/** Radio group with roving focus; arrow keys move the selection. */
export function RadioGroup<T extends string>(props: RadioGroupProps<T>) {
  const items = new Map<T, HTMLDivElement>();
  const enabled = () => props.options.filter((o) => !o.disabled && !o.comingSoon);

  const onKeyDown = (e: KeyboardEvent) => {
    const list = enabled();
    const i = list.findIndex((o) => o.value === props.value);
    let next: RadioOption<T> | undefined;
    if (e.key === "ArrowDown" || e.key === "ArrowRight") next = list[(i + 1) % list.length];
    else if (e.key === "ArrowUp" || e.key === "ArrowLeft") next = list[(i - 1 + list.length) % list.length];
    if (!next) return;
    e.preventDefault();
    props.onChange(next.value);
    items.get(next.value)?.focus();
  };

  return (
    <div
      role="radiogroup"
      aria-label={props.label}
      class={cx(props.variant === "card" ? s.cards : s.rows, props.class)}
      onKeyDown={onKeyDown}
    >
      <For each={props.options}>
        {(o) => (
          <RadioCard
            ref={(el) => items.set(o.value, el)}
            option={o}
            checked={o.value === props.value}
            variant={props.variant ?? "row"}
            tabIndex={o.value === props.value ? 0 : -1}
            onSelect={() => props.onChange(o.value)}
          />
        )}
      </For>
    </div>
  );
}

export type RadioCardProps<T extends string> = {
  option: RadioOption<T>;
  checked: boolean;
  onSelect: () => void;
  variant?: "row" | "card";
  tabIndex?: number;
  ref?: (el: HTMLDivElement) => void;
};

/** One option: an option card (11C) or a radio row (00C). Usually rendered by RadioGroup. */
export function RadioCard<T extends string>(props: RadioCardProps<T>) {
  const inert = () => !!(props.option.disabled || props.option.comingSoon);
  const card = () => props.variant === "card";
  const select = () => !inert() && props.onSelect();
  let el!: HTMLDivElement;
  onMount(() => onCleanup(bindPress(el, () => inert())));
  return (
    <div
      ref={(node) => {
        el = node;
        props.ref?.(node);
      }}
      role="radio"
      aria-checked={props.checked}
      aria-disabled={inert() || undefined}
      tabIndex={inert() ? -1 : (props.tabIndex ?? 0)}
      class={cx(card() ? s.card : s.row, props.checked && s.selected, inert() && s.inert)}
      onClick={select}
      onKeyDown={(e) => (e.key === " " || e.key === "Enter") && (e.preventDefault(), select())}
    >
      <Radio checked={props.checked} size={card() ? 20 : 16} class={s.control} />
      <div class={s.body}>
        <div class={s.titleRow}>
          {props.option.icon}
          <span class={s.title}>{props.option.title}</span>
          {props.option.badge}
          <Show when={props.option.comingSoon}>
            <span class={s.pill}>
              <ComingSoonPill />
            </span>
          </Show>
        </div>
        <Show when={props.option.description}>
          <div class={s.description}>{props.option.description}</div>
        </Show>
        {props.option.extra}
      </div>
    </div>
  );
}
