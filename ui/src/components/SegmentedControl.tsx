import { createEffect, For, on, onCleanup, onMount, Show, type JSX } from "solid-js";
import { bindPress, move, setInstant } from "~/design/motion";
import { zoomed } from "~/design/zoom";
import { ComingSoonPill } from "./Pill";
import { cx } from "./lib/overlay";
import s from "./SegmentedControl.module.css";

export type SegmentOption<T extends string> = {
  value: T;
  label?: string;
  icon?: JSX.Element;
  /** Required for icon-only segments. */
  ariaLabel?: string;
  disabled?: boolean;
  comingSoon?: boolean;
  /** Muted count after the label (07A "All 46"). */
  count?: number | string;
};

export type SegmentedVariant = "toolbar" | "form" | "compact" | "settings" | "sheet" | "mini";

export type SegmentedControlProps<T extends string> = {
  options: readonly SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  /** Accessible name of the group. */
  label: string;
  /**
   * `toolbar` 30 px pill (00B sort, 03A right pane) · `form` 40 px radius 10,
   * equal segments (11B) · `compact` 32 px radius 9 (11F visibility) ·
   * `settings` 28 px pill (10A rows).
   */
  variant?: SegmentedVariant;
  class?: string;
  style?: JSX.CSSProperties;
};

/**
 * Segmented control (overview §7.5): ONE white thumb that slides between
 * segments with `spring.default`; arrow keys / Home / End move the selection
 * (roving tabindex, `role="radiogroup"`).
 */
export function SegmentedControl<T extends string>(props: SegmentedControlProps<T>) {
  let root!: HTMLDivElement;
  let thumb!: HTMLDivElement;
  const buttons = new Map<T, HTMLButtonElement>();

  const enabled = () => props.options.filter((o) => !o.disabled && !o.comingSoon);

  const measure = () => {
    const btn = buttons.get(props.value);
    if (!btn) return null;
    return { left: btn.offsetLeft, width: btn.offsetWidth };
  };
  const place = (animated: boolean) => {
    const m = measure();
    if (!m) {
      thumb.style.opacity = "0";
      return;
    }
    thumb.style.opacity = "1";
    // `left` (layout) rather than `x`: WebKit scales transforms by the UI zoom.
    // `offsetLeft` is in unzoomed layout units, `left` paints zoomed.
    const to = { left: `${zoomed(m.left)}px`, width: `${m.width}px` };
    if (animated) move(thumb, to, "default");
    else setInstant(thumb, to);
  };

  onMount(() => {
    place(false);
    // Fonts/labels can change segment widths after mount: re-measure without animating.
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => place(false));
    ro.observe(root);
    onCleanup(() => ro.disconnect());
  });
  createEffect(
    on(
      () => props.value,
      () => place(true),
      { defer: true },
    ),
  );

  const select = (value: T, focus: boolean) => {
    if (value !== props.value) props.onChange(value);
    if (focus) buttons.get(value)?.focus();
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const list = enabled();
    const i = list.findIndex((o) => o.value === props.value);
    let next: SegmentOption<T> | undefined;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") next = list[Math.min(list.length - 1, i + 1)];
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") next = list[Math.max(0, i - 1)];
    else if (e.key === "Home") next = list[0];
    else if (e.key === "End") next = list[list.length - 1];
    if (!next) return;
    e.preventDefault();
    select(next.value, true);
  };

  return (
    <div
      ref={root}
      role="radiogroup"
      aria-label={props.label}
      class={cx(s.track, s[props.variant ?? "toolbar"], props.class)}
      style={props.style}
      onKeyDown={onKeyDown}
    >
      <div ref={thumb} class={s.thumb} aria-hidden="true" />
      <For each={props.options}>
        {(o) => {
          const selected = () => o.value === props.value;
          const inert = () => !!(o.disabled || o.comingSoon);
          let bound = false;
          return (
            <button
              ref={(el) => {
                buttons.set(o.value, el);
                if (!bound) {
                  bound = true;
                  onCleanup(bindPress(el, () => inert()));
                }
              }}
              type="button"
              role="radio"
              aria-checked={selected()}
              aria-label={o.ariaLabel}
              aria-disabled={inert() || undefined}
              tabIndex={selected() ? 0 : -1}
              class={cx(s.segment, selected() && s.selected, !o.label && s.iconOnly, inert() && s.inert)}
              onClick={() => !inert() && select(o.value, false)}
            >
              {o.icon}
              <Show when={o.label}>
                <span class={s.label} data-text={o.label}>
                  {o.label}
                </span>
              </Show>
              <Show when={o.count != null}>
                <span class={s.count}>{o.count}</span>
              </Show>
              <Show when={o.comingSoon}>
                <ComingSoonPill />
              </Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}
