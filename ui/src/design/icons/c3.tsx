/**
 * C3 rounded mono icon set (Issue 5a appendix A). 24 viewBox, stroke 2, round
 * caps/joins. Every glyph has an outline `off` form; selected/toggled glyphs
 * also have an `on` form (details cut out in white). Paths copied verbatim.
 *
 * The exporting files (`nav`, `glyphs`, `notes`, `reader`, `history`) re-export
 * these so `~/design/icons` keeps its existing names. See `index.ts` for the
 * glyph → export table.
 */
import type { JSX } from "solid-js";
import { createIcon, type Body, type IconComponent } from "./Icon";

/** C3 glyph: 24 grid, stroke 2, outline + optional filled twin. */
function c3(name: string, off: Body, on?: Body, size = 16): IconComponent {
  return createIcon(name, 24, 24, { off, on, strokeWidth: 2, size });
}

// ── Sidebar / home ──────────────────────────────────────────────────────────

/** All Projects = house. */
export const AllProjects = c3(
  "all-projects",
  () => <path d="M4 10.6c0-.6.3-1.2.8-1.6l6-4.7a2 2 0 0 1 2.4 0l6 4.7c.5.4.8 1 .8 1.6V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" />,
  () => (
    <>
      <path d="M4 10.6c0-.6.3-1.2.8-1.6l6-4.7a2 2 0 0 1 2.4 0l6 4.7c.5.4.8 1 .8 1.6V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z" fill="currentColor" />
      <path d="M9.5 15c1.5 1.2 3.5 1.2 5 0" stroke="white" />
    </>
  ),
);

/** Theses = mortarboard (kept name `Cap`). */
export const Cap = c3(
  "cap",
  () => (
    <>
      <path d="M2.5 9.5L12 5l9.5 4.5L12 14z" />
      <path d="M6.5 11.8V16c0 1.5 2.5 3 5.5 3s5.5-1.5 5.5-3v-4.2" />
      <path d="M21.5 9.5V14" />
    </>
  ),
  () => (
    <>
      <path d="M6.5 11.8V16c0 1.5 2.5 3 5.5 3s5.5-1.5 5.5-3v-4.2L12 14.4z" fill="currentColor" />
      <path d="M2.5 9.5L12 5l9.5 4.5L12 14z" fill="currentColor" />
      <path d="M6.8 12.6L12 15.1l5.2-2.5" stroke="white" stroke-width="1.6" />
      <path d="M21.5 9.5V14" />
    </>
  ),
);

/** Papers & Reports = page with a folded corner (kept name `Doc`). */
export const Doc = c3(
  "doc",
  () => (
    <>
      <path d="M7 3h6.5L19 8.5V19a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" />
      <path d="M13 3.5v4a1.5 1.5 0 0 0 1.5 1.5h4" />
      <path d="M9 13h6M9 16.5h4" />
    </>
  ),
  () => (
    <>
      <path d="M7 3h6.5L19 8.5V19a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z" fill="currentColor" />
      <path d="M13 3.5v4a1.5 1.5 0 0 0 1.5 1.5h4" stroke="white" stroke-width="1.6" />
      <path d="M9 13h6M9 16.5h4" stroke="white" />
    </>
  ),
);

/** Archive. */
export const Archive = c3(
  "archive",
  () => (
    <>
      <rect x="3" y="4" width="18" height="5" rx="2" />
      <path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9" />
      <path d="M10 13h4" />
    </>
  ),
  () => (
    <>
      <rect x="3" y="4" width="18" height="5" rx="2" fill="currentColor" />
      <path d="M5 11.5h14V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z" fill="currentColor" />
      <path d="M10 15h4" stroke="white" />
    </>
  ),
);

/** All Papers = two stacked pages. */
export const AllPapers = c3(
  "all-papers",
  () => (
    <>
      <path d="M16 6.5V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h1.5" />
      <rect x="8" y="7" width="12" height="14" rx="2.5" />
      <path d="M11.5 12h5M11.5 15.5h3" />
    </>
  ),
  () => (
    <>
      <path d="M16 6.5V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h1.5" />
      <rect x="8" y="7" width="12" height="14" rx="2.5" fill="currentColor" />
      <path d="M11.5 12h5M11.5 15.5h3" stroke="white" />
    </>
  ),
);

