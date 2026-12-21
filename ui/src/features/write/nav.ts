/**
 * `editorNav` implementation (seams.ts): open a file in the Manuscript editor,
 * navigating to the Manuscript view first when needed. Lives outside the
 * lazy view chunk so preview/diagnostics/Document Settings can call it any time;
 * the target is handed to the view once it mounts.
 */
import { router } from "~/shell/router";
import { setEditorNav, type EditorTarget } from "./seams";

type Handler = (projectId: string, target: EditorTarget) => void;

let handler: { projectId: string; fn: Handler } | null = null;
let pending: { projectId: string; target: EditorTarget } | null = null;

function currentProject(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

export function openInEditor(target: EditorTarget, projectId = currentProject()) {
  if (!projectId) return;
  const r = router.current();
  if (handler && handler.projectId === projectId && r.kind === "project" && r.view === "manuscript") {
    handler.fn(projectId, target);
    return;
  }
  pending = { projectId, target };
  router.navigate({ kind: "project", projectId, view: "manuscript" });
}

/** The mounted Manuscript view receives navigation targets (and any pending one). */
export function attachEditorNav(projectId: string, fn: Handler): () => void {
  const h = { projectId, fn };
  handler = h;
  if (pending && pending.projectId === projectId) {
    const p = pending;
    pending = null;
    fn(projectId, p.target);
  }
  return () => {
    if (handler === h) handler = null;
  };
}

/** Pending target for `projectId` without consuming it (initial file choice). */
export function peekPendingTarget(projectId: string): EditorTarget | null {
  return pending && pending.projectId === projectId ? pending.target : null;
}

export function installEditorNav() {
  setEditorNav({ open: (t) => openInEditor(t) });
}
