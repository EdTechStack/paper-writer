/**
 * History dialogs shared by the view, the toolbar/⌘S action, deep links and the
 * palette: the Save Version popover (05C, global) and the Restore sheet (05B,
 * hosted by the History view).
 */
import { createSignal } from "solid-js";
import type { HistoryEntry, HistoryArea, MilestonePreview } from "~/ipc/client";

export type SaveVersionRequest = {
  projectId: string;
  /** Toolbar button / shortcut element the popover attaches to; `undefined` = toolbar trailing edge. */
  anchor?: HTMLElement | null;
  /** Start with "Save as milestone" on (05C). */
  milestone?: boolean;
  /** Already fetched content (deep link 05C), so the popover shows it without a round trip. */
  preview?: MilestonePreview;
};

const [saveRequest, setSaveRequest] = createSignal<SaveVersionRequest | null>(null);

/** ⌘S from any project view, the History toolbar button, the palette. */
export function openSaveVersion(request: SaveVersionRequest) {
  setSaveRequest(request);
}

export function closeSaveVersion() {
  setSaveRequest(null);
}

export const saveMilestoneRequest = saveRequest;

export type RestoreTarget = {
  projectId: string;
  entry: HistoryEntry;
  /** Files of the comparison ("Restore only Chapter 3"); `null` = the area's scope. */
  files: string[] | null;
  area: HistoryArea;
};

const [restoreTarget, setRestoreTarget] = createSignal<RestoreTarget | null>(null);

export function openRestore(target: RestoreTarget) {
  setRestoreTarget(target);
}

export function closeRestore() {
  setRestoreTarget(null);
}

export { restoreTarget };

/** Tests only. */
export function resetDialogs() {
  setSaveRequest(null);
  setRestoreTarget(null);
}