/** All Notes = two stacked note cards. */
export const AllNotes = c3(
  "all-notes",
  () => (
    <>
      <path d="M7 7V5.5A2.5 2.5 0 0 1 9.5 3h9A2.5 2.5 0 0 1 21 5.5v9a2.5 2.5 0 0 1-2.5 2.5H17" />
      <rect x="3" y="7" width="14" height="14" rx="2.5" />
      <path d="M7 12h6M7 15.5h4" />
    </>
  ),
  () => (
    <>
      <path d="M7 7V5.5A2.5 2.5 0 0 1 9.5 3h9A2.5 2.5 0 0 1 21 5.5v9a2.5 2.5 0 0 1-2.5 2.5H17" />
      <rect x="3" y="7" width="14" height="14" rx="2.5" fill="currentColor" />
      <path d="M7 12h6M7 15.5h4" stroke="white" />
    </>
  ),
);

/** Templates = page with a header band (kept name `Template`). */
export const Template = c3(
  "template",
  () => (
    <>
      <rect x="4" y="3" width="16" height="18" rx="3" />
      <path d="M4 9h16M10 9v12" />
    </>
  ),
  () => (
    <>
      <rect x="4" y="3" width="16" height="18" rx="3" fill="currentColor" />
      <path d="M5 9.5h14M10.5 10v10" stroke="white" stroke-width="1.6" />
    </>
  ),
);

/** Library = three book spines, one tilted (kept name `Books`). */
export const Books = c3(
  "books",
  () => (
    <>
      <rect x="3.5" y="4" width="4.5" height="16" rx="1.5" />
      <rect x="9.5" y="4" width="4.5" height="16" rx="1.5" />
      <rect x="15.5" y="4.5" width="4.5" height="15.5" rx="1.5" transform="rotate(-12 17.75 12.25)" />
    </>
  ),
  () => (
    <>
      <rect x="3.5" y="4" width="4.5" height="16" rx="1.5" fill="currentColor" />
      <rect x="9.5" y="4" width="4.5" height="16" rx="1.5" fill="currentColor" />
      <rect x="15.5" y="4.5" width="4.5" height="15.5" rx="1.5" transform="rotate(-12 17.75 12.25)" fill="currentColor" />
      <path d="M5.75 8v1.5M11.75 8v1.5" stroke="white" stroke-width="1.6" />
    </>
  ),
);

/** Reading = open book (kept name `BookOpen`). */
export const BookOpen = c3(
  "book-open",
  () => (
    <>
      <path d="M12 7c-1.8-1.6-4.5-2.2-8-2v13c3.5-.2 6.2.4 8 2 1.8-1.6 4.5-2.2 8-2V5c-3.5-.2-6.2.4-8 2z" />
      <path d="M12 7v13" />
    </>
  ),
  () => (
    <>
      <path d="M12 7c-1.8-1.6-4.5-2.2-8-2v13c3.5-.2 6.2.4 8 2 1.8-1.6 4.5-2.2 8-2V5c-3.5-.2-6.2.4-8 2z" fill="currentColor" />
      <path d="M12 8v10.5" stroke="white" stroke-width="1.6" />
    </>
  ),
);

/** Notes = page with lines. */
export const Notes = c3(
  "notes",
  () => (
    <>
      <rect x="4" y="3" width="16" height="18" rx="3" />
      <path d="M8 8h8M8 12h8M8 16h5" />
    </>
  ),
  () => (
    <>
      <rect x="4" y="3" width="16" height="18" rx="3" fill="currentColor" />
      <path d="M8 8h8M8 12h8M8 16h5" stroke="white" />
    </>
  ),
);

