/**
 * Small dependency-free fuzzy matcher in the spirit of fzf v2 / nucleo: the
 * query must appear as a (case-insensitive) subsequence of the text; the best
 * alignment is found with a Smith-Waterman-style DP in O(|query|·|text|).
 *
 * Scoring per matched character: a base score, a bonus at word starts (string
 * start, after a separator, camelCase hump, letter↔digit change; doubled for
 * the first query character) and for consecutive runs; gaps cost a start
 * penalty plus one per skipped character.
 *
 * On top of the score every match gets a quality class (lower = better):
 * 1 = a word starts with the query, 2 = contiguous substring, 3 = scattered.
 * `rankMatches` keeps only the best class present, so `@asa` lists the two
 * `asai…` keys but neither "Dense P(a)(s)s(a)ge Retrieval" nor "Fairbanks, Wagner, …".
 */

const SCORE_MATCH = 16;
const BONUS_START = 10;
const BONUS_BOUNDARY = 8;
const BONUS_CONSECUTIVE = 6;
const FIRST_CHAR_MULTIPLIER = 2;
const GAP_START = 3;
const GAP_EXTENSION = 1;
/** Average score per query character a scattered (class 3) match needs to be shown. */
const MIN_SCATTERED_PER_CHAR = 8;

const isAlnum = (c: string) => /[\p{L}\p{N}]/u.test(c);
const isDigit = (c: string) => c >= "0" && c <= "9";
const isUpper = (c: string) => c !== c.toLowerCase() && c === c.toUpperCase();

function bonusAt(text: string, j: number): number {
  if (j === 0) return BONUS_START;
  const prev = text[j - 1]!;
  const cur = text[j]!;
  if (!isAlnum(prev)) return isAlnum(cur) ? BONUS_BOUNDARY : 0;
  if (isUpper(cur) && !isUpper(prev)) return BONUS_BOUNDARY;
  if (isDigit(cur) !== isDigit(prev)) return BONUS_BOUNDARY;
  return 0;
}

export type MatchClass = 1 | 2 | 3;
export type FuzzyMatch = { score: number; cls: MatchClass };

/** Score of `query` against `text`, or `null` when it doesn't match. An empty query scores 0. */
export function fuzzyScore(query: string, text: string): number | null {
  const q = query.toLowerCase();
  if (!q) return 0;
  const t = text.toLowerCase();
  // Rare case mappings change the length (e.g. "İ"); keep indices aligned.
  const src = t.length === text.length ? text : t;
  const n = t.length;
  const m = q.length;
  if (m > n) return null;
  const NEG = -Infinity;
  // prev[j]: best score with q[i-1] matched at t[j].
  let prev = new Array<number>(n).fill(NEG);
  for (let j = 0; j < n; j++)
    if (t[j] === q[0]) prev[j] = SCORE_MATCH + bonusAt(src, j) * FIRST_CHAR_MULTIPLIER;
  for (let i = 1; i < m; i++) {
    const cur = new Array<number>(n).fill(NEG);
    // run = max over k ≤ j-2 of prev[k] + k·GAP_EXTENSION, so a gap is O(1) per cell.
    let run = NEG;
    for (let j = i; j < n; j++) {
      if (j >= 2 && prev[j - 2]! > NEG) run = Math.max(run, prev[j - 2]! + (j - 2) * GAP_EXTENSION);
      if (t[j] !== q[i]) continue;
      const here = SCORE_MATCH + bonusAt(src, j);
      const consecutive = prev[j - 1]! > NEG ? prev[j - 1]! + BONUS_CONSECUTIVE : NEG;
      // gap of g = j-k-1 ≥ 1 chars: GAP_START + (g-1)·GAP_EXTENSION.
      const gapped = run > NEG ? run - (j - 2) * GAP_EXTENSION - GAP_START : NEG;
      const best = Math.max(consecutive, gapped);
      if (best > NEG) cur[j] = best + here;
    }
    prev = cur;
  }
  let best = NEG;
  for (let j = 0; j < n; j++) best = Math.max(best, prev[j]!);
  return best > NEG ? best : null;
}

/** Score and quality class of `query` in `text` (`null` = no match). */
export function fuzzyMatch(query: string, text: string): FuzzyMatch | null {
  const score = fuzzyScore(query, text);
  if (score === null) return null;
  const q = query.toLowerCase();
  const t = text.toLowerCase();
  const src = t.length === text.length ? text : t;
  let cls: MatchClass = 3;
  for (let i = t.indexOf(q); i >= 0; i = t.indexOf(q, i + 1)) {
    if (bonusAt(src, i) > 0) {
      cls = 1;
      break;
    }
    cls = 2;
  }
  return { score, cls };
}

/** Best match of `query` over several fields: lowest class, then highest score. */
export function matchFields(query: string, fields: readonly (string | null | undefined)[]): FuzzyMatch | null {
  let best: FuzzyMatch | null = null;
  for (const f of fields) {
    if (!f) continue;
    const m = fuzzyMatch(query, f);
    if (m && (!best || m.cls < best.cls || (m.cls === best.cls && m.score > best.score))) best = m;
  }
  return best;
}

/** Fields of one item: `primary` (key, first author, label…) and `secondary` (other authors, joined row text…). */
export type MatchFields = {
  primary: readonly (string | null | undefined)[];
  /** A word-start match here counts as class 2 at best: the key/first author win. */
  secondary?: readonly (string | null | undefined)[];
};

/** Best match of an item: primary fields as is, secondary fields demoted to class ≥ 2. */
export function matchItem(query: string, f: MatchFields): FuzzyMatch | null {
  const a = matchFields(query, f.primary);
  const s = f.secondary ? matchFields(query, f.secondary) : null;
  const b = s ? { score: s.score, cls: Math.max(s.cls, 2) as MatchClass } : null;
  if (!a) return b;
  if (!b) return a;
  return b.cls < a.cls || (b.cls === a.cls && b.score > a.score) ? b : a;
}

/**
 * Filter + rank `items` by `query`: only the best quality class present is
 * kept (a key starting with the query hides scattered title matches), ranked
 * by score; `tieBreak` orders equal scores (e.g. distance to the cursor), then
 * input order. An empty query keeps the input order.
 */
export function rankMatches<T>(
  items: readonly T[],
  query: string,
  fields: (item: T) => MatchFields,
  tieBreak: (a: T, b: T) => number = () => 0,
): T[] {
  if (!query) return [...items];
  let scored: { item: T; m: FuzzyMatch; i: number }[] = [];
  items.forEach((item, i) => {
    const m = matchItem(query, fields(item));
    if (m) scored.push({ item, m, i });
  });
  // Scattered matches far apart ("granul" across a whole title) aren't worth showing.
  const floor = MIN_SCATTERED_PER_CHAR * query.length;
  scored = scored.filter((s) => s.m.cls < 3 || s.m.score >= floor);
  if (!scored.length) return [];
  const bestCls = Math.min(...scored.map((s) => s.m.cls));
  return scored
    .filter((s) => s.m.cls === bestCls)
    .sort((a, b) => b.m.score - a.m.score || tieBreak(a.item, b.item) || a.i - b.i)
    .map((s) => s.item);
}
