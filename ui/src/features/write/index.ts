/**
 * Writing feature (Issue 2 / 2b): registers the Manuscript view (lazy chunk
 * with CodeMirror), the `editorNav` implementation, ⌘P Open Quickly, the
 * main-window side of the preview window (⌥⌘P, `write://reveal`,
 * `write://cursor`) and the 03A/03E deep links.
 * Keep this module light: it is part of the main bundle.
 */
import { lazy } from "solid-js";
import { registerAction } from "~/shell/actions";
import { registerOverlay } from "~/shell/slots";
import { router, registerView } from "~/shell/router";
import { registerWriteScreens } from "./screens";
import { installEditorNav } from "./nav";
import { installPreviewWindowBridge, openPreviewWindow } from "./previewWindow";
import "~/features/blocks/insertActions";
import { QuickOpenHost } from "./QuickOpen";
import { StatesBoard } from "./StatesBoard";
import { quickOpen } from "./quickOpenModel";

registerView(
  "project:manuscript",
  lazy(() => import("./ManuscriptView")),
);
installEditorNav();
registerWriteScreens();
installPreviewWindowBridge();
registerOverlay("quick-open", QuickOpenHost);
registerOverlay("write-states", StatesBoard);

function currentProject(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

registerAction("go.quick-open", () => {
  const pid = currentProject();
  if (pid) quickOpen.open(pid);
});
registerAction("view.preview-window", () => {
  const pid = currentProject();
  if (pid) void openPreviewWindow(pid);
});

export { openInEditor } from "./nav";
export { openPreviewWindow } from "./previewWindow";
