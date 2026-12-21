/** Platform cell mapping for the tech grid: state → badge label + dot. */
import { platformOrder, platforms, type Platform, type PlatformState } from "~/data/platforms";

export type BadgeTone = "ready" | "building" | "next";

export type PlatformBadge = {
  label: string;
  tone: BadgeTone;
  dot: string;
};

export const badges: Record<PlatformState, PlatformBadge> = {
  available: { label: "Available now", tone: "ready", dot: "#1E8E3E" },
  "in-progress": { label: "In progress", tone: "building", dot: "#0071E3" },
  planned: { label: "Up next", tone: "next", dot: "#86868B" },
};

export const glyphFill: Record<PlatformState, string> = {
  available: "#1D1D1F",
  "in-progress": "#C7C7CC",
  planned: "#C7C7CC",
};

export type PlatformCell = {
  id: Platform["id"];
  label: string;
  state: PlatformState;
  badgeLabel: string;
  tone: BadgeTone;
  dot: string;
  glyph: string;
};

export function badgeFor(state: PlatformState): PlatformBadge {
  return badges[state];
}

export function platformCell(platform: Platform): PlatformCell {
  const badge = badgeFor(platform.state);
  return {
    id: platform.id,
    label: platform.label,
    state: platform.state,
    badgeLabel: badge.label,
    tone: badge.tone,
    dot: badge.dot,
    glyph: glyphFill[platform.state],
  };
}

/** Ordered platform cells for the "Mac today. Windows and Linux next." tile. */
export const platformCells: PlatformCell[] = platformOrder.map((id) => platformCell(platforms[id]));
