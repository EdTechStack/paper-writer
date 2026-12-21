/**
 * History (Issue 4): 05A/05F/05G/05H history, 05B/05J/05L restore, 05C Save
 * Milestone, the sidebar "v24" badge and the editor's changed-since-milestone
 * dot. Imported once for its side
 * effects (see `main.tsx`).
 */
import { createEffect, createRoot, lazy, on } from "solid-js";
import { registerAction } from "~/shell/actions";
import { registerOverlay } from "~/shell/slots";
import { registerView, router } from "~/shell/router";
import { openRestore, openSaveVersion } from "./dialogs";
import { SaveVersionHost } from "./SaveVersion";
import { defaultBase } from "./model";
import { comparison, listOf, loadBadge, loadHistory, refreshChanged, selectRev } from "./store";
import { listenBackupToasts } from "./toasts";
import { listenHistoryEvents } from "./store";
import "./screens";

export { openRestore, openSaveVersion } from "./dialogs";
export { changedOf, loadHistory } from "./store";

registerView(
  "project:history",
  lazy(() => import("./HistoryView").then((m) => ({ default: m.HistoryView }))),
);
registerOverlay("save-version", SaveVersionHost);

/**
 * Warm the History view chunk while the app is idle: the first sidebar
 * navigation must not spend a frame compiling the 05A/05F/05G/05H modules
 * (bench: `sidebar.history` had a 226 ms frame).
 */
const warmHistoryView = () => {
  void import("./HistoryView").catch(() => {});
};
if (typeof requestIdleCallback === "function") {
  requestIdleCallback(warmHistoryView, { timeout: 1500 });
} else {
  setTimeout(warmHistoryView, 400);
}

const projectId = (): string | null => {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
};

/** ⌘S / palette "Save Milestone" from any project view. */
registerAction("version.save", () => {
  const id = projectId();
  if (id) openSaveVersion({ projectId: id });
});

/** ⌘K "Compare with last milestone": History with the newest milestone selected. */
registerAction("history.compare-last", () => {
  const id = projectId();
  if (!id) return;
  router.navigate({ kind: "project", projectId: id, view: "history" });
  void loadHistory(id, { force: true }).then(() => selectRev(id, "latest"));
});

/** ⌘K "Restore…": History + the restore sheet for the selected/newest milestone. */
registerAction("history.restore", () => {
  const id = projectId();
  if (!id) return;
  router.navigate({ kind: "project", projectId: id, view: "history" });
  void loadHistory(id, { force: true }).then(() => {
    const entry = selectRev(id, "latest");
    if (!entry) return;
    const c = comparison(id);
    const base = c?.base ?? defaultBase(listOf(id)?.entries ?? [], entry.id);
    openRestore({ projectId: id, entry: base ?? entry, files: null, area: "writing" });
  });
});

listenHistoryEvents();
listenBackupToasts();

// Badge + changed-since-milestone dots follow the open project (and document saves,
// wired in the store's event listeners).
createRoot(() =>
  createEffect(
    on(
      () => router.current(),
      (r) => {
        if (r.kind !== "project" && r.kind !== "reader") return;
        void loadBadge(r.projectId);
        void refreshChanged(r.projectId);
      },
      { defer: false },
    ),
  ),
);
