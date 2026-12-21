/**
 * Main-window side of the preview window (Issue 2b §B5). Main bundle, light.
 *
 * - `openPreviewWindow(projectId)`: the pane's ↗, ⌥-click on the Preview
 *   segment and View › Open Preview in New Window (⌥⌘P).
 * - `window://preview` (Rust) keeps `previewWindowOpen(projectId)` current; the
 *   Manuscript view switches its right pane to Folder while the window is open.
 * - While it is open, editor cursor moves are sent as `write://cursor`
 *   (throttled ~60 ms) so the window can draw the sync bar.
 * - `write://reveal` (click-to-source in the window) opens the target in the
 *   editor and brings the main window to the front.
 */
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { toast } from "~/components/Toast";
import { t } from "~/i18n";
import { previewWindowProject } from "~/features/preview/platform";
import { call, commands, events, inTauri } from "~/ipc/client";
import { openInEditor } from "./nav";
import { cursorSync, type CursorPosition } from "./seams";

const [openWindows, setOpenWindows] = createSignal<ReadonlySet<string>>(new Set());

/** Is the project's preview window open (reactive)? */
export function previewWindowOpen(projectId: string): boolean {
  return openWindows().has(projectId);
}

/** Record the window state (events, boot query, tests). */
export function setPreviewWindowOpen(projectId: string, open: boolean) {
  if (openWindows().has(projectId) === open) return;
  setOpenWindows((s) => {
    const next = new Set(s);
    if (open) next.add(projectId);
    else next.delete(projectId);
    return next;
  });
  // A freshly opened window gets the current cursor right away.
  const pos = cursorSync();
  if (open && pos?.projectId === projectId) sendCursor(pos, true);
}

export async function openPreviewWindow(projectId: string): Promise<void> {
  const r = await call(commands.previewWindowOpen(projectId));
  if (r.ok) setPreviewWindowOpen(projectId, true);
  else toast.show({ title: t("write.failedPreviewWindow"), meta: r.error.message, tone: "error" });
}

/** Main window boot: ask Rust whether the window is already open (it survives view switches). */
export async function refreshPreviewWindowOpen(projectId: string): Promise<void> {
  if (!inTauri) return;
  const r = await call(commands.previewWindowIsOpen(projectId));
  if (r.ok) setPreviewWindowOpen(projectId, r.data);
}

// ── write://cursor (throttled) ───────────────────────────────────────────────

export const CURSOR_THROTTLE_MS = 60;
let lastSent = 0;
let trailing: ReturnType<typeof setTimeout> | undefined;
let queued: CursorPosition | null = null;

function emit(pos: CursorPosition) {
  lastSent = performance.now();
  if (!inTauri) return;
  void events.writeCursor.emit({ project_id: pos.projectId, path: pos.path, offset: pos.offset }).catch(() => {});
}

/** Leading + trailing throttle: the first move goes out at once, the last one always arrives. */
export function sendCursor(pos: CursorPosition, immediate = false) {
  const wait = CURSOR_THROTTLE_MS - (performance.now() - lastSent);
  if (immediate || wait <= 0) {
    clearTimeout(trailing);
    trailing = undefined;
    queued = null;
    emit(pos);
    return;
  }
  queued = pos;
  trailing ??= setTimeout(() => {
    trailing = undefined;
    const q = queued;
    queued = null;
    if (q) emit(q);
  }, wait);
}

// ── Install (main window only) ───────────────────────────────────────────────

let installed = false;

export function installPreviewWindowBridge() {
  if (installed || previewWindowProject()) return;
  installed = true;
  createRoot(() => {
    createEffect(
      on(cursorSync, (pos) => {
        if (pos && previewWindowOpen(pos.projectId)) sendCursor(pos);
      }),
    );
  });
  if (!inTauri) return;
  void events.windowPreview.listen((e) => setPreviewWindowOpen(e.payload.project_id, e.payload.open));
  void events.writeReveal.listen((e) => {
    const p = e.payload;
    openInEditor({ path: p.path, offset: p.offset, flash: p.flash, center: true }, p.project_id);
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().setFocus()).catch(() => {});
  });
}
