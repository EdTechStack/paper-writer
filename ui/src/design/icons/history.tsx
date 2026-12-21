/** History icons: C3 rounded actions (Issue 5a) plus Issue 4 timeline glyphs. */
import { createIcon } from "./Icon";

export { MilestoneFlag, MilestoneFlagSm, RestoreArrow } from "./c3";

/** "Save Version…" bookmark (05A toolbar, 12). */
export const Bookmark = createIcon("bookmark", 12, 12, (sw) => (
  <path d="M3 1.8h6v8.6L6 8.4l-3 2z" stroke-width={sw(1.3)} stroke-linejoin="round" />
));

/** Base → target arrow in the compare header (05A, 14×10). */
export const CompareArrow = createIcon("compare-arrow", 14, 10, (sw) => (
  <path d="M1 5h11M8.5 1.5L12 5 8.5 8.5" stroke-width={sw(1.3)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Change navigation in the glass pill (05A, 10). */
export const PillUp = createIcon("pill-up", 10, 10, (sw) => (
  <path d="M2 6.5L5 3.5l3 3" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));
export const PillDown = createIcon("pill-down", 10, 10, (sw) => (
  <path d="M2 3.5l3 3 3-3" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));
