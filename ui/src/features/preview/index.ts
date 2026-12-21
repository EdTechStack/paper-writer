/**
 * Live preview feature (Issue 2 §3).
 *
 *   <PreviewPane projectId={id} variant="pane" | "window" | "spread" … />   (props: ./api.ts)
 *
 * The right-pane registration and deep links live in `./register` (imported at
 * boot from `main.tsx`); importing this module also registers them.
 */
import "./register";

export type { PreviewOverlay, PreviewPaneProps } from "./api";
export { GAP_PAGE } from "./api";
export { previewWindowProject } from "./platform";
export { PreviewPane } from "./PreviewPane";
