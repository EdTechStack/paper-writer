/**
 * UI zoom primitive (Issue 5 §4): the window is scaled with CSS `zoom` on the
 * root element (`--ui-zoom`, 0.9–1.3), so text, spacing and hairlines grow
 * together and the layout reflows like a smaller window.
 *
 * `offsetTop` / `offsetLeft` stay in unzoomed layout units while painted
 * positions are scaled, so components that place an absolutely positioned
 * indicator by offset must convert with `zoomed()`. The shell keeps the
 * persisted state and the ⌘+ / ⌘− actions (`~/shell/zoom`).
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

/** Layout offset (px) → painted offset inside the zoomed window. */
export function zoomed(offset: number): number {
  return offset * uiZoom();
}
