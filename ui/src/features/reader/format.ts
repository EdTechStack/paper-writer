/**
 * Text of the reader, Highlights view and Reading queue (02A, 02B, 01D), as
 * written in Paper. Pages arrive 0-based and are printed `page + 1`.
 */
import type { HighlightColor, HighlightDto, PdfSection, Relevance, UsageDto } from "~/ipc/client";

const DAY = 86_400_000;

function startOfDay(d: Date): number {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

/** "just now" · "12 min ago" · "2h ago" · "Yesterday" · "3 days ago" · "28 Oct" (01D, 02A). */
export function ago(iso: string | null | undefined, now: Date): string {
  if (!iso) return "";
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "";
  const diff = Math.max(0, now.getTime() - t);
  const min = diff / 60_000;
  if (min < 1) return "just now";
  if (min < 60) return `${Math.round(min)} min ago`;
  const h = Math.floor(min / 60);
  const days = Math.round((startOfDay(now) - startOfDay(new Date(t))) / DAY);
  if (days <= 0) return `${h}h ago`;
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return dayMonth(iso);
}

/** "28 Oct" (current year) / "28 Oct 2024". */
export function dayMonth(iso: string, now?: Date): string {
  const d = new Date(iso);
  const s = d.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
  return now && d.getFullYear() !== now.getFullYear() ? `${s} ${d.getFullYear()}` : s;
}

/** 01D Up next: "added today" · "added yesterday" · "added 28 Oct". */
export function addedLabel(iso: string, now: Date): string {
  const days = Math.round((startOfDay(now) - startOfDay(new Date(iso))) / DAY);
  if (days <= 0) return "added today";
  if (days === 1) return "added yesterday";
  return `added ${dayMonth(iso, now)}`;
}

/** "read for 14 min" · "read for 1 h 20 min" · "" (never read). */
export function readFor(seconds: number): string {
  const min = Math.round(seconds / 60);
  if (min < 1) return "";
  if (min < 60) return `read for ${min} min`;
  const h = Math.floor(min / 60);
  const m = min % 60;
  return m ? `read for ${h} h ${m} min` : `read for ${h} h`;
}

/** "page 4 of 19" (0-based page in). */
export function pageOf(page: number, count: number | null | undefined): string {
  return count ? `page ${page + 1} of ${count}` : `page ${page + 1}`;
}

/** Margin card / 02B meta: "p. 4 · §2 Methods". */
export function highlightMeta(h: Pick<HighlightDto, "page" | "section">): string {
  return h.section ? `p. ${h.page + 1} · ${h.section}` : `p. ${h.page + 1}`;
}

/** "Used in Ch 3 · §3.1" (first usage; more are counted). */
export function usedInLabel(used: readonly UsageDto[]): string | null {
  const live = used.filter((u) => !u.lost);
  if (!live.length) return null;
  return live.length === 1 ? `Used in ${live[0]!.label}` : `Used in ${live[0]!.label} +${live.length - 1}`;
}

/** "· edited 2h ago" tail. */
export function editedLabel(h: Pick<HighlightDto, "edited" | "created">, now: Date): string {
  const when = h.edited ?? null;
  return when ? `edited ${ago(when, now)}` : "";
}

/** The section heading a pt position falls in (outline sorted by page/y): "§2.1 Lattice-Token". */
export function sectionAt(sections: readonly PdfSection[], page: number, y: number): string | null {
  let best: PdfSection | null = null;
  for (const s of sections) {
    const sy = s.y ?? 0;
    if (s.page < page || (s.page === page && sy <= y + 1)) {
      if (!best || s.page > best.page || (s.page === best.page && (best.y ?? 0) <= sy)) best = s;
    }
  }
  return best?.title ?? null;
}

/** A note without the `@key` mentions that are shown as cite chips next to it (02A/02B). */
export function noteText(note: string | null | undefined, cites: readonly string[]): string {
  let t = note ?? "";
  for (const k of cites) t = t.split(`@${k}`).join("");
  return t.replace(/[ \t]+$/gm, "").replace(/\s{2,}/g, " ").trim();
}

export const RELEVANCE_LABEL: Record<Relevance, string> = {
  core: "Core reference",
  supporting: "Supporting",
  background: "Background",
  none: "Set relevance",
};

export const COLOR_LABEL: Record<HighlightColor, string> = { yellow: "Yellow", green: "Green", blue: "Blue", pink: "Pink" };
export const COLORS: readonly HighlightColor[] = ["yellow", "green", "blue", "pink"];

/** Token of the solid highlight color (bars, dots). */
export const colorVar = (c: HighlightColor) => `var(--c-hl-${c})`;

/** Curly-quoted serif quote text ("“…”"), keeping existing quotes. */
export function quoted(text: string): string {
  const t = text.trim();
  if (/^[“"]/.test(t)) return t;
  return `“${t}”`;
}
