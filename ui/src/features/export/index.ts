/**
 * Export (Issue 2 §7): Export page (09A/09B), Export sheet (06A, ⌘⇧E), toasts
 * and deep links. Imported once for its side effects (see `main.tsx`).
 */
import { lazy } from "solid-js";
import { registerAction } from "~/shell/actions";
import { registerOverlay } from "~/shell/slots";
import { registerView } from "~/shell/router";
import { exportAction, ExportSheetHost } from "./ExportSheet";
import { listenExportEvents } from "./store";
import "./screens";

export { openExportSheet } from "./ExportSheet";

registerView(
  "project:export",
  lazy(() => import("./ExportView").then((m) => ({ default: m.ExportView }))),
);
registerOverlay("export-sheet", ExportSheetHost);
registerAction("export.pdf", exportAction);
listenExportEvents();
