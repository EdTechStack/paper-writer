/**
 * UI zoom primitive (Issue 5 §4): the window is scaled with CSS `zoom` on the
 * root element (`--ui-zoom`, 0.9–1.3), so text, spacing and hairlines grow
 * together and the layout reflows like a smaller window.
 *
 * Webviews disagree on `offsetTop` / `offsetLeft` in a zoomed window: some
 * report the length you would write in CSS, some divide it by the zoom once
 * more. Components that place an absolutely positioned indicator by offset
 * convert with `zoomed()`. The shell keeps the persisted state and the
 * ⌘+ / ⌘− actions (`~/shell/zoom`).
 */

/** Apply a zoom factor to the root element (values are clamped by the caller). */
export function applyUiZoom(value: number) {
  if (typeof document !== "undefined") document.documentElement.style.setProperty("--ui-zoom", String(value));
}

/** Current UI zoom factor (1 = 100 %). */
export function uiZoom(): number {
  if (typeof document === "undefined") return 1;
  const root = document.documentElement;
  const raw =
    root.style.getPropertyValue("--ui-zoom") ||
    (typeof getComputedStyle === "function" ? getComputedStyle(root).getPropertyValue("--ui-zoom") : "");
  const value = Number.parseFloat(raw);
  return Number.isFinite(value) && value > 0 ? value : 1;
}

let measured = { zoom: 1, factor: 1 };
/** CSS length per reported offset: 1 in a webview where both are the same unit. */
function offsetFactor(): number {
  const zoom = uiZoom();
  if (zoom === 1) return 1;
  if (measured.zoom !== zoom) {
    const probe = document.createElement("div");
    probe.style.cssText = "position:absolute;left:100px;top:0;visibility:hidden";
    (document.getElementById("root") ?? document.body).append(probe);
    measured = { zoom, factor: 100 / (probe.offsetLeft || 100) };
    probe.remove();
  }
  return measured.factor;
}

/** Reported offset (px) → CSS length for `left` / `top` in the same container. */
export function zoomed(offset: number): number {
  return offset * offsetFactor();
}

/**
 * Zoom scale for one Ctrl+wheel / trackpad pinch wheel event. WebKit sends pixel
 * deltas (`deltaMode` 0), WebKitGTK may send lines (1) or pages (2); each mode
 * gets its own step and the exponent is clamped so one event never jumps far.
 */
export function wheelZoomScale(
  deltaY: number,
  deltaMode: number,
  perPixel: number,
  perLine = 0.05,
  perPage = 0.5,
): number {
  const exponent = deltaMode === 1 ? deltaY * perLine : deltaMode === 2 ? deltaY * perPage : deltaY * perPixel;
  return Math.exp(-Math.max(-1.5, Math.min(1.5, exponent)));
}
