/**
 * Row insert / remove (Issue 5b B2, B3; overview §8 rule 7). Lifted from the
 * Library list so every list can share one motion: a new row expands from
 * height 0 and flashes accent-soft; a removed row fades and collapses.
 */
import type { AnimationPlaybackControls } from "motion";
import { animate, REDUCED, reducedMotion, setInstant, spring } from "./core";

/** Natural height before an insert/remove; 0 when the element is not laid out yet. */
function rowHeight(el: HTMLElement): number {
  return el.getBoundingClientRect().height || el.offsetHeight || el.scrollHeight;
}

function flashAccent(flash: HTMLElement) {
  setInstant(flash, { opacity: 1 });
  const c = animate(flash, { opacity: 0 }, { duration: 1.2, ease: "easeOut", delay: 0.25 });
  if (c.state === "finished") flash.style.opacity = "0";
}

/** Expand a new row from height 0 and fade its accent-soft `flash` over 1.2 s. */
export function insertRow(el: HTMLElement, flash?: HTMLElement): AnimationPlaybackControls {
  if (reducedMotion()) {
    const c = animate(el, { opacity: [0, 1] }, REDUCED);
    // Instant mode completes synchronously but does not paint the end frame.
    if (c.state === "finished") el.style.opacity = "1";
    return c;
  }

  const height = rowHeight(el);
  // `min-height` would keep the collapsed row at its CSS height; clear it and
  // hide the overflow while the height animates, then restore the element.
  el.style.minHeight = "0";
  el.style.overflow = "hidden";
  el.style.height = "0px";

  const controls = animate(el, { height: `${height}px`, opacity: [0, 1] }, spring.default);
  const restore = () => {
    el.style.height = "";
    el.style.minHeight = "";
    el.style.overflow = "";
  };
  if (controls.state === "finished") {
    // Instant mode (`--screen`): end state at once, no animation frame.
    restore();
    el.style.opacity = "1";
  } else {
    controls.finished.then(restore, restore);
  }

  if (flash) flashAccent(flash);
  return controls;
}

/** Fade a row out and collapse it to height 0; unmount when it finishes. */
export function removeRow(el: HTMLElement): AnimationPlaybackControls {
  if (reducedMotion()) {
    const c = animate(el, { opacity: 0 }, REDUCED);
    if (c.state === "finished") el.style.opacity = "0";
    return c;
  }

  const height = rowHeight(el);
  el.style.minHeight = "0";
  el.style.overflow = "hidden";
  el.style.height = `${height}px`;
  const controls = animate(el, { height: "0px", opacity: 0 }, spring.default);
  if (controls.state === "finished") {
    el.style.height = "0px";
    el.style.opacity = "0";
  }
  return controls;
}
