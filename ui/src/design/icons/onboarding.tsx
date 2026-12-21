/** Onboarding icons (11A feature tiles, 11E options), exact paths from Paper. */
import { createIcon } from "./Icon";

/** GitHub mark (16; filled). 11E card (#1D1D1F) and "Connect GitHub" button (white). */
export const GitHub = createIcon("github", 16, 16, () => (
  <path
    fill="currentColor"
    stroke="none"
    d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"
  />
));

/** "Only on this Mac" (18 viewBox, rendered 17 in 11E). */
export const Laptop = createIcon("laptop", 18, 18, (sw) => (
  <>
    <rect x="3" y="3.5" width="12" height="8.5" rx="1.5" stroke-width={sw(1.4)} />
    <path d="M1.5 14.5h15" stroke-width={sw(1.4)} stroke-linecap="round" />
  </>
));

/** 11A "Library & highlights" (18). */
export const FeatureLibrary = createIcon("feature-library", 18, 18, (sw) => (
  <>
    <path d="M3 3.5h3.5v11H3zM8 3.5h3v11H8z" stroke-width={sw(1.4)} stroke-linejoin="round" />
    <path d="M12.6 4.2l2.6-.7 2 10.6-2.6.7z" transform="translate(-1.6 0)" stroke-width={sw(1.4)} stroke-linejoin="round" />
  </>
));

/** 11A "Write with live preview" (18). */
export const FeatureWrite = createIcon("feature-write", 18, 18, (sw) => (
  <>
    <path
      d="M10.5 2.5H5a1.5 1.5 0 0 0-1.5 1.5v10A1.5 1.5 0 0 0 5 15.5h8a1.5 1.5 0 0 0 1.5-1.5V6.5z"
      stroke-width={sw(1.4)}
      stroke-linejoin="round"
    />
    <path d="M10.5 2.5v4h4M6.5 9.5h5M6.5 12h3.5" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** 11A "Every version saved" (18). */
export const FeatureHistory = createIcon("feature-history", 18, 18, (sw) => (
  <>
    <path d="M3.2 9a5.8 5.8 0 1 0 1.7-4.1" stroke-width={sw(1.4)} stroke-linecap="round" />
    <path d="M3 2.8v3.2h3.2" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M9 5.8V9l2.2 1.6" stroke-width={sw(1.4)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));
