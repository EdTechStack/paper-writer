/**
 * Finder → Folder pane drops through Tauri's webview drag-drop events (the
 * main window has `dragDropEnabled: true`, so HTML5 file drops never reach the
 * DOM). Positions arrive in physical pixels relative to the webview; they are
 * converted to CSS pixels here.
 */
import { inTauri } from "~/ipc/client";

export type FileDragEvent =
  | { type: "enter"; paths: string[]; x: number; y: number }
  | { type: "over"; x: number; y: number }
  | { type: "drop"; paths: string[]; x: number; y: number }
  | { type: "leave" };

type Handler = (e: FileDragEvent) => void;

/** Subscribe to file drags over the window. Returns an unsubscribe function. */
export function subscribeFileDrops(handler: Handler): () => void {
  if (!inTauri) return () => {};
  let unlisten: (() => void) | null = null;
  let disposed = false;
  void import("@tauri-apps/api/webview")
    .then(({ getCurrentWebview }) =>
      getCurrentWebview().onDragDropEvent((event) => {
        const p = event.payload;
        const scale = window.devicePixelRatio || 1;
        if (p.type === "leave") handler({ type: "leave" });
        else if (p.type === "over") handler({ type: "over", x: p.position.x / scale, y: p.position.y / scale });
        else handler({ type: p.type, paths: p.paths, x: p.position.x / scale, y: p.position.y / scale });
      }),
    )
    .then((u) => {
      if (disposed) u();
      else unlisten = u;
    })
    .catch(() => {});
  return () => {
    disposed = true;
    unlisten?.();
  };
}
