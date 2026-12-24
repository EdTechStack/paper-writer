/**
 * Linux window button layout (Issue 9, 17A): the desktop's `gtk-decoration-layout`
 * is read in Rust (`caption.rs`) and sent over IPC, live when it changes. The
 * same layout drives CSS tokens for every toolbar and small window, and the
 * deep links 17A* force a layout so snapshots are deterministic.
 */
import { createSignal } from "solid-js";
import { call, commands, events, inTauri, type CaptionButton, type CaptionLayout } from "~/ipc/client";
import { isLinux } from "~/lib/platform";

export type { CaptionButton, CaptionLayout };

/** GNOME default and board 17A: close only, on the right. */
export const GNOME_LAYOUT: CaptionLayout = { left: [], right: ["close"] };
/** KDE, Cinnamon, Xfce: minimize, maximize, close on the right. */
export const KDE_LAYOUT: CaptionLayout = { left: [], right: ["minimize", "maximize", "close"] };
/** 17A-left: close, minimize, maximize on the left. */
export const LEFT_LAYOUT: CaptionLayout = { left: ["close", "minimize", "maximize"], right: [] };
/** elementary OS style split: close on the left, maximize on the right. */
export const SPLIT_LAYOUT: CaptionLayout = { left: ["close"], right: ["maximize"] };

const [layout, setLayoutSignal] = createSignal<CaptionLayout>(GNOME_LAYOUT);
export { layout };

let forced = false;
let installed = false;

/** Free toolbar width from the content edge for 1 / 2 / 3 buttons (17A: 56 / 90 / 124). */
export function chromeInset(count: number): number {
  return count <= 0 ? 0 : count * 34 + 22;
}

/** Apply the measured widths and presence flags to the root element. */
export function applyCaptionTokens(next: CaptionLayout, root: HTMLElement | undefined = typeof document !== "undefined" ? document.documentElement : undefined) {
  if (!root) return;
  const set = (name: string, count: number) => {
    const px = chromeInset(count);
    root.style.setProperty(name, px ? `calc(${px}px / var(--ui-zoom, 1))` : "0px");
  };
  set("--chrome-leading", next.left.length);
  set("--chrome-trailing", next.right.length);
  if (next.left.length > 0) root.dataset.captionLeading = "1";
  else delete root.dataset.captionLeading;
  if (next.right.length > 0) root.dataset.captionTrailing = "1";
  else delete root.dataset.captionTrailing;
}

function commit(next: CaptionLayout) {
  setLayoutSignal(next);
  if (isLinux) applyCaptionTokens(next);
}

/** Live update from Rust (ignored once a deep link forced a layout). */
export function setCaptionLayout(next: CaptionLayout) {
  if (forced) return;
  commit(next);
}

/** Deep links 17A*: freeze the layout for this window. */
export function forceCaptionLayout(next: CaptionLayout) {
  forced = true;
  commit(next);
}

/** Buttons per side to draw; About (`closeOnly`) keeps only close. */
export function captionGroups(next: CaptionLayout, closeOnly: boolean): Array<{ side: "left" | "right"; buttons: CaptionButton[] }> {
  if (closeOnly) {
    return [{ side: next.left.includes("close") ? "left" : "right", buttons: ["close"] }];
  }
  const groups: Array<{ side: "left" | "right"; buttons: CaptionButton[] }> = [];
  if (next.left.length > 0) groups.push({ side: "left", buttons: next.left });
  if (next.right.length > 0) groups.push({ side: "right", buttons: next.right });
  return groups;
}

/** Install the layout listener and read the current desktop setting. */
export async function initCaptionLayout() {
  if (!isLinux) return;
  applyCaptionTokens(layout());
  if (!inTauri || installed) return;
  installed = true;
  try {
    await events.windowCaptionLayout.listen(({ payload }) => setCaptionLayout(payload));
  } catch (e) {
    console.warn("[caption] layout listener failed", e);
  }
  const r = await call(commands.captionLayout());
  if (r.ok) setCaptionLayout(r.data);
}

/** Test helper: forget the forced layout and listener. */
export function resetCaptionLayoutForTests() {
  forced = false;
  installed = false;
  setLayoutSignal(GNOME_LAYOUT);
}

const CLICKABLE_TAGS = new Set(["A", "BUTTON", "INPUT", "SELECT", "TEXTAREA", "LABEL", "SUMMARY"]);
const INTERACTIVE_ROLES = new Set(["button", "link", "menuitem", "tab", "checkbox", "radio", "switch", "option"]);

/** Same hit rule as Tauri's drag script (`data-tauri-drag-region`). */
export function isDragRegionPath(path: EventTarget[]): boolean {
  for (const item of path) {
    if (!(item instanceof HTMLElement)) continue;
    const attr = item.getAttribute("data-tauri-drag-region");
    const clickable =
      CLICKABLE_TAGS.has(item.tagName) ||
      (item.hasAttribute("contenteditable") && item.getAttribute("contenteditable") !== "false") ||
      (item.hasAttribute("tabindex") && item.getAttribute("tabindex") !== "-1") ||
      INTERACTIVE_ROLES.has(item.getAttribute("role") ?? "");
    if (clickable && attr === null) return false;
    if (attr === null) continue;
    if (attr === "false") return false;
    if (attr === "deep") return true;
    if (attr === "" || attr === "true") return item === path[0];
  }
  return false;
}
