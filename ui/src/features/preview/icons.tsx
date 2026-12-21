/** Preview-only glyphs, exact Paper paths (03A pane header, 03C zoom, 03E stale chip, 03G hint). */
import { createIcon } from "~/design/icons";

/** Pop-out ↗ (14, 03A pane header). */
export const PopOut = createIcon("pop-out", 14, 14, (sw) => (
  <>
    <path d="M11.5 8v3a1.5 1.5 0 0 1-1.5 1.5H3A1.5 1.5 0 0 1 1.5 11V4A1.5 1.5 0 0 1 3 2.5h3" stroke-width={sw(1.2)} stroke-linecap="round" />
    <path d="M8.5 1.5h4v4M12.5 1.5L6.5 7.5" stroke-width={sw(1.2)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Zoom out − (12, 03C page pill). */
export const ZoomOut = createIcon("zoom-out", 12, 12, (sw) => <path d="M2.5 6h7" stroke-width={sw(1.5)} stroke-linecap="round" />);

/** Zoom in + (12, 03C page pill). */
export const ZoomIn = createIcon("zoom-in", 12, 12, (sw) => <path d="M2.5 6h7M6 2.5v7" stroke-width={sw(1.5)} stroke-linecap="round" />);

/** ◷ clock (12, 03E stale chip). */
export const StaleClock = createIcon("stale-clock", 12, 12, (sw) => (
  <>
    <circle cx="6" cy="6" r="4.75" stroke-width={sw(1.1)} />
    <path d="M6 3.5V6l1.6 1.1" stroke-width={sw(1.1)} stroke-linecap="round" stroke-linejoin="round" />
  </>
));

/** Pointer arrow (16 viewBox drawn at 14, 03G hint pill). */
export const PointerArrow = createIcon("pointer-arrow", 16, 16, (sw) => (
  <path d="M3.5 2.5l9 4-3.9 1.4-1.6 3.9z" stroke-width={sw(1.5)} stroke-linejoin="round" />
));
