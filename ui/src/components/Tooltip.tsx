import { createSignal, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { fadeTo } from "~/design/motion";
import { computePosition, type Placement } from "./lib/position";
import { createPresence } from "./lib/presence";
import { createId, overlayRoot } from "./lib/overlay";
import s from "./Tooltip.module.css";

export type TooltipProps = {
  content: JSX.Element;
  placement?: Placement;
  /** Hover delay before showing (ms). Keyboard focus shows immediately. */
  delay?: number;
  disabled?: boolean;
  children: JSX.Element;
};

/** macOS hover intent: wait 600 ms before the first tooltip (A9). */
export const HOVER_INTENT_MS = 600;
/** After one tooltip appeared, neighbours show instantly for 800 ms (macOS). */
export const INSTANT_WINDOW_MS = 800;

let lastShownAt = -Infinity;

/** Delay for a hover that starts at `now` (0 = show instantly). */
export function tooltipDelay(now: number, last: number, requested?: number): number {
  return now - last <= INSTANT_WINDOW_MS ? 0 : (requested ?? HOVER_INTENT_MS);
}

/** Test hook: forget the last tooltip (fresh hover-intent window). */
export function resetTooltipIntent() {
  lastShownAt = -Infinity;
}

/**
 * Small explanatory tooltip (Coming soon, Unofficial, truncated titles). Shows
 * after the hover intent (500 ms, then instantly for 1 s) or on keyboard focus,
 * hides on leave/blur/Esc. The trigger gets `aria-describedby`.
 */
export function Tooltip(props: TooltipProps) {
  const id = createId("tip");
  const [open, setOpen] = createSignal(false);
  let wrap!: HTMLSpanElement;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const presence = createPresence(open, {
    enter: (el) => {
      position(el);
      // A9: fade only, no scale/direction from the trigger.
      return fadeTo(el, { opacity: [0, 1] }, "fast");
    },
    exit: (el) => fadeTo(el, { opacity: 0 }, "fast"),
  });

  const position = (el: HTMLElement) => {
    const anchor = (wrap.firstElementChild as HTMLElement | null) ?? wrap;
    const r = anchor.getBoundingClientRect();
    // Both rects live in the same (zoomed) space, so the tooltip stays attached
    // at UI zoom 90–130 %.
    const own = el.getBoundingClientRect();
    const size = { width: own.width || el.offsetWidth, height: own.height || el.offsetHeight };
    const p = computePosition(r, size, { width: window.innerWidth, height: window.innerHeight }, props.placement ?? "top", 6);
    el.style.left = `${p.x}px`;
    el.style.top = `${p.y}px`;
  };

  const reveal = () => {
    lastShownAt = performance.now();
    setOpen(true);
  };

  const show = (immediate: boolean) => {
    if (props.disabled) return;
    clearTimeout(timer);
    if (immediate) {
      reveal();
      return;
    }
    const wait = tooltipDelay(performance.now(), lastShownAt, props.delay);
    if (wait === 0) reveal();
    else timer = setTimeout(reveal, wait);
  };
  const hide = () => {
    clearTimeout(timer);
    if (open()) lastShownAt = performance.now();
    setOpen(false);
  };
  const onKey = (e: KeyboardEvent) => e.key === "Escape" && hide();
  onCleanup(() => clearTimeout(timer));

  const describe = (el: HTMLSpanElement) => {
    wrap = el;
    queueMicrotask(() => (el.firstElementChild ?? el).setAttribute("aria-describedby", id));
  };

  return (
    <span
      ref={describe}
      class={s.wrap}
      onPointerEnter={() => show(false)}
      onPointerLeave={hide}
      onFocusIn={(e) => (e.target as HTMLElement).matches(":focus-visible") && show(true)}
      onFocusOut={hide}
      onKeyDown={onKey}
    >
      {props.children}
      <Show when={presence.mounted()}>
        <Portal mount={overlayRoot()}>
          <div ref={presence.ref} id={id} role="tooltip" class={s.tip} data-overlay-layer>
            {props.content}
          </div>
        </Portal>
      </Show>
    </span>
  );
}
