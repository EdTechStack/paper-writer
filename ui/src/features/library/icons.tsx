/**
 * Library glyphs, copied from Paper (01A batch bar + inspector, 01B drop card,
 * 01C result card, 01F collections, 01H empty state). Kept with the feature.
 */
import { createIcon } from "~/design/icons";

/** Batch bar "Open" (14, 01I). */
export const OpenArrow = createIcon("lib-open", 14, 14, (sw) => (
  <path d="M5.5 3H11v5.5M11 3L3.5 10.5" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Batch bar "Cite" (14, 01A). */
export const CiteQuote = createIcon("lib-cite", 14, 14, (sw) => (
  <path
    d="M3 4.5h3v3c0 1.5-.8 2.5-2.2 3M8 4.5h3v3c0 1.5-.8 2.5-2.2 3"
    stroke-width={sw(1.4)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** Batch bar "Add to collection" / 00G "Add to project…" (14). */
export const FolderPlus = createIcon("lib-folder-plus", 14, 14, (sw) => (
  <path
    d="M1.75 4.2c0-.7.5-1.2 1.2-1.2h2.4l1.2 1.3h4.5c.7 0 1.2.5 1.2 1.2v4.8c0 .7-.5 1.2-1.2 1.2H2.95c-.7 0-1.2-.5-1.2-1.2z M7 6.2v3.2M5.4 7.8h3.2"
    stroke-width={sw(1.3)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** Batch bar "Export BibTeX" (14). */
export const ExportDown = createIcon("lib-export-down", 14, 14, (sw) => (
  <path d="M7 2.5v6.5M4.2 6.4L7 9.2l2.8-2.8M2.5 11.5h9" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Batch bar close (12). */
export const CloseSmall = createIcon("lib-close", 12, 12, (sw) => (
  <path d="M3 3l6 6M9 3l-6 6" stroke-width={sw(1.5)} stroke-linecap="round" />
));

/** Inspector CITE KEY copy (14). */
export const Copy = createIcon("lib-copy", 14, 14, (sw) => (
  <>
    <rect x="4.5" y="4.5" width="7" height="7" rx="1.5" stroke-width={sw(1.1)} />
    <path d="M9.5 4.5V3.5c0-.6-.4-1-1-1h-5c-.6 0-1 .4-1 1v5c0 .6.4 1 1 1h1" stroke-width={sw(1.1)} />
  </>
));

/** Drop-zone row / empty state upload arrow (14, 01A/01H). */
export const Upload = createIcon("lib-upload", 14, 14, (sw) => (
  <path
    d="M7 9.5V2.5M4 5.2L7 2.2l3 3M2.5 9.5v1.2c0 .7.6 1.3 1.3 1.3h6.4c.7 0 1.3-.6 1.3-1.3V9.5"
    stroke-width={sw(1.4)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** 01J "Download missing PDFs" (12). */
export const DownloadSmall = createIcon("lib-download", 12, 12, (sw) => (
  <>
    <path d="M6 1.5v6.5M3.2 5.4L6 8.2l2.8-2.8M2 10.5h8" stroke-width={sw(1.3)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** 01B drop card download arrow (18). */
export const DropArrow = createIcon("lib-drop-arrow", 18, 18, (sw) => (
  <>
    <path d="M9 2.5v9M5 7.8L9 11.8l4-4" stroke-width={sw(1.7)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M3 12.5v1.5c0 .8.7 1.5 1.5 1.5h9c.8 0 1.5-.7 1.5-1.5v-1.5" stroke-width={sw(1.7)} stroke-linecap="round" />
  </>
));

/** 01B pending row spinner arc (14): track + accent quarter, rotated by CSS. */
export const PendingSpinner = createIcon("lib-pending-spinner", 14, 14, (sw) => (
  <>
    <circle cx="7" cy="7" r="5.5" stroke="#E5E5EA" stroke-width={sw(1.6)} />
    <path d="M7 1.5a5.5 5.5 0 0 1 5.5 5.5" stroke="var(--c-accent)" stroke-width={sw(1.6)} stroke-linecap="round" />
  </>
));

/** 01C cite key pencil (12). */
export const PencilSmall = createIcon("lib-pencil", 12, 12, (sw) => (
  <path d="M7.8 2.2l2 2L4.5 9.5 2 10l.5-2.5z" stroke-width={sw(1.1)} stroke-linejoin="round" />
));

/** 01C "PDF found" file check (12, green). */
export const FileCheck = createIcon("lib-file-check", 12, 12, (sw) => (
  <>
    <path d="M3 1.5h4l2.5 2.5v6.5H3z" stroke-width={sw(1.1)} stroke-linejoin="round" />
    <path d="M4.6 7l1.1 1.1 2-2.2" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** 01C/01F status "✓ Found on arXiv" (14, filled green circle). */
export const FoundCheck = createIcon("lib-found", 14, 14, (sw) => (
  <>
    <circle cx="7" cy="7" r="6.5" fill="var(--c-success)" stroke="none" />
    <path d="M4.2 7.2l1.9 1.9 3.8-4" stroke="#FFFFFF" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** 01C collection select chevron (10). */
export const ChevronSmall = createIcon("lib-chevron", 10, 10, (sw) => (
  <path d="M2.5 4l2.5 2.5L7.5 4" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** 01F collection folder (16). */
export const Folder = createIcon("lib-folder", 16, 16, (sw) => (
  <path d="M2 4.5c0-.6.4-1 1-1h3.2l1.3 1.5H13c.6 0 1 .4 1 1V12c0 .6-.4 1-1 1H3c-.6 0-1-.4-1-1z" stroke-width={sw(1.2)} stroke-linejoin="round" />
));

/** 01E search clear ⓧ glyph (8, white on a grey disc). */
export const ClearX = createIcon("lib-clear", 8, 8, (sw) => <path d="M2 2l4 4M6 2L2 6" stroke-width={sw(1.4)} stroke-linecap="round" />);
