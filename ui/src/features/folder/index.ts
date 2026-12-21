/**
 * Folder feature (Issue 2b §B4): registers the Folder right pane and the
 * non-text file viewer (both lazy chunks) and the 03F deep link. Keep this
 * module light: it is part of the main bundle.
 */
import { createComponent, lazy } from "solid-js";
import { registerFileViewer, registerRightPane } from "~/features/write/seams";
import { trackLastTypFile } from "./api";
import { registerFolderScreens } from "./screens";

const LazyPane = lazy(() => import("./FolderPane").then((m) => ({ default: m.FolderPane })));
const LazyViewer = lazy(() => import("./FileViewer"));

registerRightPane("folder", (p) =>
  createComponent(LazyPane, {
    get projectId() {
      return p.projectId;
    },
  }),
);
registerFileViewer((p) =>
  createComponent(LazyViewer, {
    get projectId() {
      return p.projectId;
    },
    get path() {
      return p.path;
    },
  }),
);
trackLastTypFile();
registerFolderScreens();
