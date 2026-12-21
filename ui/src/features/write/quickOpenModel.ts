/**
 * ⌘P Open Quickly (Issue 2b §B4): state + pure fuzzy ranking (unit-tested).
 * Chapters first (outline order, "3 Retrieval Strategies"), then every other
 * project file. Every whitespace-separated query token must match the title or
 * the path (substring, or a tight subsequence from a word boundary).
 */
import { createSignal } from "solid-js";
import { matchToken } from "~/features/settings/fuzzy";
import type { OutlineDto, ProjectFile } from "~/ipc/client";

export type QuickOpenItem = {
  path: string;
  /** "Retrieval Strategies" for chapters, the file name otherwise. */
  title: string;
  /** Chapter number (chapters only). */
  chapter: number | null;
  /** Folder of the file ("chapters/", "" at the root). */
  dir: string;
  /** Matched UTF-16 indices in `title` (highlight). */
  matches: number[];
};

export type QuickOpenGroup = { label: "Chapters" | "Files"; items: QuickOpenItem[] };

export function quickOpenItems(files: readonly ProjectFile[], outline: OutlineDto | null): QuickOpenItem[] {
  const dirOf = (p: string) => p.slice(0, p.lastIndexOf("/") + 1);
  const chapters: QuickOpenItem[] = (outline?.chapters ?? [])
    .filter((c) => !c.missing)
    .map((c) => ({ path: c.file, title: c.title || c.file.split("/").pop()!, chapter: c.number, dir: dirOf(c.file), matches: [] }));
  const seen = new Set(chapters.map((c) => c.path));
  const rest = files
    .filter((f) => !seen.has(f.path))
    .map((f) => ({ path: f.path, title: f.path.slice(f.path.lastIndexOf("/") + 1), chapter: null, dir: dirOf(f.path), matches: [] }));
  return [...chapters, ...rest];
}

/** Score of `item` for `query` (higher is better), or null when a token doesn't match. */
export function scoreItem(item: QuickOpenItem, query: string): { score: number; matches: number[] } | null {
  const tokens = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!tokens.length) return { score: 0, matches: [] };
  const title = item.title.toLowerCase();
  const path = item.path.toLowerCase();
  let score = 0;
  const matches = new Set<number>();
  for (const t of tokens) {
    const inTitle = matchToken(t, title);
    if (inTitle) {
      const contiguous = inTitle.length > 0 && inTitle[inTitle.length - 1]! - inTitle[0]! === inTitle.length - 1;
      score += (contiguous ? 3 : 2) + (inTitle[0] === 0 ? 1 : 0);
      for (const i of inTitle) matches.add(i);
      continue;
    }
    const inPath = matchToken(t, path);
    if (!inPath) return null;
    score += 1;
  }
  // Shorter titles win ties ("main.typ" over "main-old.typ").
  return { score: score - title.length / 1000, matches: [...matches].sort((a, b) => a - b) };
}

/** Groups in display order (Chapters, Files); empty groups are dropped, rows ranked by score. */
export function rankQuickOpen(items: readonly QuickOpenItem[], query: string): QuickOpenGroup[] {
  const scored = items
    .map((item, i) => ({ item, i, r: scoreItem(item, query) }))
    .filter((x): x is { item: QuickOpenItem; i: number; r: { score: number; matches: number[] } } => !!x.r);
  scored.sort((a, b) => b.r.score - a.r.score || a.i - b.i);
  const rows = scored.map((x) => ({ ...x.item, matches: x.r.matches }));
  const groups: QuickOpenGroup[] = [
    { label: "Chapters", items: rows.filter((r) => r.chapter !== null) },
    { label: "Files", items: rows.filter((r) => r.chapter === null) },
  ];
  return groups.filter((g) => g.items.length);
}

// ── Open state (the overlay is registered in `index.ts`) ────────────────────

const [quickOpenProject, setQuickOpenProject] = createSignal<string | null>(null);
export { quickOpenProject };

export const quickOpen = {
  open: (projectId: string) => setQuickOpenProject(projectId),
  close: () => setQuickOpenProject(null),
};
