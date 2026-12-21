/**
 * 04A glyphs: exact Paper paths (artboard J81-0) for the TITLE PAGE /
 * TYPOGRAPHY rows, the drag handle, chevrons and the preview hint. The
 * Münster-only fields (Email `at`, Student ID `id`, Location `pin`) have no
 * Paper glyph; they are drawn in the same 16 px / 1.5 stroke style.
 */
import { createIcon, iconByName, type IconComponent } from "~/design/icons";

export const FieldTitle = createIcon("fm-title", 16, 16, (sw) => <path d="M3 3.5h10M8 3.5v9.5" stroke-width={sw(1.5)} stroke-linecap="round" />);

export const FieldPerson = createIcon("fm-person", 16, 16, (sw) => (
  <>
    <circle cx="8" cy="5.5" r="2.75" stroke-width={sw(1.5)} />
    <path d="M2.75 13.5c.6-2.4 2.7-3.9 5.25-3.9s4.65 1.5 5.25 3.9" stroke-width={sw(1.5)} stroke-linecap="round" />
  </>
));

export const FieldCap = createIcon("fm-cap", 16, 16, (sw) => (
  <>
    <path d="M1.75 6.25L8 3l6.25 3.25L8 9.5z" stroke-width={sw(1.5)} stroke-linejoin="round" />
    <path d="M4.25 7.6v3.4c1 .9 2.3 1.4 3.75 1.4s2.75-.5 3.75-1.4V7.6" stroke-width={sw(1.5)} stroke-linejoin="round" />
  </>
));

export const FieldPeople = createIcon("fm-people", 16, 16, (sw) => (
  <>
    <circle cx="6" cy="5.75" r="2.5" stroke-width={sw(1.5)} />
    <path d="M1.75 13.25c.5-2.1 2.2-3.4 4.25-3.4s3.75 1.3 4.25 3.4" stroke-width={sw(1.5)} stroke-linecap="round" />
    <path d="M11 3.75a2.4 2.4 0 010 4.4M12.5 9.9c1 .6 1.6 1.9 1.85 3.35" stroke-width={sw(1.5)} stroke-linecap="round" />
  </>
));

