/**
 * Settings search (Issue 1 §7.5): fuzzy match of a query against a row's title
 * and subtitle. Every whitespace-separated token must match somewhere (title
 * preferred). A token matches as a substring, or as a tight subsequence that
 * starts at a word boundary ("ln nmb" → "Line numbers"), so long subtitles
 * don't match random letter soup.
 */

export type FieldMatch = { title: number[]; subtitle: number[] };

/** Lowercase and strip diacritics, keeping one output char per input code unit. */
function fold(s: string): string {
  let out = "";
  for (const ch of s) {
    const base = ch.normalize("NFD")[0] ?? ch;
    // Keep string indices aligned with the original (astral chars stay 2 units).
    out += ch.length === 1 ? (base.toLowerCase()[0] ?? base) : ch;
  }
  return out;
}

const isBoundary = (text: string, i: number) => i === 0 || !/[\p{L}\p{N}]/u.test(text[i - 1]!);

/** Indices in `text` matched by `token` (both already folded), or null. */
export function matchToken(token: string, text: string): number[] | null {
  if (!token) return [];
  const at = text.indexOf(token);
  if (at >= 0) return Array.from({ length: token.length }, (_, k) => at + k);
  if (token.length < 2) return null;
  // Tight subsequence: start at a word boundary, span < 3·len.
  const maxSpan = token.length * 3;
  let best: number[] | null = null;
  for (let start = 0; start < text.length; start++) {
    if (text[start] !== token[0] || !isBoundary(text, start)) continue;
    const idx = [start];
    let ti = 1;
    for (let i = start + 1; i < text.length && ti < token.length && i - start < maxSpan; i++) {
      if (text[i] === token[ti]) {
        idx.push(i);
        ti++;
      }
    }
    if (ti === token.length) {
      const span = idx[idx.length - 1]! - start;
      if (!best || span < best[best.length - 1]! - best[0]!) best = idx;
    }
  }
  return best;
}

/**
 * Match `query` against a row's title, subtitle and hidden words (synonyms,
 * old page names, everyday words). Tokens may land in any of the three; only
 * title/subtitle matches carry highlight indices.
 */
export function matchFields(query: string, title: string, subtitle = "", extra = ""): FieldMatch | null {
  const tokens = fold(query).split(/\s+/).filter(Boolean);
  const res: FieldMatch = { title: [], subtitle: [] };
  if (tokens.length === 0) return res;
  const t = fold(title);
  const s = fold(subtitle);
  const x = fold(extra);
  for (const tok of tokens) {
    const inTitle = matchToken(tok, t);
    if (inTitle) {
      res.title.push(...inTitle);
      continue;
    }
    const inSub = matchToken(tok, s);
    if (inSub) {
      res.subtitle.push(...inSub);
      continue;
    }
    if (!matchToken(tok, x)) return null;
  }
  const uniq = (a: number[]) => [...new Set(a)].sort((x, y) => x - y);
  return { title: uniq(res.title), subtitle: uniq(res.subtitle) };
}

/** Match `query` against a row; `null` when any token is missing. Empty query → no highlights. */
export function matchRow(query: string, title: string, subtitle = ""): FieldMatch | null {
  return matchFields(query, title, subtitle);
}

/** Split `text` into runs of matched / unmatched characters (string indices). */
export function highlightRuns(
  text: string,
  indices: readonly number[],
): Array<{ text: string; hit: boolean }> {
  if (indices.length === 0) return [{ text, hit: false }];
  const set = new Set(indices);
  const runs: Array<{ text: string; hit: boolean }> = [];
  for (let i = 0; i < text.length; i++) {
    const hit = set.has(i);
    const last = runs[runs.length - 1];
    if (last && last.hit === hit) last.text += text[i];
    else runs.push({ text: text[i]!, hit });
  }
  return runs;
}
