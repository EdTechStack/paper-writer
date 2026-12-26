/**
 * Linux window button layout (Issue 9, 17A): the desktop's `gtk-decoration-layout`
 * is read in Rust (`caption.rs`) and sent over IPC, live when it changes. The
 * same layout drives CSS tokens for every toolbar and small window, and the
 * deep links 17A* force a layout so snapshots are deterministic.
 */
import { createSignal, untrack } from "solid-js";
import { call, commands, events, inTauri, type CaptionButton, type CaptionLayout, type CaptionWindowState } from "~/ipc/client";
import { isLinux } from "~/lib/platform";

export type { CaptionButton, CaptionLayout };
export type WindowState = "normal" | "tiled" | "maximized" | "fullscreen";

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

const [windowState, setWindowStateSignal] = createSignal<WindowState>("normal");
const [composited, setCompositedSignal] = createSignal(false);
export { composited, windowState };

let forced = false;
let installed = false;
let chromeInit: Promise<void> | null = null;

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

/** Rounded corners only when the composited desktop can blend the RGBA window. */
export function windowCorners(state: WindowState, isComposited: boolean): "round" | "square" {
  return isComposited && state === "normal" ? "round" : "square";
}

export function windowStateFrom(s: Pick<CaptionWindowState, "maximized" | "tiled" | "fullscreen">): WindowState {
  // Some desktops report a maximized window as tiled too: maximized wins (no edge line).
  return s.fullscreen ? "fullscreen" : s.maximized ? "maximized" : s.tiled ? "tiled" : "normal";
}

/** Publish the window chrome attributes used by the round-corner and edge CSS. */
export function applyWindowChrome(
  state: WindowState,
  isComposited: boolean,
  root: HTMLElement | undefined = typeof document !== "undefined" ? document.documentElement : undefined,
) {
  if (!root) return;
  root.dataset.windowState = state;
  root.dataset.composited = isComposited ? "1" : "0";
  root.dataset.corners = windowCorners(state, isComposited);
}

export function setWindowChrome(state: WindowState, isComposited: boolean) {
  setWindowStateSignal(state);
  setCompositedSignal(isComposited);
  if (isLinux) applyWindowChrome(state, isComposited);
}

/** Read maximized/tiled/full screen and whether the screen is composited. */
export async function refreshCaptionChrome() {
  if (!isLinux || !inTauri) return;
  const r = await call(commands.captionWindowState());
  if (r.ok) setWindowChrome(windowStateFrom(r.data), r.data.composited);
}

/** Install the layout + compositor listeners and read the current desktop state. */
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

async function setSurface(opacity: number, transparent: boolean) {
  if (!isLinux || !inTauri) return;
  await call(commands.captionWindowSurface(opacity, transparent));
}

/** Keep the Linux window invisible (composited) or white-opaque (no compositor) until shown. */
async function prepareSurface() {
  const comp = composited();
  await setSurface(comp ? 0 : 1, comp);
}

/**
 * Show after the page painted: two frames on the mapped window, with a timeout
 * fallback; then reveal it with the right corner shape.
 */
export async function revealCaptionWindow() {
  if (!isLinux || !inTauri) return;
  await new Promise<void>((resolve) => {
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      resolve();
    };
    requestAnimationFrame(() => requestAnimationFrame(finish));
    setTimeout(finish, 200);
  });
  await setSurface(1, composited());
}

/** Resolves after the initial layout and window state are on the page. Never rejects: the window
    is shown after it, so a failed step must not keep it hidden. */
export function initCaptionChrome(): Promise<void> {
  if (!chromeInit) {
    chromeInit = (async () => {
      if (!isLinux) return;
      applyCaptionTokens(layout());
      applyWindowChrome(windowState(), false);
      try {
        await initCaptionLayout();
        if (!inTauri) return;
        await events.windowComposited.listen(({ payload }) => {
          setWindowChrome(untrack(windowState), payload.composited);
          void setSurface(1, payload.composited);
        });
        await refreshCaptionChrome();
        await prepareSurface();
      } catch (e) {
        console.warn("[caption] window chrome failed", e);
      }
    })();
  }
  return chromeInit;
}

/** Test helper: forget the forced layout and listener. */
export function resetCaptionLayoutForTests() {
  forced = false;
  installed = false;
  chromeInit = null;
  setLayoutSignal(GNOME_LAYOUT);
  setWindowStateSignal("normal");
  setCompositedSignal(false);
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
