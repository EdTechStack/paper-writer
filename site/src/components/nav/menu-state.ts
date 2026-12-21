/** Pure nav menu model (Features, Highlights, OS popover): items, default selection, keyboard movement. */
import { highlights } from "~/components/highlights/cards";
import type { SheetId } from "~/components/tiles/logic";
import { platforms, type PlatformId } from "~/data/platforms";
import { product } from "~/data/product";

export type FeatureId = "research" | "notes" | "writing" | "exports" | "history";

export type FeatureItem = {
  id: FeatureId;
  /** Short label used by the mobile feature list. */
  label: string;
  eyebrow: string;
  title: string;
  /** Stage colour behind the preview video while it loads. */
  stage: string;
  /** Tile sheet opened by clicking this feature (Exports opens Writing). */
  sheet: SheetId;
};

export const FEATURE_ITEMS: readonly FeatureItem[] = [
  { id: "research", label: "Research", eyebrow: "RESEARCH", title: "Every paper in one library.", stage: "#dae5d7", sheet: "research" },
  { id: "notes", label: "Notes", eyebrow: "NOTES", title: "Thoughts in the margin.", stage: "#f5ecca", sheet: "notes" },
  { id: "writing", label: "Writing", eyebrow: "WRITING", title: "The page updates as you type.", stage: "#d6dfef", sheet: "writing" },
  { id: "exports", label: "Exports", eyebrow: "EXPORTS", title: "A print-ready PDF, first try.", stage: "#e5dbec", sheet: "writing" },
  { id: "history", label: "History", eyebrow: "HISTORY", title: "Every version, on GitHub.", stage: "#f4e1d6", sheet: "history" },
];

/** The design's resting selection (Writing). */
export const DEFAULT_FEATURE_INDEX = 2;

export function featureIndex(id: string | null | undefined): number {
  const index = FEATURE_ITEMS.findIndex((item) => item.id === id);
  return index >= 0 ? index : DEFAULT_FEATURE_INDEX;
}

export type MenuKeyAction = {
  index: number;
  close?: boolean;
  returnFocus?: boolean;
};

/** Keyboard handling for the vertical feature list. Null = let the browser handle it. */
export function menuKeyAction(key: string, current: number, count = FEATURE_ITEMS.length): MenuKeyAction | null {
  if (count <= 0) return null;
  const clamp = Math.min(Math.max(current, 0), count - 1);
  switch (key) {
    case "ArrowDown":
    case "ArrowRight":
      return { index: (clamp + 1) % count };
    case "ArrowUp":
    case "ArrowLeft":
      return { index: (clamp - 1 + count) % count };
    case "Home":
      return { index: 0 };
    case "End":
      return { index: count - 1 };
    case "Escape":
      return { index: clamp, close: true, returnFocus: true };
    default:
      return null;
  }
}

/** Keyboard handling on the closed trigger: ArrowDown opens and moves focus into the list. */
export function triggerKeyAction(key: string, open: boolean): "open" | "close" | null {
  if (key === "Escape" && open) return "close";
  if (key === "ArrowDown" && !open) return "open";
  return null;
}

/** Short labels for the Highlights menu, from the seven highlight cards. */
export type HighlightMenuItem = {
  card: number;
  /** "01 Library" (mobile list). */
  label: string;
  /** "01" and "Library" (desktop menu: eyebrow-style number + title-style name). */
  number: string;
  name: string;
};

export function shortHighlightLabel(eyebrow: string): string {
  return eyebrow.replace(/\s*·\s*/g, " ").replace(/\s+/g, " ").trim();
}

export function splitHighlightEyebrow(eyebrow: string): { number: string; name: string } {
  const [number = "", ...rest] = shortHighlightLabel(eyebrow).split(" ");
  return { number, name: rest.join(" ") };
}

export const HIGHLIGHT_ITEMS: readonly HighlightMenuItem[] = highlights.map((card, index) => ({
  card: index + 1,
  label: shortHighlightLabel(card.eyebrow),
  ...splitHighlightEyebrow(card.eyebrow),
}));

export type NavMenuId = "features" | "highlights" | "platform";
export const NAV_MENU_OPEN_EVENT = "pw:nav-menu-open";

/** Tell the other nav menu to close when this one opens (only one open at a time). */
export function announceMenuOpen(id: NavMenuId, target: EventTarget = window): void {
  target.dispatchEvent(new CustomEvent<{ id: NavMenuId }>(NAV_MENU_OPEN_EVENT, { detail: { id } }));
}

export function onOtherMenuOpen(id: NavMenuId, fn: () => void, target: EventTarget = window): () => void {
  const listener = (event: Event) => {
    const detail = (event as CustomEvent<{ id: NavMenuId }>).detail;
    if (detail && detail.id !== id) fn();
  };
  target.addEventListener(NAV_MENU_OPEN_EVENT, listener);
  return () => target.removeEventListener(NAV_MENU_OPEN_EVENT, listener);
}

export type PlatformCard = {
  /** Status in eyebrow style ("AVAILABLE NOW"), same scale as the Features menu. */
  eyebrow: string;
  title: string;
  meta: string;
  cta: string;
  href: string;
  /** True when the button downloads the app (Mac); false for the roadmap link. */
  download: boolean;
};

/** Text and button of the OS popover under the nav switcher. */
export function platformCard(id: PlatformId): PlatformCard {
  const p = platforms[id];
  const download = p.state === "available";
  return {
    eyebrow: p.status.toUpperCase(),
    title: `Paper Writer for ${p.label}`,
    meta: download
      ? `macOS ${product.macosMinimum.split(".")[0]} or later · ${product.downloadMb} MB`
      : "Follow along on the roadmap.",
    cta: p.cta,
    href: p.href,
    download,
  };
}
