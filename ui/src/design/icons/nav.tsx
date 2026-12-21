/**
 * Sidebar / navigation icons. The C3 rounded set (Issue 5a) is re-exported from
 * `./c3` under the names callers already use. Legacy 16 px glyphs below stay for
 * places the appendix does not cover (inspector toggle, grid views, settings
 * panes, backups).
 */
import { createIcon } from "./Icon";

export {
  AllNotes,
  AllPapers,
  AllProjects,
  Archive,
  BookOpen,
  Books,
  Cap,
  Clock,
  Doc,
  DocumentSettings,
  Export,
  Gear,
  Notes,
  Pencil,
  Person,
  Quote,
  SidebarLeft,
  Sync,
  Template,
} from "./c3";

/** Inspector toggle (01A toolbar "Tools" group); not in appendix A. */
export const SidebarRight = createIcon("sidebar-right", 16, 16, (sw) => (
  <>
    <rect x="1.5" y="2.5" width="13" height="11" rx="2.5" stroke-width={sw(1.2)} />
    <path d="M10 2.5v11" stroke-width={sw(1.2)} />
  </>
));

/** Grid view (palette / gallery); not in appendix A. */
export const Grid = createIcon("grid", 16, 16, (sw) => (
  <>
    <rect x="2" y="2" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="2" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="2" y="9" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="9" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
  </>
));

/** Grid view toggle (01A toolbar); not in appendix A. */
export const GridSmall = createIcon("grid-small", 16, 16, (sw) => (
  <>
    <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" stroke-width={sw(1.2)} />
    <rect x="9" y="2.5" width="4.5" height="4.5" rx="1" stroke-width={sw(1.2)} />
    <rect x="2.5" y="9" width="4.5" height="4.5" rx="1" stroke-width={sw(1.2)} />
    <rect x="9" y="9" width="4.5" height="4.5" rx="1" stroke-width={sw(1.2)} />
  </>
));

/** "All Projects" row in the project switcher (00E); not in appendix A. */
export const GridMenu = createIcon("grid-menu", 16, 16, (sw) => (
  <>
    <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="2.5" width="4.5" height="4.5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="2.5" y="9" width="4.5" height="4.5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="9" width="4.5" height="4.5" rx="1.2" stroke-width={sw(1.2)} />
  </>
));

/** Settings › "Editor" (10A; slightly different pencil). Not in appendix A. */
export const PencilAlt = createIcon("pencil-alt", 16, 16, (sw) => (
  <>
    <path d="M10.8 2.6l2.6 2.6-7.6 7.6-3.3.7.7-3.3z" stroke-width={sw(1.2)} stroke-linejoin="round" />
    <path d="M9.3 4.1l2.6 2.6" stroke-width={sw(1.2)} />
  </>
));

/** Settings › "Citations" (10A). Not in appendix A. */
export const QuoteAlt = createIcon("quote-alt", 16, 16, (sw) => (
  <path
    d="M3 10.5c0-3 1.2-5 3.5-6M3 10.5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0-3.6 0M9 10.5c0-3 1.2-5 3.5-6M9 10.5a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0-3.6 0"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
  />
));

/** Settings › "Export" (10A). Not in appendix A. */
export const ExportAlt = createIcon("export-alt", 16, 16, (sw) => (
  <>
    <path d="M8 10V2.5M5.2 5.2L8 2.4l2.8 2.8" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M3 8.5v4a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-4" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));

/** Settings › "General" (10A; rays without the outer ring). Not in appendix A. */
export const GearGeneral = createIcon("gear-general", 16, 16, (sw) => (
  <>
    <circle cx="8" cy="8" r="2.2" stroke-width={sw(1.2)} />
    <path
      d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.15 1.15M11.25 11.25l1.15 1.15M3.6 12.4l1.15-1.15M11.25 4.75l1.15-1.15"
      stroke-width={sw(1.2)}
      stroke-linecap="round"
    />
  </>
));

/** Sidebar footer backup indicator (Issue 4): a cloud when versions are backed up. */
export const Cloud = createIcon("cloud", 16, 16, (sw) => (
  <path
    d="M4.6 12.2h7a2.9 2.9 0 0 0 .4-5.8 4.1 4.1 0 0 0-7.9 1.1 2.5 2.5 0 0 0 .5 4.7Z"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** "Only on this Mac" backup state (cloud with a slash). */
export const CloudOff = createIcon("cloud-off", 16, 16, (sw) => (
  <>
    <path
      d="M4.6 12.2h7a2.9 2.9 0 0 0 .4-5.8 4.1 4.1 0 0 0-7.9 1.1 2.5 2.5 0 0 0 .5 4.7Z"
      stroke-width={sw(1.2)}
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path d="M2.8 2.8l10.4 10.4" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));
