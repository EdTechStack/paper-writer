/**
 * Zoom from / back into a source element (Issue 5b A3, C5). The origin sits on
 * the source rect's centre so the new view appears to grow out of the row or
 * card that was clicked; scale stays calm at 0.96. Reduced motion fades only.
 */
import type { AnimationPlaybackControls } from "motion";
import { animate, REDUCED, reducedMotion, spring } from "./core";

/** Put the transform origin on the source rect's centre, in the element's own coordinates. */
function placeOrigin(el: HTMLElement, rect: DOMRect) {
  const own = el.getBoundingClientRect();
  el.style.transformOrigin = `${rect.left + rect.width / 2 - own.left}px ${rect.top + rect.height / 2 - own.top}px`;
}

/** Enter `el` growing out of `rect` (viewport px). */
export function zoomFrom(el: HTMLElement, rect: DOMRect): AnimationPlaybackControls {
  if (reducedMotion()) return animate(el, { opacity: [0, 1] }, REDUCED);
  placeOrigin(el, rect);
  return animate(el, { opacity: [0, 1], scale: [0.96, 1] }, spring.default);
}

/** Leave `el` shrinking back into `rect` (viewport px). */
export function zoomTo(el: HTMLElement, rect: DOMRect): AnimationPlaybackControls {
  if (reducedMotion()) return animate(el, { opacity: 0 }, REDUCED);
  placeOrigin(el, rect);
  return animate(el, { opacity: 0, scale: 0.96 }, spring.default);
}

let source: { el: Element; rect: DOMRect; at: number } | undefined;

/**
 * A3 seam: call right before `router.navigate(...)` from a row/card. One slot
 * only; a newer mark replaces an older one.
 */
export function markZoomSource(el: Element) {
  source = { el, rect: el.getBoundingClientRect(), at: performance.now() };
}

/** The marked source (once; expires after 1 s), for the view that opens next. */
export function takeZoomSource(): { el: Element; rect: DOMRect } | undefined {
  const s = source;
  source = undefined;
  if (!s || performance.now() - s.at > 1000) return undefined;
  return { el: s.el, rect: s.rect };
}
