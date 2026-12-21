/**
 * About / Acknowledgements windows (Issue 7, 13A/13B). Each webview loads the
 * app with a hash-only route; `main.tsx` mounts the panel without the shell, like
 * the preview and Notes windows. One instance each (Rust `window.rs`).
 */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { inTauri, ipc, unwrap, type AboutInfo, type Notice } from "~/ipc/client";

export const ABOUT_HASH = "#about-window";
export const ACKNOWLEDGEMENTS_HASH = "#acknowledgements-window";

/** Which info window this webview is (null = the main app). */
export function infoWindowFromHash(hash = typeof location !== "undefined" ? location.hash : ""): "about" | "acknowledgements" | null {
  if (hash === ABOUT_HASH) return "about";
  if (hash === ACKNOWLEDGEMENTS_HASH) return "acknowledgements";
  return null;
}

let cachedInfo: Promise<AboutInfo> | null = null;
/** App identity + installed engine versions (one IPC call per webview). */
export function aboutInfo(): Promise<AboutInfo> {
  // A failed read is not cached: the next Help click retries.
  cachedInfo ??= unwrap(ipc.appAbout()).catch((e: unknown) => {
    cachedInfo = null;
    throw e;
  });
  return cachedInfo;
}

let cachedNotices: Promise<Notice[]> | null = null;
/** The generated third-party list (one IPC call per webview). */
export function notices(): Promise<Notice[]> {
  cachedNotices ??= unwrap(ipc.appAcknowledgements()).catch((e: unknown) => {
    cachedNotices = null;
    throw e;
  });
  return cachedNotices;
}

export async function openAboutWindow(): Promise<void> {
  if (!inTauri) return;
  await unwrap(ipc.aboutWindowOpen());
}

export async function openAcknowledgementsWindow(): Promise<void> {
  if (!inTauri) return;
  await unwrap(ipc.acknowledgementsWindowOpen());
}

/** Esc / the panel's close button. */
export function closeInfoWindow(): void {
  if (!inTauri) return;
  void getCurrentWindow().close();
}
