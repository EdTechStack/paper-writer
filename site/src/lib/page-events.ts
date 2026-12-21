/**
 * Page-level navigation events shared by the nav menus and the landing islands.
 * Requests are window CustomEvents plus a DOM pending marker, so a request made
 * before a client:visible island hydrates is consumed as soon as it mounts.
 */
import { isSheetId, type SheetId } from "~/components/tiles/logic";

export const TILE_SHEET_EVENT = "pw:tile-sheet";
export const HIGHLIGHT_EVENT = "pw:highlight";

const PENDING_SHEET = "pendingSheet";
const PENDING_HIGHLIGHT = "pendingHighlight";

export type TileSheetDetail = { id: SheetId };
export type HighlightDetail = { card: number };

function root(): HTMLElement | null {
  return typeof document === "undefined" ? null : document.documentElement;
}

function validCard(card: unknown): card is number {
  return typeof card === "number" && Number.isInteger(card) && card >= 1;
}

/** Ask the tile sheets island to open a tile's glass sheet. */
export function requestTileSheet(id: SheetId, target: EventTarget = window): void {
  const element = root();
  if (element) element.dataset[PENDING_SHEET] = id;
  target.dispatchEvent(new CustomEvent<TileSheetDetail>(TILE_SHEET_EVENT, { detail: { id } }));
}

export function onTileSheetRequest(fn: (id: SheetId) => void, target: EventTarget = window): () => void {
  const listener = (event: Event) => {
    const detail = (event as CustomEvent<TileSheetDetail>).detail;
    if (detail && isSheetId(detail.id)) fn(detail.id);
  };
  target.addEventListener(TILE_SHEET_EVENT, listener);
  return () => target.removeEventListener(TILE_SHEET_EVENT, listener);
}

/** Read and clear a tile sheet request that arrived before the island hydrated. */
export function consumePendingTileSheet(): SheetId | null {
  const element = root();
  if (!element) return null;
  const value = element.dataset[PENDING_SHEET];
  delete element.dataset[PENDING_SHEET];
  return isSheetId(value) ? value : null;
}

/** Ask the highlights carousel to jump to a 1-based card number (autoplay keeps running). */
export function requestHighlight(card: number, target: EventTarget = window): void {
  if (!validCard(card)) return;
  const element = root();
  if (element) element.dataset[PENDING_HIGHLIGHT] = String(card);
  target.dispatchEvent(new CustomEvent<HighlightDetail>(HIGHLIGHT_EVENT, { detail: { card } }));
}

export function onHighlightRequest(fn: (card: number) => void, target: EventTarget = window): () => void {
  const listener = (event: Event) => {
    const detail = (event as CustomEvent<HighlightDetail>).detail;
    if (detail && validCard(detail.card)) fn(detail.card);
  };
  target.addEventListener(HIGHLIGHT_EVENT, listener);
  return () => target.removeEventListener(HIGHLIGHT_EVENT, listener);
}

/** Read and clear a highlight request that arrived before the carousel hydrated. */
export function consumePendingHighlight(): number | null {
  const element = root();
  if (!element) return null;
  const value = element.dataset[PENDING_HIGHLIGHT];
  delete element.dataset[PENDING_HIGHLIGHT];
  const card = value === undefined ? NaN : Number(value);
  return validCard(card) ? card : null;
}

/** Scroll a section into view; reduced motion jumps instantly. */
export function scrollToSection(id: string, smooth = true): void {
  if (typeof document === "undefined" || typeof window === "undefined") return;
  const section = document.getElementById(id);
  if (!section) return;
  const top = Math.max(0, section.getBoundingClientRect().top + window.scrollY);
  const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  window.scrollTo({ top, behavior: smooth && !reduced ? "smooth" : ("instant" as ScrollBehavior) });
}
