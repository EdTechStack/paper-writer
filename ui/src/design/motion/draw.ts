/**
 * Completion check draw (Issue 5b D3) and highlight paint-in (C6).
 */
import type { AnimationPlaybackControls } from "motion";
import { animate, fade, REDUCED, reducedMotion } from "./core";

type Geometry = SVGElement & { getTotalLength?: () => number };

/** Draw a check mark's stroke (260 ms, `fade.base` ease-out curve). */
export function drawCheck(el: SVGElement): AnimationPlaybackControls {
  if (reducedMotion()) {
    const c = animate(el, { opacity: [0, 1] }, REDUCED);
    if (c.state === "finished") el.style.opacity = "1";
    return c;
  }

  const svg = el as Geometry;
  const path = (typeof svg.getTotalLength === "function" ? svg : (el.querySelector("path") as Geometry | null)) ?? svg;
  const length = typeof path.getTotalLength === "function" ? path.getTotalLength() : 0;
  if (!length) {
    const c = animate(el, { opacity: [0, 1] }, fade.base);
    if (c.state === "finished") el.style.opacity = "1";
    return c;
  }

  path.style.strokeDasharray = `${length}`;
  path.style.strokeDashoffset = `${length}`;
  const c = animate(path, { strokeDashoffset: [length, 0] }, { duration: 0.26, ease: "easeOut" });
  if (c.state === "finished") path.style.strokeDashoffset = "0";
  return c;
}

/** Paint an element in along x from `from` (180 ms). */
export function paintIn(el: HTMLElement | SVGElement, from: "left" | "right" = "left"): AnimationPlaybackControls {
  el.style.transformOrigin = from === "left" ? "left center" : "right center";
  if (reducedMotion()) {
    // Callers hide the element with `scaleX(0)` until this runs; a fade must undo that.
    el.style.transform = "";
    const c = animate(el, { opacity: [0, 1] }, REDUCED);
    if (c.state === "finished") el.style.opacity = "1";
    return c;
  }
  const c = animate(el, { scaleX: [0, 1] }, { duration: 0.18, ease: "easeOut" });
  if (c.state === "finished") el.style.transform = "";
  return c;
}
