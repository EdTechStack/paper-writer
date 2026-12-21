/**
 * Overlays (sheets, popovers, menus, tooltips, toasts) portal into one layer
 * that covers the whole window, including the sidebar (Issue 1 §2.2). The shell
 * renders `<div id="overlay-root">`; tests and the gallery fall back to body.
 */
export const OVERLAY_ROOT_ID = "overlay-root";

export function overlayRoot(): HTMLElement {
  return document.getElementById(OVERLAY_ROOT_ID) ?? document.body;
}

/** Join class names, skipping falsy values. */
export function cx(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}

let uid = 0;
/** Stable unique id for aria wiring. */
export function createId(prefix = "tw"): string {
  uid += 1;
  return `${prefix}-${uid}`;
}
