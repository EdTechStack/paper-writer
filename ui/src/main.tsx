/* @refresh reload */
import { render } from "solid-js/web";
import { installDevConsole } from "./lib/devConsole";
import { installErrorReporting } from "./features/recovery/reportErrors";
import "./design/tokens.css";
import "./design/typography.css";
import "./design/base.css";
import { App } from "./shell/App";
import { afterFirstPaint, featuresReady } from "./shell/startup";
import { notesWindowParams } from "./features/notes/window";
import { previewWindowProject } from "./features/preview/platform";
import { infoWindowFromHash } from "./features/about/window";
import { isMac, platform } from "./lib/platform";
import { closeWindowOnCtrlW, mountCaptionButtons } from "./shell/CaptionButtons";
import { initCaptionLayout } from "./shell/captionLayout";
import { mountLaunch } from "./features/launch";

document.documentElement.dataset.chrome = isMac ? "mac" : "pc";
document.documentElement.dataset.platform = platform;
void initCaptionLayout();
installDevConsole();
installErrorReporting();
const infoWindow = infoWindowFromHash();
const previewProject = previewWindowProject();
if (!isMac) {
  // WebView2's menu offers Back, Refresh and Print; only text keeps it (Copy, Paste).
  window.addEventListener("contextmenu", (e) => {
    const text = e.target instanceof Element && e.target.closest("input, textarea, [contenteditable=true]");
    if (!text && !getSelection()?.toString()) e.preventDefault();
  });
  mountCaptionButtons(infoWindow === "about");
  // On the Mac the native menu closes them; the main window has the shell's keyboard map.
  if (infoWindow || previewProject || notesWindowParams()) closeWindowOnCtrlW();
}
if (infoWindow === "about") {
  // The stand-alone About window (13A): no shell, no sidebar.
  void import("./features/about/AboutWindow").then((m) =>
    m.mountAboutWindow(document.getElementById("root")!),
  );
} else if (infoWindow === "acknowledgements") {
  // The stand-alone Acknowledgements window (13B).
  void import("./features/about/AcknowledgementsWindow").then((m) =>
    m.mountAcknowledgementsWindow(document.getElementById("root")!),
  );
} else if (previewProject) {
  // The stand-alone preview window (03C, Issue 2b §B5): only the preview, no shell.
  void import("./features/preview/window").then((m) =>
    m.mountPreviewWindow(document.getElementById("root")!, previewProject),
  );
} else if (notesWindowParams()) {
  // The Notes window (03D, Issue 2b §C): notes list + reading area, no shell.
  void import("./features/notes/NotesWindow").then((m) =>
    m.mountNotesWindow(document.getElementById("root")!),
  );
} else {
  render(() => <App />, document.getElementById("root")!);
  // Shell first, then the area features and the launch overlay. `boot` awaits
  // `featuresReady()` before resolving the route.
  void featuresReady();
  void afterFirstPaint().then(mountLaunch);
}