/** Manuscript = pencil (kept name `Pencil`). */
export const Pencil = c3(
  "pencil",
  () => (
    <>
      <path d="M15.5 4.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z" />
      <path d="M13.5 6.5l3 3" />
    </>
  ),
  () => (
    <>
      <path d="M15.5 4.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z" fill="currentColor" />
      <path d="M13.5 6.5l3 3" stroke="white" stroke-width="1.6" />
    </>
  ),
);

/** Document Settings = two sliders. */
export const DocumentSettings = c3(
  "document-settings",
  () => (
    <>
      <path d="M4 7h8.5M17.5 7H20M4 17h2.5M11.5 17H20" />
      <circle cx="15" cy="7" r="2.5" />
      <circle cx="9" cy="17" r="2.5" />
    </>
  ),
  () => (
    <>
      <path d="M4 7h8.5M17.5 7H20M4 17h2.5M11.5 17H20" />
      <circle cx="15" cy="7" r="2.8" fill="currentColor" />
      <circle cx="9" cy="17" r="2.8" fill="currentColor" />
    </>
  ),
);

/** Citations = closing quote marks (kept name `Quote`). */
export const Quote = c3(
  "quote",
  () => (
    <>
      <path d="M10 11H6.5A1.5 1.5 0 0 1 5 9.5v-2A1.5 1.5 0 0 1 6.5 6h2A1.5 1.5 0 0 1 10 7.5V12c0 3-1.5 5-4 6" />
      <path d="M19 11h-3.5A1.5 1.5 0 0 1 14 9.5v-2A1.5 1.5 0 0 1 15.5 6h2A1.5 1.5 0 0 1 19 7.5V12c0 3-1.5 5-4 6" />
    </>
  ),
  () => (
    <>
      <rect x="5" y="6" width="5" height="5.5" rx="1.5" fill="currentColor" />
      <rect x="14" y="6" width="5" height="5.5" rx="1.5" fill="currentColor" />
      <path d="M10 10v2c0 3-1.5 5-4 6M19 10v2c0 3-1.5 5-4 6" />
    </>
  ),
);

/** History = clock with a counter-clockwise arrow (kept name `Clock`). */
export const Clock = c3(
  "clock",
  () => (
    <>
      <path d="M3.5 12a8.5 8.5 0 1 0 2.5-6" />
      <path d="M3.5 4.5v4h4" />
      <path d="M12 8v4.5l3 2" />
    </>
  ),
  () => (
    <>
      <path d="M3.5 12a8.5 8.5 0 1 0 2.5-6" fill="currentColor" />
      <path d="M3.5 4.5v4h4" />
      <path d="M12 8v4.5l3 2" stroke="white" />
    </>
  ),
);

/** Export = tray with an up arrow. */
export const Export = c3(
  "export",
  () => (
    <>
      <path d="M12 14V4M8 7.5l4-4 4 4" />
      <path d="M5 11.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-6.5" />
    </>
  ),
  () => (
    <>
      <path d="M5 11.5h3.5v1a3.5 3.5 0 0 0 7 0v-1H19V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2z" fill="currentColor" />
      <path d="M12 12.5V4M8 7.5l4-4 4 4" />
    </>
  ),
);

/** Settings = gear (kept name `Gear`). */
export const Gear = c3(
  "gear",
  () => (
    <>
      <path d="M12 3l1.9 1.8 2.6-.4.9 2.5 2.5.9-.4 2.6L21 12l-1.5 1.6.4 2.6-2.5.9-.9 2.5-2.6-.4L12 21l-1.9-1.8-2.6.4-.9-2.5-2.5-.9.4-2.6L3 12l1.5-1.6-.4-2.6 2.5-.9.9-2.5 2.6.4z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  () => (
    <>
      <path d="M12 3l1.9 1.8 2.6-.4.9 2.5 2.5.9-.4 2.6L21 12l-1.5 1.6.4 2.6-2.5.9-.9 2.5-2.6-.4L12 21l-1.9-1.8-2.6.4-.9-2.5-2.5-.9.4-2.6L3 12l1.5-1.6-.4-2.6 2.5-.9.9-2.5 2.6.4z" fill="currentColor" />
      <circle cx="12" cy="12" r="2.6" stroke="white" stroke-width="1.8" />
    </>
  ),
);

