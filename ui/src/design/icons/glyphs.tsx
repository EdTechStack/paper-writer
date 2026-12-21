/**
 * Toolbar / small glyphs. C3 rounded glyphs (Issue 5a) are re-exported from
 * `./c3`; legacy glyphs below remain where the appendix has no equivalent.
 */
import { createIcon, type IconComponent, type IconProps } from "./Icon";
import { BookOpen, Export } from "./c3";

export {
  Check,
  ChevronLeft,
  ChevronRight,
  Close,
  Create,
  Filter,
  Focus,
  FolderSmall,
  Import,
  NotesDoc,
  Plus,
  PreviewDoc,
  Search,
  SelectMode,
  WarningTriangle,
} from "./c3";

/** Right pane "Paper" = Reading glyph, existing name (14 px default). */
export const BookOpenSmall: IconComponent = Object.assign(
  (props: IconProps) => <BookOpen {...props} size={props.size ?? 14} />,
  { iconName: "book-open-small" },
);

/** "Export PDF" button = C3 Export, existing name (12 px default). */
export const ExportSmall: IconComponent = Object.assign(
  (props: IconProps) => <Export {...props} size={props.size ?? 12} />,
  { iconName: "export-small" },
);

/** ⌘K palette query row (18, 00F). */
export const SearchLarge = createIcon("search-large", 18, 18, (sw) => (
  <>
    <circle cx="7.8" cy="7.8" r="5.4" stroke-width={sw(1.6)} />
    <path d="M11.9 11.9L15.6 15.6" stroke-width={sw(1.6)} stroke-linecap="round" />
  </>
));

/** Page pill previous (12, 03A). */
export const ChevronLeftSmall = createIcon("chevron-left-small", 12, 12, (sw) => (
  <path d="M7.5 2.5L4 6l3.5 3.5" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Page pill next (12, 03A). */
export const ChevronRightSmall = createIcon("chevron-right-small", 12, 12, (sw) => (
  <path d="M4.5 2.5L8 6 4.5 9.5" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Project header up/down chevron (10×14, 01A). */
export const ChevronUpDown = createIcon("chevron-up-down", 10, 14, (sw) => (
  <path d="M2 5l3-3 3 3M2 9l3 3 3-3" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Popup button chevron (10×12, 10A). */
export const ChevronUpDownSmall = createIcon("chevron-up-down-small", 10, 12, (sw) => (
  <path
    d="M2.5 4.5L5 2l2.5 2.5M2.5 7.5L5 10l2.5-2.5"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** Inline select chevron (10, 00C "Template"). */
export const ChevronDown = createIcon("chevron-down", 10, 10, (sw) => (
  <path d="M2.5 4l2.5 2.5L7.5 4" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** "+ New Project…" menu row (16, 00E). */
export const PlusMenu = createIcon("plus-menu", 16, 16, (sw) => (
  <path d="M8 3v10M3 8h10" stroke-width={sw(1.4)} stroke-linecap="round" />
));

/** Match chip / checklist check (12, 11B 1.6, 11E 1.7, 11F badge 2.2). */
export const CheckBold = createIcon("check-bold", 12, 12, (sw) => (
  <path d="M2.5 6.2l2.3 2.3 4.7-5" stroke-width={sw(1.6)} stroke-linecap="round" stroke-linejoin="round" />
));

/** White check inside the green "Done" badge (12, 11D). */
export const CheckBadge = createIcon("check-badge", 12, 12, (sw) => (
  <path d="M2.6 6.3l2.2 2.2 4.6-5" stroke-width={sw(1.8)} stroke-linecap="round" stroke-linejoin="round" />
));

/** "Submitted" status chip (10, 00B). */
export const CheckSmall = createIcon("check-small", 10, 10, (sw) => (
  <path d="M2 5.2l2 2 4-4.4" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Current item in a menu (14, 00E). */
export const CheckMenu = createIcon("check-menu", 14, 14, (sw) => (
  <path d="M2.5 7.4l2.9 2.9 6.1-6.6" stroke-width={sw(1.7)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Summary row check (16, 11G). */
export const CheckLarge = createIcon("check-large", 16, 16, (sw) => (
  <path d="M3.5 8.3l3 3 6-6.6" stroke-width={sw(2)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Medallion check (22, white, 11G). */
export const CheckHero = createIcon("check-hero", 22, 22, (sw) => (
  <path d="M5.5 11.5l3.8 3.8 7.2-8" stroke-width={sw(2.6)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Toast success icon (28, 09B): filled circle in `color` (default success green) with a white check. */
export const CheckCircleFilled = createIcon("check-circle-filled", 28, 28, (sw) => (
  <>
    <circle cx="14" cy="14" r="14" fill="currentColor" stroke="none" />
    <path d="M8.6 14.3l3.6 3.5 7.2-7.6" stroke="#fff" stroke-width={sw(2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Info line (15, 11F). */
export const Info = createIcon("info", 15, 15, (sw) => (
  <>
    <circle cx="7.5" cy="7.5" r="6.2" stroke-width={sw(1.3)} />
    <path d="M7.5 6.8v3.6" stroke-width={sw(1.4)} stroke-linecap="round" />
    <circle cx="7.5" cy="4.7" r="0.85" fill="currentColor" stroke="none" />
  </>
));

/** "About 30 seconds left" (13, 11D). */
export const ClockSmall = createIcon("clock-small", 13, 13, (sw) => (
  <>
    <circle cx="6.5" cy="6.5" r="5.4" stroke-width={sw(1.2)} />
    <path d="M6.5 3.8v2.9l1.9 1.2" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Download size line (12, 11C). */
export const Download = createIcon("download", 12, 12, (sw) => (
  <path
    d="M6 1.5v6.5M3.3 5.5L6 8.2l2.7-2.7M2 10.5h8"
    stroke-width={sw(1.3)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** "Private" (12 viewBox, rendered 11 in 11F). */
export const Lock = createIcon("lock", 12, 12, (sw) => (
  <>
    <rect x="2.2" y="5.2" width="7.6" height="5.3" rx="1.2" stroke-width={sw(1.2)} />
    <path d="M3.9 5.2V3.9a2.1 2.1 0 0 1 4.2 0v1.3" stroke-width={sw(1.2)} />
  </>
));
