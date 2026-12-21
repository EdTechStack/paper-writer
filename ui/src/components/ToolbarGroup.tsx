import { Dynamic } from "solid-js/web";
import { createEffect, on, onCleanup, onMount, Index, type JSX } from "solid-js";
import { move, setInstant } from "~/design/motion";
import { zoomed } from "~/design/zoom";
import { Tooltip } from "./Tooltip";
import { cx } from "./lib/overlay";
import s from "./ToolbarGroup.module.css";

/** Toolbar glyph renderer; `filled` is the selected/toggled-on twin (C3). */
export type ToolbarGroupIcon = (props: { filled?: boolean; size?: number }) => JSX.Element;

export type ToolbarGroupItem = {
  id: string;
  icon: ToolbarGroupIcon;
  /** Visible in the tooltip and used as the accessible name. */
  label: string;
  /** Shortcut hint appended to the tooltip ("⌘1"). */
  shortcut?: string;
  /** Toggled on: white segment + filled glyph. */
  on?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  /** The segment button (e.g. as a menu anchor). */
  buttonRef?: (el: HTMLButtonElement) => void;
};

/**
 * Icon-only toggle group (05a rule 3): 30 high, 32×26 segments, radius 15,
 * `--c-fill-segmented` track. On = white segment + filled glyph. The name lives
 * in the tooltip / `aria-label`, never as text.
 *
 * A6: the white on-segment slides to the first active item like
 * `SegmentedControl`'s thumb; extra non-exclusive toggles keep a faded-in fill.
 * The glyph switches outline ⇄ filled in place (no twin, no press scale: the
 * thumb is a separate layer and a scaled segment drifted off it).
 */
export function ToolbarGroup(props: { label?: string; class?: string; items: readonly ToolbarGroupItem[] }) {
  let root!: HTMLDivElement;
  let thumb!: HTMLSpanElement;
  const buttons = new Map<string, HTMLButtonElement>();
  const activeId = () => props.items.find((item) => item.on)?.id;

  const place = (animated: boolean) => {
    const el = activeId() ? buttons.get(activeId()!) : undefined;
    if (!el) {
      thumb.style.opacity = "0";
      return;
    }
    const to = { left: `${zoomed(el.offsetLeft)}px`, width: `${el.offsetWidth}px` };
    thumb.style.opacity = "1";
    if (animated) move(thumb, to, "default");
    else setInstant(thumb, to);
  };

  onMount(() => {
    place(false);
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => place(false));
    ro.observe(root);
    onCleanup(() => ro.disconnect());
  });
  createEffect(on(activeId, () => place(true), { defer: true }));

  return (
    <div
      ref={root}
      role="group"
      aria-label={props.label}
      class={cx(s.group, !!activeId() && s.withThumb, props.class)}
    >
      <span ref={thumb} class={s.thumb} aria-hidden="true" />
      {/* Keyed by position, not object identity: callers rebuild item objects on
          every toggle, and re-creating the buttons would drop focus and menu anchors. */}
      <Index each={props.items}>
        {(item) => {
          const name = () => (item().shortcut ? `${item().label} ${item().shortcut}` : item().label);
          return (
            <Tooltip content={name()} placement="top">
              <button
                ref={(el) => {
                  buttons.set(item().id, el);
                  item().buttonRef?.(el);
                }}
                type="button"
                class={cx(
                  s.segment,
                  item().on && s.on,
                  item().on && item().id !== activeId() && s.secondaryOn,
                )}
                aria-label={name()}
                aria-pressed={!!item().on}
                disabled={item().disabled}
                onClick={() => item().onClick?.()}
              >
                {/* One glyph, switched in place (outline ⇄ filled). A cross-fading
                    twin let the old glyph show through, offset, while it faded. */}
                <Dynamic component={item().icon} filled={item().on} size={17} />
              </button>
            </Tooltip>
          );
        }}
      </Index>
    </div>
  );
}
