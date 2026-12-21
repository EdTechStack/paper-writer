/** Notes icons: C3 rounded glyphs (Issue 5a) plus Issue 3 format/editor glyphs. */
import { createIcon } from "./Icon";

export { LinkChain, MoreDots, Pin, PopOut } from "./c3";

/** Paper reference line in the notes list (12). */
export const PaperRef = createIcon("paper-ref", 12, 12, (sw) => (
  <path d="M3 1.5h4l2.5 2.5v6.5H3z" stroke-width={sw(1.2)} stroke-linejoin="round" />
));

/** 07B match pill ⌃ / ⌄ (12). */
export const ChevronUpSmall = createIcon("chevron-up-small", 12, 12, (sw) => (
  <path d="M3 7.5l3-3 3 3" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));
export const ChevronDownSmall = createIcon("chevron-down-small", 12, 12, (sw) => (
  <path d="M3 4.5l3 3 3-3" stroke-width={sw(1.5)} stroke-linecap="round" stroke-linejoin="round" />
));

/** 03B "Show less ⌃" (10). */
export const ChevronUpTiny = createIcon("chevron-up-tiny", 10, 10, (sw) => (
  <path d="M2.5 6.5L5 4l2.5 2.5" stroke-width={sw(1.3)} stroke-linecap="round" stroke-linejoin="round" />
));

/** Clear (×) inside the 16 px grey disc of a focused search field (07B, 8). */
export const ClearX = createIcon("clear-x", 8, 8, (sw) => (
  <path d="M2 2l4 4M6 2L2 6" stroke-width={sw(1.4)} stroke-linecap="round" />
));

/** 00H project filter (14 in a 16 viewBox). */
export const ProjectsGrid = createIcon("projects-grid", 16, 16, (sw) => (
  <>
    <rect x="2" y="2" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="2" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="2" y="9" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
    <rect x="9" y="9" width="5" height="5" rx="1.2" stroke-width={sw(1.2)} />
  </>
));

/** Format bar: bullet list (14). */
export const ListBullets = createIcon("list-bullets", 14, 14, (sw) => (
  <>
    <circle cx="2.5" cy="3.5" r="1" fill="currentColor" stroke="none" />
    <circle cx="2.5" cy="7" r="1" fill="currentColor" stroke="none" />
    <circle cx="2.5" cy="10.5" r="1" fill="currentColor" stroke="none" />
    <path d="M5.5 3.5h7M5.5 7h7M5.5 10.5h7" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));

/** Format bar: checklist (14). */
export const Checklist = createIcon("checklist", 14, 14, (sw) => (
  <>
    <rect x="1.5" y="1.5" width="11" height="11" rx="3" stroke-width={sw(1.2)} />
    <path
      d="M4.3 7.1l1.8 1.8 3.6-3.8"
      stroke-width={sw(1.2)}
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </>
));
