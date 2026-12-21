/**
 * Native bits of the preview: opening links in the browser (⌘-click,
 * `tauri-plugin-opener`) and the stand-alone preview window's address (03C,
 * Issue 2b §B5; the host creates it with `preview_window_open`, see
 * `crates/app/src/window.rs` and `~/features/write/previewWindow`).
 */
import { invoke } from "@tauri-apps/api/core";
import { inTauri } from "~/ipc/client";

/** Open an http(s)/mailto link from the document in the default browser. */
export async function openExternal(url: string): Promise<void> {
  if (!/^(https?|mailto):/i.test(url)) return;
  if (!inTauri) {
    window.open(url, "_blank", "noopener");
    return;
  }
  await invoke("plugin:opener|open_url", { url }).catch((e) => console.warn("[preview] open url failed", e));
}

/** Hash that turns a webview into a stand-alone preview window (see `window.tsx`). */
export const PREVIEW_WINDOW_HASH = "#preview-window=";

export function previewWindowProject(hash = typeof location !== "undefined" ? location.hash : ""): string | null {
  return hash.startsWith(PREVIEW_WINDOW_HASH) ? decodeURIComponent(hash.slice(PREVIEW_WINDOW_HASH.length)) : null;
}

/** Window label for a project's preview window (capability `preview-*`). */
export function previewWindowLabel(projectId: string): string {
  return `preview-${projectId.replace(/[^a-zA-Z0-9_-]/g, "_")}`;
}
