/**
 * Notes window (03D, Issue 2b §C): main-window side + address parsing.
 *
 * - `openNotesWindow(projectId, noteId?)`: the 03B pane's pop-out, the editor's
 *   ⋯ › Open in Notes Window. Rust creates `notes-<projectId>` with
 *   `#notes-window=<projectId>&note=<noteId>` or, when it is already open,
 *   focuses it and emits `window://notes { open, note_id }`.
 * - While the window is open the main window forwards editor cursor moves as
 *   `write://cursor` (title "Notes — Retrieval Strategies", "Line 24" cards,
 *   Insert quote at the cursor). Clicks on "Line 24" in the window come back as
 *   `write://reveal`, handled by the preview bridge (`installPreviewWindowBridge`).
 */
import { createEffect, createRoot, createSignal, on } from "solid-js";
import { toast } from "~/components/Toast";
import { sendCursor } from "~/features/write/previewWindow";
import { cursorSync } from "~/features/write/seams";
import { call, commands, events, inTauri } from "~/ipc/client";

export const NOTES_WINDOW_HASH = "#notes-window=";

/** `#notes-window=<projectId>&note=<noteId>` → ids (null when this is not a notes window). */
export function notesWindowParams(
  hash = typeof location !== "undefined" ? location.hash : "",
): { projectId: string; noteId: string | null } | null {
  if (!hash.startsWith(NOTES_WINDOW_HASH)) return null;
  const [pid, ...rest] = hash.slice(NOTES_WINDOW_HASH.length).split("&");
  const params = new URLSearchParams(rest.join("&"));
  return { projectId: decodeURIComponent(pid ?? ""), noteId: params.get("note") };
}

const [openWindows, setOpenWindows] = createSignal<ReadonlySet<string>>(new Set());

export function notesWindowOpen(projectId: string): boolean {
  return openWindows().has(projectId);
}

export function setNotesWindowOpen(projectId: string, open: boolean) {
  if (openWindows().has(projectId) === open) return;
  setOpenWindows((s) => {
    const next = new Set(s);
    if (open) next.add(projectId);
    else next.delete(projectId);
    return next;
  });
  const pos = cursorSync();
  if (open && pos?.projectId === projectId) sendCursor(pos, true);
}

export async function openNotesWindow(projectId: string, noteId: string | null = null): Promise<void> {
  if (!inTauri) return;
  const r = await call(commands.notesWindowOpen(projectId, noteId));
  if (r.ok) setNotesWindowOpen(projectId, true);
  else toast.show({ title: "Couldn't open the Notes window", meta: r.error.message, tone: "error" });
}

let installed = false;

/** Main window: track `window://notes` and forward cursor moves while a Notes window is open. */
export function installNotesWindowBridge() {
  if (installed || notesWindowParams()) return;
  installed = true;
  createRoot(() => {
    createEffect(
      on(cursorSync, (pos) => {
        if (pos && notesWindowOpen(pos.projectId)) sendCursor(pos);
      }),
    );
  });
  if (!inTauri) return;
  void events.windowNotes.listen((e) => setNotesWindowOpen(e.payload.project_id, e.payload.open));
  // 03D "p. 4 ↗" / "Open in Reader →" / "Open in PDF": open the reader here, in front.
  void events.windowOpenPaper.listen((e) => {
    const p = e.payload;
    void import("~/features/reader/api").then(({ openPaper }) =>
      openPaper(p.project_id, p.citekey, { page: p.page ?? undefined, highlightId: p.highlight_id ?? undefined }),
    );
    void import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) => getCurrentWindow().setFocus())
      .catch(() => {});
  });
}
