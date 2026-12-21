/**
 * One-time UI hints per project (Issue 2b §B1: the 03G "Click to jump to the
 * source · drag to select" pill), persisted in `.thesis/ui.json` through
 * `ui_hints_seen` / `ui_hint_mark_seen`.
 */
import { call, commands } from "~/ipc/client";

export const PREVIEW_SELECT_HINT = "preview-select";

const seen = new Map<string, Promise<Set<string>>>();

function load(projectId: string): Promise<Set<string>> {
  let p = seen.get(projectId);
  if (!p) {
    p = call(commands.uiHintsSeen(projectId)).then((r) => new Set(r.ok ? r.data : []));
    seen.set(projectId, p);
  }
  return p;
}

/**
 * `true` exactly once per project and hint: the first caller gets `true` and the
 * hint is marked seen (in memory immediately, on disk in the background).
 */
export async function takeHint(projectId: string, hint: string): Promise<boolean> {
  const set = await load(projectId);
  if (set.has(hint)) return false;
  set.add(hint);
  void call(commands.uiHintMarkSeen(projectId, hint));
  return true;
}

/** Tests: forget what was loaded. */
export function resetHintsForTests() {
  seen.clear();
}
