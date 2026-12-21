import { createEffect, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { enterPopover, exitPopover, move } from "~/design/motion";
import { computePosition, type Placement, type Rect } from "./lib/position";
import { createPresence } from "./lib/presence";
import { cx, overlayRoot } from "./lib/overlay";
import { focusables } from "./lib/focus";
import s from "./Popover.module.css";

export type PopoverAnchor = HTMLElement | Rect | (() => HTMLElement | Rect | null | undefined) | null | undefined;

export type PopoverProps = {
  open: boolean;
  onClose: () => void;
  /** Element or viewport rect the popover attaches to. */
  anchor: PopoverAnchor;
  placement?: Placement;
  /** Gap to the anchor (00E: 5 px). */
  offset?: number;
  /**
   * `glass` autocomplete/menus (03A, radius 14) · `menu` project switcher
   * (00E, radius 12, whiter) · `plain` white card.
   */
  material?: "glass" | "menu" | "plain";
  width?: number;
  role?: "dialog" | "menu" | "listbox";
  label?: string;
  /** Move focus into the popover on open (first tabbable / `[data-autofocus]`). */
  autoFocus?: boolean;
  class?: string;
  children: JSX.Element;
};

function resolveRect(anchor: PopoverAnchor): Rect | null {
  const a = typeof anchor === "function" ? anchor() : anchor;
  if (!a) return null;
  if (a instanceof HTMLElement) return a.getBoundingClientRect();
  return a;
}

function anchorElement(anchor: PopoverAnchor): HTMLElement | null {
  const a = typeof anchor === "function" ? anchor() : anchor;
  return a instanceof HTMLElement ? a : null;
}

/**
 * Anchored floating surface (overview §7.5). Flips/shifts inside the window
 * with an 8 px margin, sets `transform-origin` at the anchor, and enters/exits
 * along the same path (scale .97 + opacity, `spring.snappy`). Closes on Esc and
 * outside pointer-down, returning focus to the anchor.
 */
export function Popover(props: PopoverProps) {
  let origin = { x: 0, y: 0 };

  const position = (el: HTMLElement) => {
    const r = resolveRect(props.anchor);
    if (!r) return;
    // Size from getBoundingClientRect, like the anchor rect: both are in the same
    // (zoomed) space, so the popover stays attached at UI zoom 90–130 %.
    const own = el.getBoundingClientRect();
    const p = computePosition(
      r,
      { width: own.width || el.offsetWidth, height: own.height || el.offsetHeight },
      { width: window.innerWidth, height: window.innerHeight },
      props.placement ?? "bottom-start",
      props.offset ?? 6,
      8,
    );
    el.style.left = `${p.x}px`;
    el.style.top = `${p.y}px`;
    el.style.transformOrigin = `${p.origin.x}px ${p.origin.y}px`;
    el.dataset.placement = p.placement;
    origin = { x: p.x + p.origin.x, y: p.y + p.origin.y };
  };

  const presence = createPresence(() => props.open, {
    enter: (el) => {
      position(el);
      if (props.autoFocus !== false) {
        const target = el.querySelector<HTMLElement>("[data-autofocus]") ?? focusables(el)[0] ?? el;
        target.focus({ preventScroll: true });
      }
      return enterPopover(el, origin);
    },
    exit: exitPopover,
    reenter: (el) => move(el, { opacity: 1, scale: 1 }, "snappy"),
  });

  createEffect(() => {
    if (!props.open) return;
    const onDown = (e: PointerEvent) => {
      const el = presence.element();
      const t = e.target as Node;
      if (el?.contains(t) || anchorElement(props.anchor)?.contains(t)) return;
      props.onClose();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        props.onClose();
        anchorElement(props.anchor)?.focus({ preventScroll: true });
      }
    };
    const onResize = () => {
      const el = presence.element();
      if (el) position(el);
    };
    document.addEventListener("pointerdown", onDown, true);
    document.addEventListener("keydown", onKey, true);
    window.addEventListener("resize", onResize);
    onCleanup(() => {
      document.removeEventListener("pointerdown", onDown, true);
      document.removeEventListener("keydown", onKey, true);
      window.removeEventListener("resize", onResize);
    });
  });

  return (
    <Show when={presence.mounted()}>
      <Portal mount={overlayRoot()}>
        <div
          ref={presence.ref}
          class={cx(s.popover, s[props.material ?? "glass"], props.class)}
          style={props.width ? { width: `${props.width}px` } : undefined}
          role={props.role ?? "dialog"}
          aria-label={props.label}
          tabIndex={-1}
          data-overlay-layer
        >
          {props.children}
        </div>
      </Portal>
    </Show>
  );
}
