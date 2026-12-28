/** Settings panel sizes (Issue 13 brief, values under "Values (keyboard)"). */
import type { PaneId } from "./panes";

export type PanelSize = { width: number; height: number };

export const PANEL_NORMAL: PanelSize = { width: 980, height: 680 };
/** "Keyboard shortcuts" page at a normal window width (20A). */
export const PANEL_LARGE: PanelSize = { width: 1300, height: 882 };
/** "Keyboard shortcuts" page under a window width of about 1240 px (20G). */
export const PANEL_LARGE_NARROW: PanelSize = { width: 1060, height: 680 };
export const NARROW_MAX_WIDTH = 1239;

export function settingsPanelSize(pane: PaneId, narrow: boolean): PanelSize {
  if (pane !== "shortcuts") return PANEL_NORMAL;
  return narrow ? PANEL_LARGE_NARROW : PANEL_LARGE;
}
