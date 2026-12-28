/**
 * Settings (Issue 13, boards 20H–20M) glyphs from Paper: the 16 px sidebar
 * icons for the new panes and the 14 px scope icons. Paths copied verbatim.
 */
import { createIcon } from "~/design/icons";

/** Sidebar › "New projects" (20H): page with a plus. */
export const NewProjectsIcon = createIcon("settings-new-projects", 16, 16, (sw) => (
  <>
    <path d="M9 2H4.5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h7a1 1 0 0 0 1-1V5.5L9 2z" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M8 7v4M6 9h4" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Sidebar › "Keyboard shortcuts" (20H): keyboard with dots and space bar. */
export const ShortcutsIcon = createIcon("settings-shortcuts", 16, 16, (sw) => (
  <>
    <rect x="1.5" y="3.5" width="13" height="9" rx="2" stroke-width={sw(1.2)} stroke-linecap="round" />
    <path d="M4 6.3h.1M6.6 6.3h.1M9.3 6.3h.1M11.9 6.3h.1M5 9.7h6" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));

/** Sidebar › This project › "Project" (20I): folder. */
export const ProjectIcon = createIcon("settings-project", 16, 16, (sw) => (
  <path
    d="M2.2 4.5a1 1 0 0 1 1-1h3l1.4 1.6h5.2a1 1 0 0 1 1 1v5.4a1 1 0 0 1-1 1H3.2a1 1 0 0 1-1-1z"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** Sidebar › This project › "Writing" (20J): lines with a tick. */
export const WritingIcon = createIcon("settings-writing", 16, 16, (sw) => (
  <>
    <path d="M2.5 4h11M2.5 7h11M2.5 10h6" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M10.5 12.5l1.2 1.2 2.3-2.6" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Sidebar › This project › "Backup" (20K): two arrows in a circle. */
export const BackupIcon = createIcon("settings-backup", 16, 16, (sw) => (
  <>
    <path d="M13 6.5A5.2 5.2 0 0 0 3.4 5M3 9.5a5.2 5.2 0 0 0 9.6 1.5" stroke-width={sw(1.2)} stroke-linecap="round" />
    <path d="M3.2 2.6v2.6h2.6M12.8 13.4v-2.6h-2.6" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Scope line › all projects: monitor. */
export const MonitorIcon = createIcon("settings-monitor", 14, 14, (sw) => (
  <>
    <rect x="1.5" y="2.2" width="11" height="7.6" rx="1.2" stroke-width={sw(1.1)} />
    <path d="M5 12h4M7 10v2" stroke-width={sw(1.1)} stroke-linecap="round" />
  </>
));

/** Scope line › this project: graduation cap. */
export const CapIcon = createIcon("settings-cap", 14, 14, (sw) => (
  <>
    <path d="M1.5 6 8 3.2 14.5 6 8 8.8z" stroke-width={sw(1.2)} stroke-linejoin="round" />
    <path d="M4.2 7.4v3.1c1 1 2.3 1.5 3.8 1.5s2.8-.5 3.8-1.5V7.4M14.5 6v3.6" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));

/** Project › Due date field: calendar. */
export const CalendarIcon = createIcon("settings-calendar", 14, 14, (sw) => (
  <>
    <rect x="1.5" y="2.5" width="11" height="10" rx="2" stroke-width={sw(1.1)} />
    <path d="M1.5 5.5h11M4.5 1.2v2.4M9.5 1.2v2.4" stroke-width={sw(1.1)} stroke-linecap="round" />
  </>
));
