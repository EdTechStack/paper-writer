import { createEffect, createSignal, on, untrack, type Accessor } from "solid-js";
import type { AnimationPlaybackControls } from "motion";
import { move } from "~/design/motion";

type Anim = AnimationPlaybackControls | void | undefined;

export type PresenceOptions = {
  /** Enter animation; runs once the element is in the DOM. */
  enter?: (el: HTMLElement) => Anim;
  /** Exit animation; the element unmounts when it finishes. */
  exit?: (el: HTMLElement) => Anim;
  /** Re-opened while exiting: continue from the current presentation value. Defaults to settling back to rest. */
  reenter?: (el: HTMLElement) => Anim;
  /**
   * `false`: if already open when the presence is created (on screen at boot),
   * the first paint is at rest. A presence that starts closed always animates
   * its first open. Default `true` (always animate).
   */
  appear?: boolean;
};

/**
 * Keep an overlay mounted until its exit animation has finished, so enter and
 * exit follow the same path (rule 3/4) and stay interruptible.
 *
 *   const p = createPresence(() => props.open, { enter: enterPopover, exit: exitPopover });
 *   <Show when={p.mounted()}><div ref={p.ref}>…</div></Show>
 *
 * `exiting()` is true while the leave animation runs (callers can then set
 * `pointer-events: none`). Re-opening while exiting never remounts and never
 * restarts from 0: Motion continues from the current value.
 */
export function createPresence(open: Accessor<boolean>, opts: PresenceOptions) {
  const [mounted, setMounted] = createSignal(open());
  const [exiting, setExiting] = createSignal(false);
  let el: HTMLElement | undefined;
  let token = 0;
  // Inline value before the exit locked the layer; restored on re-open.
  let savedPointerEvents: string | undefined;
  // Only a presence that is open from the start may skip its first enter.
  let skipFirstEnter = opts.appear === false && untrack(open);

  const settle = (node: HTMLElement) => move(node, { opacity: 1, x: 0, y: 0, scale: 1 }, "snappy");
  const lockPointer = (node: HTMLElement) => {
    if (savedPointerEvents === undefined) savedPointerEvents = node.style.pointerEvents;
    node.style.pointerEvents = "none";
  };
  const restorePointer = (node: HTMLElement) => {
    if (savedPointerEvents === undefined) return;
    node.style.pointerEvents = savedPointerEvents;
    savedPointerEvents = undefined;
  };

  createEffect(
    on(open, (isOpen, wasOpen) => {
      const t = ++token;
      if (isOpen) {
        const wasExiting = exiting();
        setExiting(false);
        setMounted(true);
        if (wasOpen === undefined) return;
        if (el) restorePointer(el);
        if (wasExiting && el) (opts.reenter ?? settle)(el);
        return;
      }
      if (wasOpen === undefined) return;
      if (!el || !opts.exit) {
        savedPointerEvents = undefined;
        setMounted(false);
        return;
      }
      setExiting(true);
      lockPointer(el);
      const c = opts.exit(el);
      const finish = () => {
        if (t === token) {
          savedPointerEvents = undefined;
          setExiting(false);
          setMounted(false);
        }
      };
      if (c) c.finished.then(finish, finish);
      else finish();
    }),
  );

  const ref = (node: HTMLElement) => {
    el = node;
    savedPointerEvents = undefined;
    if (!opts.enter) return;
    if (skipFirstEnter) {
      skipFirstEnter = false;
      node.style.opacity = "1";
      return;
    }
    skipFirstEnter = false;
    node.style.opacity = "0";
    queueMicrotask(() => {
      const stillOpen = untrack(() => open() && !exiting());
      if (el === node && stillOpen) opts.enter?.(node);
    });
  };

  return { mounted, ref, element: () => el, exiting };
}
