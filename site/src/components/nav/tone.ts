/** Pure nav-tone logic for the sticky global nav (light/dark sections). */

export type NavTone = "light" | "dark";

/** Height of the sticky nav in CSS px (tokens.css --nav-h). */
export const NAV_HEIGHT = 44;

export type ActiveSection = {
  /** DOM order of the observed section. */
  order: number;
  tone: NavTone;
};

/** Pick the tone of the section at the nav line; later DOM sections win a tie. */
export function resolveNavTone(active: readonly ActiveSection[]): NavTone {
  if (active.length === 0) return "light";
  let best = active[0];
  for (const entry of active) if (entry.order >= best.order) best = entry;
  return best.tone;
}

/** IntersectionObserver root margin that collapses the root to a 1 px line at the nav bottom. */
export function navLineRootMargin(viewportHeight: number, navHeight = NAV_HEIGHT): string {
  const bottom = Math.max(0, viewportHeight - navHeight - 1);
  return `-${navHeight}px 0px -${bottom}px 0px`;
}

/** Parse an element's data-nav attribute; anything else falls back to light. */
export function toneOf(value: string | undefined | null): NavTone {
  return value === "dark" ? "dark" : "light";
}
