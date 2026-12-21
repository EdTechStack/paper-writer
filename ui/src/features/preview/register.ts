/**
 * Light-weight registrations (imported at boot from `main.tsx`): the
 * Manuscript "preview" right pane (lazy component) and the preview deep links.
 * The main-window side of the preview window (cursor → `write://cursor`,
 * `write://reveal` → editor) lives in `~/features/write/previewWindow`.
 */
import { createComponent, lazy } from "solid-js";
import { registerRightPane } from "~/features/write/seams";
import { openPreviewWindow } from "~/features/write/previewWindow";
import type { PreviewPaneProps } from "./api";
import { registerPreviewScreens } from "./screens";

const LazyPane = lazy(() => import("./PreviewPane").then((m) => ({ default: m.PreviewPane })));

registerRightPane("preview", (p) =>
  createComponent(LazyPane, {
    get projectId() {
      return p.projectId;
    },
    variant: "pane",
    // ↗ opens the preview window (03C, Issue 2b §B5).
    onPopOut: () => void openPreviewWindow(p.projectId),
  } satisfies PreviewPaneProps),
);

registerPreviewScreens();
