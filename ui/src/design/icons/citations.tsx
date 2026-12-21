/** Issue 3 Citations / onboarding step 7 icons (Paper 08A, 08B, 11P), exact Paper SVGs. */
import { createIcon } from "./Icon";

export { Check as CheckStatus, Copy as CopyBib, LinkChain as LinkCopy } from "./c3";

/** Toolbar search (16, 08A tool group). */
export const SearchTool = createIcon("search-tool", 16, 16, (sw) => (
  <>
    <circle cx="7" cy="7" r="4.5" stroke-width={sw(1.3)} />
    <path d="M10.4 10.4L13.5 13.5" stroke-width={sw(1.3)} stroke-linecap="round" />
  </>
));

/** Table row checkbox check (10). */
export const CheckBox10 = createIcon("check-box-10", 10, 10, (sw) => (
  <path d="M2.2 5.2l1.8 1.8 3.8-4" stroke-width={sw(1.6)} stroke-linecap="round" stroke-linejoin="round" />
));

/** 08B cite key pencil (12). */
export const PencilSmall = createIcon("pencil-small", 12, 12, (sw) => (
  <path d="M7.8 2.2l2 2L4.5 9.5 2 10l.5-2.5z" stroke-width={sw(1.1)} stroke-linejoin="round" />
));

/** 08B entry type chevrons (10×12). */
export const UpDownSmall = createIcon("up-down-small", 10, 12, (sw) => (
  <path
    d="M2.5 4.5L5 2l2.5 2.5M2.5 7.5L5 10l2.5-2.5"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));

/** 11P meta lines (12): found ✓, paperclip, magnifier. */
export const CheckMeta = createIcon("check-meta", 12, 12, (sw) => (
  <path d="M2.5 6.2l2.3 2.3 4.7-5" stroke-width={sw(1.7)} stroke-linecap="round" stroke-linejoin="round" />
));
export const PaperClip = createIcon("paper-clip", 12, 12, (sw) => (
  <path
    d="M7.8 3.6L4.3 7.1a1 1 0 001.4 1.4l3.9-3.9a2 2 0 00-2.8-2.8L2.9 5.7a3 3 0 004.2 4.2l3-3"
    stroke-width={sw(1.2)}
    stroke-linecap="round"
    stroke-linejoin="round"
  />
));
export const SearchMeta = createIcon("search-meta", 12, 12, (sw) => (
  <>
    <circle cx="5.2" cy="5.2" r="3.2" stroke-width={sw(1.2)} />
    <path d="M7.6 7.6L10 10" stroke-width={sw(1.2)} stroke-linecap="round" />
  </>
));
