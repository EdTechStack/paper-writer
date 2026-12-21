/**
 * Minimal text diff for re-syncing an editor with a newer server/disk version
 * (`doc://external` reloads, `Conflict` re-syncs). Produces non-overlapping,
 * ascending changes against `a` (UTF-16 offsets), so cursor and scroll map
 * through the unchanged parts instead of jumping to the top.
 */
export type TextChange = { from: number; to: number; insert: string };

/** LCS tables above this many cells fall back to one replace of the changed middle. */
const MAX_CELLS = 4_000_000;

const isHigh = (c: number) => c >= 0xd800 && c <= 0xdbff;
const isLow = (c: number) => c >= 0xdc00 && c <= 0xdfff;

function splitLines(s: string): string[] {
  const out: string[] = [];
  let start = 0;
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) === 10) {
      out.push(s.slice(start, i + 1));
      start = i + 1;
    }
  }
  if (start < s.length) out.push(s.slice(start));
  return out;
}

export function diffText(a: string, b: string): TextChange[] {
  if (a === b) return [];
  const max = Math.min(a.length, b.length);
  let p = 0;
  while (p < max && a.charCodeAt(p) === b.charCodeAt(p)) p++;
  // Never split a surrogate pair.
  if (p > 0 && isHigh(a.charCodeAt(p - 1))) p--;
  let s = 0;
  while (s < max - p && a.charCodeAt(a.length - 1 - s) === b.charCodeAt(b.length - 1 - s)) s++;
  if (s > 0 && isLow(a.charCodeAt(a.length - s))) s--;

  const aMid = a.slice(p, a.length - s);
  const bMid = b.slice(p, b.length - s);
  // Widen to whole lines so the line diff below works on complete lines.
  const lineStart = a.lastIndexOf("\n", p - 1) + 1;
  const aEnd = a.indexOf("\n", a.length - s);
  const lineEndA = aEnd < 0 ? a.length : aEnd + 1;
  const bEnd = b.indexOf("\n", b.length - s);
  const lineEndB = bEnd < 0 ? b.length : bEnd + 1;
  const aLines = splitLines(a.slice(lineStart, lineEndA));
  const bLines = splitLines(b.slice(lineStart, lineEndB));
  const single: TextChange[] = [{ from: p, to: a.length - s, insert: bMid }];
  if (aLines.length < 2 || bLines.length < 2 || aLines.length * bLines.length > MAX_CELLS) {
    return aMid.length || bMid.length ? single : [];
  }

  const n = aLines.length;
  const m = bLines.length;
  // lcs[i][j] = LCS length of aLines[i..] and bLines[j..], flattened.
  const lcs = new Uint32Array((n + 1) * (m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      lcs[i * (m + 1) + j] =
        aLines[i] === bLines[j] ? lcs[(i + 1) * (m + 1) + j + 1]! + 1 : Math.max(lcs[(i + 1) * (m + 1) + j]!, lcs[i * (m + 1) + j + 1]!);
    }
  }
  const out: TextChange[] = [];
  let i = 0;
  let j = 0;
  let pos = lineStart;
  let cur: TextChange | null = null;
  const flush = () => {
    if (cur && (cur.from !== cur.to || cur.insert)) out.push(cur);
    cur = null;
  };
  while (i < n || j < m) {
    if (i < n && j < m && aLines[i] === bLines[j]) {
      flush();
      pos += aLines[i]!.length;
      i++;
      j++;
    } else if (j < m && (i >= n || lcs[i * (m + 1) + j + 1]! >= lcs[(i + 1) * (m + 1) + j]!)) {
      cur ??= { from: pos, to: pos, insert: "" };
      cur.insert += bLines[j]!;
      j++;
    } else {
      cur ??= { from: pos, to: pos, insert: "" };
      pos += aLines[i]!.length;
      cur.to = pos;
      i++;
    }
  }
  flush();
  return out;
}

/** Apply ascending, non-overlapping changes (tests, shadow copies). */
export function applyChanges(a: string, changes: readonly TextChange[]): string {
  let out = "";
  let at = 0;
  for (const c of changes) {
    out += a.slice(at, c.from) + c.insert;
    at = c.to;
  }
  return out + a.slice(at);
}
