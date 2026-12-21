/**
 * Issue 7 `about-help`: About/Acknowledgements windows, Help menu actions and the
 * Typst/LaTeX Basics sheets. Imported once by the feature loader after first paint.
 */
import { unwrap, ipc } from "~/ipc/client";
import { registerAction } from "~/shell/actions";
import { router } from "~/shell/router";
import { registerOverlay } from "~/shell/slots";
import { projectById } from "~/shell/stores";
import { openExternal } from "~/features/preview/platform";
import { AboutWindow, mountAboutWindow } from "./AboutWindow";
import { AcknowledgementsWindow, mountAcknowledgementsWindow } from "./AcknowledgementsWindow";
import { LatexBasicsSheet, TypstBasicsSheet, openLatexBasics, openTypstBasics } from "./BasicsSheet";
import { InfoStage } from "./InfoStage";
import { registerAboutScreens } from "./screens";
import { aboutInfo, openAboutWindow } from "./window";

/** The open project's engine ("typst" | "latex"), else undefined. */
function currentEngine(): string | undefined {
  const route = router.current();
  if (route.kind !== "project" && route.kind !== "reader") return undefined;
  return projectById(route.projectId)?.engine;
}

function openDocs() {
  void aboutInfo()
    .then((info) => openExternal(info.docs_url))
    .catch((e) => console.warn("[about] could not read the docs URL", e));
}

function openDiscussions() {
  void aboutInfo()
    .then((info) => openExternal(info.discussions_url))
    .catch((e) => console.warn("[about] could not read the discussions URL", e));
}

function reportBug() {
  void unwrap(ipc.helpBugReportUrl(currentEngine() ?? null))
    .then((url) => openExternal(url))
    .catch((e) => console.warn("[help] could not build the bug URL", e));
}

registerOverlay("about-stage", InfoStage);
registerOverlay("typst-basics", TypstBasicsSheet);
registerOverlay("latex-basics", LatexBasicsSheet);
registerAboutScreens();

registerAction("app.about", () => void openAboutWindow());
registerAction("help.open", openDocs);
registerAction("help.typst-basics", openTypstBasics);
registerAction("help.latex-basics", openLatexBasics);
registerAction("help.report-bug", reportBug);
registerAction("help.discussions", openDiscussions);

export { AboutWindow, AcknowledgementsWindow, mountAboutWindow, mountAcknowledgementsWindow };
