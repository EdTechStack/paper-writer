/**
 * Preview component contract (Issue 2 §3; owned by the preview slice).
 * `PreviewPane` is used in three places (Issue 2b):
 *  - `variant="pane"`: Manuscript right pane (03A), cursor-sync bar, page pill.
 *  - `variant="spread"`: Document Settings right column (04A), 2-up pages, `pages` filter, `overlays`.
 *  - `variant="window"` (Issue 2b): the stand-alone preview window (03C), page pill with zoom.
 *    (`"tab"` is gone with the editor tabs.)
 *  - `variant="sample"` (Issue 11): New Project's sample document from `source`, one whole page at first, page pill with zoom.
 * Issue 2b §B1: every variant has a selectable text layer; a click (pointer moved < 4 px)
 * jumps to the source, a drag selects text and never moves the editor cursor.
 */
import type { Accessor, JSX } from "solid-js";
import type { Jump, PageInfo } from "~/ipc/client";

/** Accent outline box + label pill drawn on a page (04A field focus). pt, page-relative. */
export type PreviewOverlay = {
  page: number;
  x_pt: number;
  y_pt: number;
  width_pt: number;
  height_pt: number;
  label?: string;
  /** `field` (default): outline box, pill above it. `page` (Issue 2b §B8): the whole page found by a click, pill on its top edge. */
  kind?: "field" | "page";
};

/** A `pages` entry drawn as one empty page (the size of the page after it): the pages left out. */
export const GAP_PAGE = -1;

/** Pages that are no project's build (New Project's sample document): view only, no text layer, no source jumps. */
export type PreviewSource = {
  pages: Accessor<PageInfo[]>;
  /** `scale` = shown CSS px per pt, so raster pages can be asked for sharp. */
  url: (page: number, hash: string, scale: number) => string;
  /** Called once with the way to move the pages. */
  nav?: (nav: { revealPage: (page: number, animated?: boolean) => void }) => void;
};

export type PreviewPaneProps = {
  projectId: string;
  variant: "pane" | "window" | "spread" | "sample";
  /** `variant="sample"`: the pages to show; `projectId` is not looked up then. */
  source?: PreviewSource;
  /**
   * Which page indices to show (default: all). 04A shows the front-matter pages,
   * with [`GAP_PAGE`] as one empty page where the left-out main text would be.
   */
  pages?: (all: PageInfo[]) => number[];
  overlays?: Accessor<PreviewOverlay[]>;
  /** Replaces the default "Preview" header content (04A: "Preview ● Live" + template select). */
  header?: JSX.Element;
  /** Click on a page: default opens the source location via `editorNav`; return `true` to handle it yourself. */
  onJump?: (jump: Jump) => boolean | void;
  /**
   * Issue 2b §B8 (Document Settings): when set, a click never jumps to the source;
   * the pane reports the clicked point instead (pt, page-relative). `onJump` is not called.
   */
  onPageClick?: (hit: { page: number; x_pt: number; y_pt: number }) => void;
  /** Pop-out ↗ button: opens the preview window (03C). Default: `openPreview(projectId)`. */
  onPopOut?: () => void;
  /** Window variant: initial zoom (1 = 100 %, `null` = fit width; default 100 %). */
  initialZoom?: number | null;
  /** Window variant: the zoom changed (persisted per project by the preview window). */
  onZoomChange?: (zoom: number | null) => void;
  /** The current page (0-based document index) changed (preview window subtitle). */
  onPageChange?: (page: number) => void;
};
