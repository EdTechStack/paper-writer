/**
 * Header sorting shared by the Library (01A/01E/00G) and Citations (08A)
 * tables (Issue 3b §B1/§B7): click a header to sort by it in its natural
 * direction, click again to reverse. "Cited in" / "Used in" sort by the first
 * chapter a paper is cited in (outline order), uncited last in both directions.
 */

export type SortDir = "asc" | "desc";
/** `null` = the table's default order (Library: recently added, 01E: relevance). */
export type HeaderSort<C extends string> = { col: C; dir: SortDir } | null;

/** Click on a header: same column flips the direction, another column starts in its natural one. */
export function nextSort<C extends string>(cur: HeaderSort<C>, col: C, natural: SortDir): HeaderSort<C> {
  if (cur?.col === col) return { col, dir: cur.dir === "asc" ? "desc" : "asc" };
  return { col, dir: natural };
}

/** Header arrow: ↑ ascending, ↓ descending (Paper "YEAR ↓", "USED IN ↑"). */
export const sortArrow = (dir: SortDir) => (dir === "asc" ? "↑" : "↓");

/** `aria-sort` of a header cell. */
export function ariaSort<C extends string>(cur: HeaderSort<C>, col: C): "ascending" | "descending" | "none" {
  return cur?.col === col ? (cur.dir === "asc" ? "ascending" : "descending") : "none";
}

/**
 * Outline position of a chip label: "Ch 3" → 3, "Chapter 12" → 12; other files
 * ("§4", "appendix.typ") come after the chapters.
 */
export function chapterRank(label: string): number {
  const m = /^ch(?:apter)?\.?\s*(\d+)/i.exec(label.trim());
  return m ? Number(m[1]) : 10_000;
}

/** Sort key of a "Cited in" cell: chapter ranks in order (`[]` = uncited). */
export function citedKey(labels: readonly string[]): number[] {
  return [...new Set(labels.map(chapterRank))].sort((a, b) => a - b);
}

/**
 * Compare two "Cited in" keys: first chapter, then the next ones; uncited
 * (`[]`) always last regardless of `dir`. 0 = tie (break it with something else).
 */
export function compareCited(a: readonly number[], b: readonly number[], dir: SortDir): number {
  if (!a.length || !b.length) return a.length === b.length ? 0 : a.length ? -1 : 1;
  const sign = dir === "asc" ? 1 : -1;
  for (let i = 0; i < Math.min(a.length, b.length); i++) if (a[i] !== b[i]) return sign * (a[i]! - b[i]!);
  return sign * (a.length - b.length);
}

const collator = new Intl.Collator("en", { sensitivity: "base", numeric: true });
/** Locale-aware text compare in `dir`. */
export const compareText = (a: string, b: string, dir: SortDir = "asc") => (dir === "asc" ? 1 : -1) * collator.compare(a, b);

/** Numbers in `dir`; nulls (no year) last in both directions. */
export function compareNum(a: number | null | undefined, b: number | null | undefined, dir: SortDir): number {
  if (a == null || b == null) return a == null && b == null ? 0 : a == null ? 1 : -1;
  return dir === "asc" ? a - b : b - a;
}

/** Stable sort (ties keep the incoming order). */
export function stableSort<T>(list: readonly T[], cmp: (a: T, b: T) => number): T[] {
  return list
    .map((v, i) => [v, i] as const)
    .sort((x, y) => cmp(x[0], y[0]) || x[1] - y[1])
    .map(([v]) => v);
}