export const FieldBuilding = createIcon("fm-building", 16, 16, (sw) => (
  <path
    d="M2 6l6-3 6 3M3.5 6.5v5.5M6.5 6.5v5.5M9.5 6.5v5.5M12.5 6.5v5.5M2 13.25h12"
    stroke-width={sw(1.5)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

export const FieldCalendar = createIcon("fm-calendar", 16, 16, (sw) => (
  <>
    <rect x="2.25" y="3.25" width="11.5" height="10.5" rx="2" stroke-width={sw(1.5)} />
    <path d="M2.25 6.75h11.5M5.5 1.75v3M10.5 1.75v3" stroke-width={sw(1.5)} stroke-linecap="round" />
  </>
));

export const FieldImage = createIcon("fm-image", 16, 16, (sw) => (
  <>
    <rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2" stroke-width={sw(1.5)} />
    <path d="M2.5 11l3.2-3.2 2.6 2.6 1.7-1.7 3.5 3.3" stroke-width={sw(1.5)} stroke-linejoin="round" />
  </>
));

export const FieldAt = createIcon("fm-at", 16, 16, (sw) => (
  <>
    <circle cx="8" cy="8" r="2.5" stroke-width={sw(1.5)} />
    <path d="M10.5 5.75v3.1c0 1 .65 1.65 1.5 1.65s1.75-.75 1.75-2.5A5.75 5.75 0 108 13.75c1.1 0 2-.25 2.8-.7" stroke-width={sw(1.5)} stroke-linecap="round" />
  </>
));

export const FieldId = createIcon("fm-id", 16, 16, (sw) => (
  <>
    <rect x="1.75" y="3.25" width="12.5" height="9.5" rx="2" stroke-width={sw(1.5)} />
    <circle cx="5.75" cy="7.25" r="1.5" stroke-width={sw(1.5)} />
    <path d="M3.75 10.5c.4-.9 1.1-1.35 2-1.35s1.6.45 2 1.35M9.75 6.75h2.5M9.75 9.25h2" stroke-width={sw(1.5)} stroke-linecap="round" />
  </>
));

export const FieldPin = createIcon("fm-pin", 16, 16, (sw) => (
  <>
    <path d="M8 14.25s4.5-4 4.5-7.5a4.5 4.5 0 10-9 0c0 3.5 4.5 7.5 4.5 7.5z" stroke-width={sw(1.5)} stroke-linejoin="round" />
    <circle cx="8" cy="6.75" r="1.6" stroke-width={sw(1.5)} />
  </>
));

export const FieldFont = createIcon("fm-font", 16, 16, (sw) => (
  <path
    d="M2 13l3.5-9.5L9 13M3.3 9.75h4.4M10.5 8.4c.4-.6 1-.9 1.8-.9 1.1 0 1.7.6 1.7 1.7V13M14 10.6c-2.6 0-3.75.4-3.75 1.4 0 .65.5 1.05 1.25 1.05 1.4 0 2.5-1 2.5-2.45"
    stroke-width={sw(1.4)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

export const FieldQuote = createIcon("fm-quote", 16, 16, (sw) => (
  <path
    d="M3.75 3.5h3.2v3.2c0 2-1 3.6-3 4.3M9.25 3.5h3.2v3.2c0 2-1 3.6-3 4.3"
    stroke-width={sw(1.5)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** Compiler file (04A-tex). */
export const FieldFile = createIcon("fm-file", 16, 16, (sw) => (
  <>
    <path d="M4 2.5h5.5L12 5v8.5H4z" stroke-width={sw(1.4)} stroke-linejoin="round" />
    <path d="M9.5 2.5V5H12M6 8.5h4M6 11h3" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Bibliography book (04A-tex). */
export const FieldBook = createIcon("fm-book", 16, 16, (sw) => (
  <path
    d="M3 3.5h4c.8 0 1 .4 1 1v8.5c0-.6-.4-1-1-1H3z M13 3.5H9c-.8 0-1 .4-1 1v8.5c0-.6.4-1 1-1h4z"
    stroke-width={sw(1.4)}
    stroke-linejoin="round"
  />
));

/** TeX Live cube (04A-tex). */
export const FieldCube = createIcon("fm-cube", 16, 16, (sw) => (
  <path d="M8 2.5l5 2.5v6L8 13.5 3 11V5z M3 5l5 2.5L13 5 M8 7.5v6" stroke-width={sw(1.4)} stroke-linejoin="round" />
));

/** ⋮⋮ drag handle (10×14, filled dots #AEAEB2). */
export const Grip = createIcon("fm-grip", 10, 14, () => (
  <g fill="currentColor" stroke="none">
    <circle cx="3" cy="3" r="1" />
    <circle cx="7" cy="3" r="1" />
    <circle cx="3" cy="7" r="1" />
    <circle cx="7" cy="7" r="1" />
    <circle cx="3" cy="11" r="1" />
    <circle cx="7" cy="11" r="1" />
  </g>
));

/** Row select chevron (10, stroke 1.4, #8A8A8E). */
export const RowChevron = createIcon("fm-chevron", 10, 10, (sw) => (
  <path d="M2.5 4l2.5 2.5L7.5 4" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Template pill ⇕ (8×12). */
export const UpDown = createIcon("fm-updown", 8, 12, (sw) => (
  <path d="M1.5 4.5L4 2l2.5 2.5M1.5 7.5L4 10l2.5-2.5" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
));

/** ‹› Open template.typ (14). */
export const Code = createIcon("fm-code", 14, 14, (sw) => (
  <path d="M5 4L2 7l3 3M9 4l3 3-3 3" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
));

/** ↖ preview hint (16). */
export const Pointer = createIcon("fm-pointer", 16, 16, (sw) => <path d="M3.5 2.5l9 4-3.9 1.4-1.6 3.9z" stroke-width={sw(1.5)} stroke-linejoin="round" />);

/** Small ⓘ hint (13). */
export const InfoSmall = createIcon("fm-info", 13, 13, (sw) => (
  <>
    <circle cx="6.5" cy="6.5" r="5.25" stroke-width={sw(1.2)} />
    <path d="M6.5 6v3.25" stroke-width={sw(1.3)} stroke-linecap="round" />
    <circle cx="6.5" cy="4.1" r=".7" fill="currentColor" stroke="none" />
  </>
));

/** Calendar month arrows (12). */
export const MonthPrev = createIcon("fm-month-prev", 12, 12, (sw) => (
  <path d="M7.5 2.5L4 6l3.5 3.5" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));
export const MonthNext = createIcon("fm-month-next", 12, 12, (sw) => (
  <path d="M4.5 2.5L8 6 4.5 9.5" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

const FIELD_ICONS: Record<string, IconComponent> = {
  title: FieldTitle,
  person: FieldPerson,
  cap: FieldCap,
  people: FieldPeople,
  building: FieldBuilding,
  calendar: FieldCalendar,
  image: FieldImage,
  at: FieldAt,
  id: FieldId,
  pin: FieldPin,
  font: FieldFont,
  quote: FieldQuote,
  file: FieldFile,
  book: FieldBook,
  cube: FieldCube,
};

/** Icon for a template field (`FormField.icon`), falling back to the shared set, then the title glyph. */
export function fieldIcon(name: string): IconComponent {
  return FIELD_ICONS[name] ?? iconByName(name) ?? FieldTitle;
}
