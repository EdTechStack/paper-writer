import { createIcon } from "~/design/icons";

/** Settings › LaTeX nav glyph: sigma in a square, as on boards 20H–20M. */
export const LatexIcon = createIcon("settings-latex", 16, 16, (sw) => (
  <>
    <rect x="2" y="2.5" width="12" height="11" rx="2" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
    <path d="M10.5 5.5H6l2.5 2.5L6 10.5h4.5" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));
