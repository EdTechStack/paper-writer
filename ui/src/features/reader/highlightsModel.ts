/**
 * 02B Highlights view model: filter (All / colour / With notes), sort (By page
 * / Newest) and grouping ("Page 2 · Introduction" + count). Pure.
 */
import type { HighlightColor, HighlightDto } from "~/ipc/client";
import { COLOR_LABEL, COLORS } from "./format";

/** One Show value: "all", a highlight colour, or "notes" (05a rule 4). */
export type HighlightShow = "all" | HighlightColor | "notes";
export type HighlightSort = "page" | "date";

export const SHOW_LABEL: Record<HighlightShow, string> = {
  all: "All",
  yellow: COLOR_LABEL.yellow,
  green: COLOR_LABEL.green,
  blue: COLOR_LABEL.blue,
  pink: COLOR_LABEL.pink,
  notes: "With notes",
};

export const SORT_LABEL: Record<HighlightSort, string> = { page: "By page", date: "Newest" };

export type HighlightGroup = { key: string; title: string; detail: string | null; items: HighlightDto[] };

export function filterHighlights(list: readonly HighlightDto[], show: HighlightShow): HighlightDto[] {
  if (show === "all") return [...list];
  if (show === "notes") return list.filter((h) => !!h.note?.trim());
  return list.filter((h) => h.color === show);
}

/** Count per color (Show menu) and of highlights with notes. */
export function highlightCounts(list: readonly HighlightDto[]) {
  const by: Record<HighlightColor, number> = { yellow: 0, green: 0, blue: 0, pink: 0 };
  let notes = 0;
  for (const h of list) {
    by[h.color] += 1;
    if (h.note?.trim()) notes += 1;
  }
  return { all: list.length, by, notes };
}

const pos = (h: HighlightDto) => {
  const r = h.rects[0];
  return { y: r?.y0 ?? 0, x: r?.x0 ?? 0 };
};
const byPage = (a: HighlightDto, b: HighlightDto) => a.page - b.page || pos(a).y - pos(b).y || pos(a).x - pos(b).x;
const when = (h: HighlightDto) => Date.parse(h.edited ?? h.created) || 0;

/** Section of a page group: the section of its first highlight, shortened ("§2 Methods" → "Methods"). */
export function groupDetail(section: string | null | undefined): string | null {
  if (!section) return null;
  return section.replace(/^§?\s*[\d.]+\s*/, "").trim() || section;
}

export function groupHighlights(list: readonly HighlightDto[], sort: HighlightSort): HighlightGroup[] {
  if (sort === "date") {
    const items = [...list].sort((a, b) => when(b) - when(a) || byPage(a, b));
    return items.length ? [{ key: "date", title: "Most recent first", detail: null, items }] : [];
  }
  const groups = new Map<number, HighlightDto[]>();
  for (const h of [...list].sort(byPage)) {
    const g = groups.get(h.page);
    if (g) g.push(h);
    else groups.set(h.page, [h]);
  }
  return [...groups].map(([page, items]) => ({
    key: `p${page}`,
    title: `Page ${page + 1}`,
    detail: groupDetail(items.find((h) => h.section)?.section),
    items,
  }));
}

/** Colours in menu order, for the Show section. */
export const HIGHLIGHT_SHOWS: readonly HighlightShow[] = ["all", ...COLORS, "notes"];