/** Sidebar toggle (kept name `SidebarLeft`). */
export const SidebarLeft = c3(
  "sidebar-left",
  () => (
    <>
      <rect x="3" y="4.5" width="18" height="15" rx="3" />
      <path d="M9 4.5v15" />
    </>
  ),
  () => (
    <>
      <path d="M3 7.5a3 3 0 0 1 3-3h3v15H6a3 3 0 0 1-3-3z" fill="currentColor" />
      <rect x="3" y="4.5" width="18" height="15" rx="3" />
    </>
  ),
);

/** Sync = two circular arrows. */
export const Sync = c3(
  "sync",
  () => (
    <>
      <path d="M19.5 10A7.8 7.8 0 0 0 5.6 7.5L4.5 9" />
      <path d="M4.5 5v4h4" />
      <path d="M4.5 14a7.8 7.8 0 0 0 13.9 2.5L19.5 15" />
      <path d="M19.5 19v-4h-4" />
    </>
  ),
);

/** Account = person (kept name `Person`). */
export const Person = c3("person", () => (
  <>
    <circle cx="12" cy="8" r="4" />
    <path d="M5 19.5c0-3.3 3.1-5.5 7-5.5s7 2.2 7 5.5a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1z" />
  </>
));

// ── Toolbar toggles / tools ─────────────────────────────────────────────────

/** Preview = eye (kept name `PreviewDoc`). */
export const PreviewDoc = c3(
  "preview-doc",
  () => (
    <>
      <path d="M2.5 12c2-4.2 5.4-6.5 9.5-6.5s7.5 2.3 9.5 6.5c-2 4.2-5.4 6.5-9.5 6.5S4.5 16.2 2.5 12z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  () => (
    <>
      <path d="M2.5 12c2-4.2 5.4-6.5 9.5-6.5s7.5 2.3 9.5 6.5c-2 4.2-5.4 6.5-9.5 6.5S4.5 16.2 2.5 12z" fill="currentColor" />
      <circle cx="12" cy="12" r="2.8" stroke="white" stroke-width="1.8" />
    </>
  ),
  14,
);

/** Notes pane / Reader Comment = speech bubble (kept name `NotesDoc`). */
export const NotesDoc = c3(
  "notes-doc",
  () => (
    <>
      <path d="M11 3.5a7.3 7.3 0 0 0-6.5 10.3L3.5 17.5l3.9-1A7.3 7.3 0 1 0 11 3.5z" />
      <path d="M19.4 11.8a5.3 5.3 0 0 1-1 6.6l.9 2.6-2.9-.8a5.4 5.4 0 0 1-4.6-.6" />
      <circle cx="7.8" cy="10.5" r=".6" fill="currentColor" />
      <circle cx="11" cy="10.5" r=".6" fill="currentColor" />
      <circle cx="14.2" cy="10.5" r=".6" fill="currentColor" />
    </>
  ),
  () => (
    <>
      <path d="M11 3.5a7.3 7.3 0 0 0-6.5 10.3L3.5 17.5l3.9-1A7.3 7.3 0 1 0 11 3.5z" fill="currentColor" />
      <path d="M19.4 11.8a5.3 5.3 0 0 1-1 6.6l.9 2.6-2.9-.8a5.4 5.4 0 0 1-4.6-.6" />
      <circle cx="7.8" cy="10.5" r=".6" fill="white" stroke="white" />
      <circle cx="11" cy="10.5" r=".6" fill="white" stroke="white" />
      <circle cx="14.2" cy="10.5" r=".6" fill="white" stroke="white" />
    </>
  ),
  14,
);

/** Folder pane (kept name `FolderSmall`). */
export const FolderSmall = c3(
  "folder-small",
  () => <path d="M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2h7.2a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" />,
  () => (
    <>
      <path d="M3.5 7.5a2 2 0 0 1 2-2h3.8l2 2h7.2a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" fill="currentColor" />
      <path d="M4.5 10h15" stroke="white" stroke-width="1.6" />
    </>
  ),
  14,
);

