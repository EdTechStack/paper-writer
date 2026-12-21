/**
 * Data of the 03H/03K Paper pane picker (3b §B6): which papers the current
 * chapter cites (nearest the cursor first, with the line of that citation)
 * and which were opened recently. Pure; unit-tested.
 */
import type { CiteCandidate, ReadingRow } from "~/ipc/client";

export type CiteOccurrence = { key: string; from: number; to: number };

/**
 * `@key` citations in Typst source (UTF-16 offsets). Label references with a
 * prefix (`@tab:…`, `@ch:…`, `@fig:…`) and e-mail addresses are skipped.
 */
export function citeOccurrences(text: string): CiteOccurrence[] {
  const out: CiteOccurrence[] = [];
  const re = /(^|[^\w@])@([A-Za-z][\w\-.]*[\w])/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    const key = m[2]!;
    const from = m.index + m[1]!.length;
    // `@tab:granularity` is a label reference, not a citation.
    if (text[from + 1 + key.length] === ":") continue;
    out.push({ key, from, to: from + 1 + key.length });
  }
  return out;
}

const distance = (o: CiteOccurrence, offset: number) => (offset < o.from ? o.from - offset : offset > o.to ? offset - o.to : 0);

/** Cite keys in `text` ordered by distance to `offset`. */
export function citesNear(text: string, offset: number): string[] {
  const occ = citeOccurrences(text).sort((a, b) => distance(a, offset) - distance(b, offset));
  return [...new Set(occ.map((o) => o.key))];
}

/** 1-based line of `offset` in `text`. */
export function lineAt(text: string, offset: number): number {
  let line = 1;
  const end = Math.min(offset, text.length);
  for (let i = 0; i < end; i++) if (text.charCodeAt(i) === 10) line++;
  return line;
}

export type CitedPaper = { citekey: string; title: string; line: number; nearest: boolean };

/**
 * Library papers with a PDF that the chapter cites, nearest the cursor first;
 * `line` is the line of the citation closest to the cursor ("line 24 · nearest").
 */
export function citedInChapter(text: string, offset: number, candidates: readonly Pick<CiteCandidate, "citekey" | "title" | "has_pdf">[]): CitedPaper[] {
  const lib = new Map(candidates.filter((c) => c.has_pdf).map((c) => [c.citekey, c]));
  const best = new Map<string, { d: number; from: number }>();
  for (const o of citeOccurrences(text)) {
    if (!lib.has(o.key)) continue;
    const d = distance(o, offset);
    const prev = best.get(o.key);
    if (!prev || d < prev.d) best.set(o.key, { d, from: o.from });
  }
  return [...best.entries()]
    .sort((a, b) => a[1].d - b[1].d || a[1].from - b[1].from)
    .map(([key, b], i) => ({ citekey: key, title: lib.get(key)!.title, line: lineAt(text, b.from), nearest: i === 0 }));
}

export type RecentPaper = { citekey: string; title: string; lastOpened: string };

/** Papers opened most recently (reading queue), without the ones already listed. */
export function recentlyOpened(rows: readonly ReadingRow[], exclude: ReadonlySet<string>, n = 3): RecentPaper[] {
  const seen = new Set<string>();
  return rows
    .filter((r) => r.reading.last_opened && !exclude.has(r.paper.citekey))
    .sort((a, b) => (b.reading.last_opened ?? "").localeCompare(a.reading.last_opened ?? ""))
    .filter((r) => (seen.has(r.paper.citekey) ? false : (seen.add(r.paper.citekey), true)))
    .slice(0, n)
    .map((r) => ({ citekey: r.paper.citekey, title: r.paper.title, lastOpened: r.reading.last_opened! }));
}
