import { createIcon } from "~/design/icons";

/** Settings › LaTeX nav glyph: the cube from the 10A-latex artboard. */
export const LatexIcon = createIcon("settings-latex", 16, 16, (sw) => (
  <path d="M8 2.5l5 2.5v6L8 13.5 3 11V5z M3 5l5 2.5L13 5 M8 7.5v6" stroke-width={sw(1.2)} stroke-linejoin="round" />
));
