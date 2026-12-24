/**
 * Default handlers for the global actions. Features replace them with
 * `registerAction(...)` (latest wins); anything still unhandled shows a
 * "Coming in a later step" toast in dev (Issue 1 §3: ⌘S in Issue 1).
 */
import { toast } from "~/components/Toast";
import { call, commands, inTauri } from "~/ipc/client";
import { isMac } from "~/lib/platform";
import { t } from "~/i18n";
import { checkForUpdates } from "~/features/updates/store";
import { registerAction, setFallbackAction, type ActionId } from "./actions";
import { actionLabel, EDIT_ACTIONS } from "./keyboardMap";
import { openShortcuts, ShortcutsSheet } from "./KeyboardShortcutsSheet";
import { announce } from "./LiveRegion";
import { palette, registerOverlay, settings } from "./slots";
import { PROJECT_VIEWS, router, VIEW_LABEL } from "./router";
import { bootstrap, projects } from "./stores";
import { toggleInspector, toggleSidebar } from "./ui";
import { zoom, zoomIn, zoomOut, zoomReset } from "./zoom";

/** Zoom changes are visual only; tell VoiceOver the new level through the live region. */
function zoomStep(step: () => number) {
  step();
  announce(t("shell.zoom.level", { percent: Math.round(zoom() * 100) }), { key: "ui-zoom" });
}

let installed = false;

export function installDefaultActions() {
  if (installed) return;
  installed = true;

  registerOverlay("keyboard-shortcuts", ShortcutsSheet);
  registerAction("settings.open", () => settings.open());
  registerAction("search.palette", () => palette.toggle());
  registerAction("nav.back", () => router.back());
  registerAction("nav.forward", () => router.forward());
  registerAction("view.toggle-sidebar", toggleSidebar);
  registerAction("view.toggle-inspector", toggleInspector);
  registerAction("view.zoom-in", () => zoomStep(zoomIn));
  registerAction("view.zoom-out", () => zoomStep(zoomOut));
  registerAction("view.zoom-reset", () => zoomStep(zoomReset));
  registerAction("help.shortcuts", openShortcuts);
  // Issue 7: native menu "Check for Updates…" (same path as the row's Check Now).
  registerAction("app.check-updates", () => void checkForUpdates());
  registerAction("go.all-projects", () => router.navigate({ kind: "home", filter: "all" }));
  // File history lives in the Manuscript view (it overrides these while mounted).
  registerAction("go.file-back", () => {});
  registerAction("go.file-forward", () => {});
  // ⌘W closes the window (Issue 2b: no editor tabs).
  const closeWindow = () => {
    if (!inTauri) return;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().close());
  };
  registerAction("window.close", closeWindow);

  if (!isMac) {
    // The app menu (16C): what macOS puts into every app's native menu.
    registerAction("app.quit", closeWindow); // closing the main window ends the app
    for (const edit of EDIT_ACTIONS) registerAction(`edit.${edit}`, () => void call(commands.editPressKey(edit)));
  }

  // F11 off the Mac (there the native menu owns full screen).
  registerAction("view.fullscreen", () => {
    if (!inTauri) return;
    void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
      const win = getCurrentWindow();
      await win.setFullscreen(!(await win.isFullscreen()));
    });
  });

  for (const view of PROJECT_VIEWS) {
    registerAction(`go.${view}` as ActionId, () => {
      const r = router.current();
      const projectId =
        r.kind === "project" || r.kind === "reader"
          ? r.projectId
          : (bootstrap()?.recent_project?.id ?? projects.list.find((p) => !p.archived)?.id);
      if (projectId) router.navigate({ kind: "project", projectId, view });
      else toast.show({ title: t("shell.toast.openProjectForView", { view: VIEW_LABEL[view] }), tone: "info" });
    });
  }

  setFallbackAction((id) => {
    if (!import.meta.env.DEV) return;
    toast.show({
      title: `${actionLabel(id)}: coming in a later step`,
      meta: `Action “${id}” is registered but not wired yet.`,
      tone: "info",
      timestamp: "now",
    });
  });
}
