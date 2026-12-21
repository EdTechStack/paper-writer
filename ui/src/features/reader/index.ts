/**
 * PDF reader (Issue 3 §5): 02A Paper + margin notes, 02B Highlights and the
 * 03H Paper right pane of the Manuscript. Imported once for its side effects
 * (see `main.tsx`); the reader is its own lazy chunk (overview §9).
 */
import { lazy } from "solid-js";
import { registerRightPane } from "~/features/write/seams";
import { registerView } from "~/shell/router";
import "./screens";
import "./e2e";

export { openPaper, openPapers, openList, panePin, pinPanePaper, type OpenPapers, type PanePin, type ReaderTarget } from "./api";

registerView(
  "reader",
  lazy(() => import("./ReaderView").then((m) => ({ default: m.ReaderView }))),
);
registerRightPane(
  "paper",
  lazy(() => import("./PaperPane").then((m) => ({ default: m.PaperPane }))),
);