/** Highlight tool (kept name `ToolHighlight`). */
export const ToolHighlight = c3(
  "tool-highlight",
  () => (
    <>
      <path d="M13.6 4.9a2 2 0 0 1 2.8 0l2.7 2.7a2 2 0 0 1 0 2.8L11 18.5H7.5l-2-2V13z" />
      <path d="M10 8.5l5.5 5.5" />
      <path d="M3.5 21h8" />
    </>
  ),
  () => (
    <>
      <path d="M13.6 4.9a2 2 0 0 1 2.8 0l2.7 2.7a2 2 0 0 1 0 2.8L11 18.5H7.5l-2-2V13z" fill="currentColor" />
      <path d="M10.3 8.8l4.9 4.9" stroke="white" stroke-width="1.6" />
      <path d="M3.5 21h8" />
    </>
  ),
  16,
);

/** Reader Select = pointer tool (kept name `ToolSelect`). */
export const ToolSelect = c3(
  "tool-select",
  () => <path d="M5.5 4.8l13.3 5.1a.6.6 0 0 1 0 1.1l-5.6 2.1-2.1 5.6a.6.6 0 0 1-1.1 0L4.8 5.5a.5.5 0 0 1 .7-.7z" />,
  () => <path d="M5.5 4.8l13.3 5.1a.6.6 0 0 1 0 1.1l-5.6 2.1-2.1 5.6a.6.6 0 0 1-1.1 0L4.8 5.5a.5.5 0 0 1 .7-.7z" fill="currentColor" />,
  16,
);

/** Draw tool (kept name `ToolArea`). */
export const ToolArea = c3(
  "tool-area",
  () => <path d="M3.5 17c2.5-5 4.5-9.5 6.5-9.5s-.5 9 2.5 9 3.5-6 8-6.5" />,
  () => (
    <>
      <rect x="1.5" y="3.5" width="21" height="17" rx="5" fill="currentColor" />
      <path d="M4.5 16c2.3-4.3 4-8 5.7-8s-.5 7.7 2.2 7.7 3-5 7-5.5" stroke="white" />
    </>
  ),
  16,
);

/** Pin. */
export const Pin = c3(
  "pin",
  () => (
    <>
      <path d="M9 3.5h6M10 3.5v5.2L7 13h10l-3-4.3V3.5M12 13v7.5" />
    </>
  ),
  () => (
    <>
      <path d="M10 3.5h4v5.2L17 13H7l3-4.3z" fill="currentColor" />
      <path d="M9 3.5h6M12 13v7.5" />
    </>
  ),
  16,
);

// ── Actions and status ──────────────────────────────────────────────────────

/** Back (kept name `ChevronLeft`). */
export const ChevronLeft = c3("chevron-left", () => <path d="M14.5 6l-6 6 6 6" />, undefined, 14);

/** Forward (kept name `ChevronRight`). */
export const ChevronRight = c3("chevron-right", () => <path d="M9.5 6l6 6-6 6" />, undefined, 14);

/** Search. */
export const Search = c3("search", () => (
  <>
    <circle cx="11" cy="11" r="6.5" />
    <path d="M16 16l4 4" />
  </>
), undefined, 14);

/** Add (kept name `Plus`). */
export const Plus = c3("plus", () => <path d="M12 5v14M5 12h14" />, undefined, 12);

/** Focus. */
export const Focus = c3("focus", () => (
  <path d="M4 9V6.5A2.5 2.5 0 0 1 6.5 4H9M15 4h2.5A2.5 2.5 0 0 1 20 6.5V9M20 15v2.5a2.5 2.5 0 0 1-2.5 2.5H15M9 20H6.5A2.5 2.5 0 0 1 4 17.5V15" />
), undefined, 14);

/** Milestone flag (kept name `MilestoneFlag`). */
export const MilestoneFlag = c3("milestone-flag", () => (
  <>
    <path d="M5.5 21V4.5" />
    <path d="M5.5 4.5h11.3a.7.7 0 0 1 .6 1L15.5 9l1.9 3.5a.7.7 0 0 1-.6 1H5.5" />
  </>
), undefined, 9);

/** Milestone flag, small (kept name `MilestoneFlagSm`). */
export const MilestoneFlagSm = c3("milestone-flag-sm", () => (
  <>
    <path d="M5.5 21V4.5" />
    <path d="M5.5 4.5h11.3a.7.7 0 0 1 .6 1L15.5 9l1.9 3.5a.7.7 0 0 1-.6 1H5.5" />
  </>
), undefined, 10);

/** Restore (kept name `RestoreArrow`). */
export const RestoreArrow = c3("restore-arrow", () => (
  <>
    <path d="M4.5 13.5A7.5 7.5 0 1 0 7 7.2L4.5 9.5" />
    <path d="M4.5 5v4.5H9" />
  </>
), undefined, 13);

/** Copy. */
export const Copy = c3("copy", () => (
  <>
    <rect x="8.5" y="8.5" width="11.5" height="11.5" rx="3" />
    <path d="M15.5 8.5V7a3 3 0 0 0-3-3H7a3 3 0 0 0-3 3v5.5a3 3 0 0 0 3 3h1.5" />
  </>
), undefined, 14);

/** New window (kept name `PopOut`). */
export const PopOut = c3("pop-out", () => (
  <>
    <path d="M14 4h6v6M20 4l-8.5 8.5" />
    <path d="M18 14v3a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V9a3 3 0 0 1 3-3h3" />
  </>
), undefined, 14);

/** Link (kept name `LinkChain`). */
export const LinkChain = c3("link-chain", () => (
  <>
    <path d="M10 14a4 4 0 0 0 5.7 0l3.1-3.1a4 4 0 0 0-5.7-5.7l-1.2 1.2" />
    <path d="M14 10a4 4 0 0 0-5.7 0l-3.1 3.1a4 4 0 0 0 5.7 5.7l1.2-1.2" />
  </>
), undefined, 16);

/** More (kept name `MoreDots`). */
export const MoreDots = c3("more-dots", () => (
  <>
    <circle cx="5.5" cy="12" r="1.5" fill="currentColor" />
    <circle cx="12" cy="12" r="1.5" fill="currentColor" />
    <circle cx="18.5" cy="12" r="1.5" fill="currentColor" />
  </>
), undefined, 16);

/** Close. */
export const Close = c3("close", () => <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />, undefined, 12);

/** Done (kept name `Check`). */
export const Check = c3("check", () => <path d="M5 12.5l4.5 4.5L19 7.5" />, undefined, 12);

/** Warning. */
export const WarningTriangle = c3("warning-triangle", () => (
  <>
    <path d="M10.3 4.6a2 2 0 0 1 3.4 0l7 12.2a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3z" />
    <path d="M12 9.5v4M12 16.8v.1" />
  </>
));

/** Import. */
export const Import = c3("import", () => (
  <>
    <path d="M12 4v10M8 10.5l4 4 4-4" />
    <path d="M5 14.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-3.5" />
  </>
), undefined, 14);

/** Filter & sort. */
export const Filter = c3("filter", () => <path d="M4 7h16M7 12h10M10 17h4" />);

/** Select mode = check in a circle. */
export const SelectMode = c3(
  "select-mode",
  () => (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M8.5 12.2l2.4 2.4 4.6-4.8" />
    </>
  ),
  () => (
    <>
      <circle cx="12" cy="12" r="8.5" fill="white" stroke="white" />
      <path d="M8.5 12.2l2.4 2.4 4.6-4.8" stroke="#1D1D1F" />
    </>
  ),
  17,
);

/** Create "+", white on the blue circle (stroke 2.2 per board C3). */
export const Create: IconComponent = createIcon("create", 24, 24, {
  off: () => <path d="M12 5v14M5 12h14" />,
  strokeWidth: 2.2,
  size: 16,
});

/** Shared C3 JSX helper type (kept for the file's own signatures). */
export type C3Body = () => JSX.Element;
