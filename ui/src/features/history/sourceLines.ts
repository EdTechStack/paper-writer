/**
 * 05I source diff (Writing · Source): one row per line, modified lines stay a
 * single line with inline word marks (removed red strike, added green underline);
 * only fully added lines are a green band and fully removed lines a red strike row.
 * Pure (strings in, rows out) so the view stays small and this is unit-tested.
 */

export type LineSeg = { kind: "equal" | "insert" | "delete"; text: string };
export type LineStatus = "equal" | "added" | "removed" | "modified";

export type SourceLine = {
  /** Target line number (1-based); `null` for a removed-only line. */
  number: number | null;
  segs: LineSeg[];
  status: LineStatus;
};

export type SourceRow = { kind: "line"; line: SourceLine } | { kind: "collapsed"; count: number };

export type SourceDiff = {
  rows: SourceRow[];
  /** Row indexes that start a change (J/K targets). */
  changes: number[];
};

type Op = { kind: "equal" | "insert" | "delete"; text: string };

/** LCS over two token lists; long files fall back to prefix/suffix + one replaced run. */
function lcs<T>(a: readonly T[], b: readonly T[], eq: (x: T, y: T) => boolean): { kind: Op["kind"]; a0: number; b0: number; n: number }[] {
  let start = 0;
  while (start < a.length && start < b.length && eq(a[start]!, b[start]!)) start++;
  let endA = a.length;
  let endB = b.length;
  while (endA > start && endB > start && eq(a[endA - 1]!, b[endB - 1]!)) {
    endA--;
    endB--;
  }
  const n = endA - start;
  const m = endB - start;
  const out: { kind: Op["kind"]; a0: number; b0: number; n: number }[] = [];
  const prefix = start;
  const suffix = a.length - endA;
  for (let k = 0; k < prefix; k++) out.push({ kind: "equal", a0: k, b0: k, n: 1 });
  const tooBig = n * m > 4_000_000;
  if (tooBig) {
    if (n) out.push({ kind: "delete", a0: start, b0: start, n });
    if (m) out.push({ kind: "insert", a0: endA, b0: start, n: m });
    for (let k = 0; k < suffix; k++) out.push({ kind: "equal", a0: endA + k, b0: endB + k, n: 1 });
    return out;
  }
  const w = m + 1;
  const dp = new Uint32Array((n + 1) * w);
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i * w + j] = eq(a[start + i]!, b[start + j]!)
        ? dp[(i + 1) * w + j + 1]! + 1
        : Math.max(dp[(i + 1) * w + j]!, dp[i * w + j + 1]!);
    }
  }
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (eq(a[start + i]!, b[start + j]!)) {
      out.push({ kind: "equal", a0: start + i++, b0: start + j++, n: 1 });
    } else if (dp[(i + 1) * w + j]! >= dp[i * w + j + 1]!) {
      out.push({ kind: "delete", a0: start + i++, b0: start + j, n: 1 });
    } else {
      out.push({ kind: "insert", a0: start + i, b0: start + j++, n: 1 });
    }
  }
  while (i < n) out.push({ kind: "delete", a0: start + i++, b0: start + j, n: 1 });
  while (j < m) out.push({ kind: "insert", a0: start + i, b0: start + j++, n: 1 });
  for (let k = 0; k < suffix; k++) out.push({ kind: "equal", a0: endA + k, b0: endB + k, n: 1 });
  return out;
}

function splitLines(text: string): string[] {
  const lines = text.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

/** Whitespace and non-whitespace runs; keeps spacing so the joined text is exact. */
function words(line: string): string[] {
  return line.match(/\s+|[^\s]+/g) ?? [];
}

/** Word-level segments of one changed line; removed and added words stay inline. */
export function inlineSegs(base: string, target: string): LineSeg[] {
  const a = words(base);
  const b = words(target);
  const out: LineSeg[] = [];
  const push = (kind: LineSeg["kind"], text: string) => {
    const last = out[out.length - 1];
    if (last && last.kind === kind) last.text += text;
    else out.push({ kind, text });
  };
  for (const op of lcs(a, b, (x, y) => x === y)) {
    if (op.kind === "equal") {
      for (let k = 0; k < op.n; k++) push("equal", a[op.a0 + k]!);
    } else if (op.kind === "delete") {
      for (let k = 0; k < op.n; k++) push("delete", a[op.a0 + k]!);
    } else {
      for (let k = 0; k < op.n; k++) push("insert", b[op.b0 + k]!);
    }
  }
  return out;
}


/** Word diff of a whole replaced block, split into target lines; deleted words stay inline. */
function markedLines(base: string, target: string, firstNumber: number): SourceLine[] {
  const out: SourceLine[] = [];
  let cur: SourceLine = { number: firstNumber, segs: [], status: "equal" };
  for (const seg of inlineSegs(base, target)) {
    // Only equal/insert text decides where target lines break; a removed newline
    // is just a word gap (fully removed lines have their own row).
    const text = seg.kind === "delete" ? seg.text.replace(/\n+/g, " ") : seg.text;
    const parts = text.split("\n");
    parts.forEach((part, i) => {
      if (i > 0) {
        out.push(cur);
        cur = { number: firstNumber + out.length, segs: [], status: "equal" };
      }
      if (part) {
        const last = cur.segs[cur.segs.length - 1];
        if (last && last.kind === seg.kind) last.text += part;
        else cur.segs.push({ kind: seg.kind, text: part });
      }
    });
  }
  out.push(cur);
  for (const line of out) {
    line.status = line.segs.some((x) => x.kind !== "equal") ? "modified" : "equal";
  }
  return out;
}

export function sourceDiff(base: string, target: string, collapseFrom = 7): SourceDiff {
  const a = splitLines(base);
  const b = splitLines(target);
  const lines: SourceLine[] = [];
  const ops = lcs(a, b, (x, y) => x === y);
  let bi = 0;
  const equal = (text: string) => {
    bi++;
    lines.push({ number: bi, segs: [{ kind: "equal", text }], status: "equal" });
  };
  for (let oi = 0; oi < ops.length; oi++) {
    const op = ops[oi]!;
    if (op.kind === "equal") {
      for (let k = 0; k < op.n; k++) equal(b[op.b0 + k]!);
      continue;
    }
    if (op.kind === "insert") {
      for (let k = 0; k < op.n; k++) {
        bi++;
        lines.push({ number: bi, segs: [{ kind: "insert", text: b[op.b0 + k]! }], status: "added" });
      }
      continue;
    }
    // A delete run directly followed by an insert run: one word diff for the whole
    // block, re-split on target newlines. A reflowed paragraph stays readable instead
    // of turning into a red block followed by a green block (05I).
    const delStart = op.a0;
    let delCount = 0;
    let q = oi;
    while (q < ops.length && ops[q]!.kind === "delete") delCount += ops[q++]!.n;
    let insStart: number | null = null;
    let insCount = 0;
    while (q < ops.length && ops[q]!.kind === "insert") {
      insStart ??= ops[q]!.b0;
      insCount += ops[q++]!.n;
    }
    const removed = a.slice(delStart, delStart + delCount);
    const added = insStart === null ? [] : b.slice(insStart, insStart + insCount);
    if (added.length) {
      const start = bi + 1;
      const marked = markedLines(removed.join("\n"), added.join("\n"), start);
      lines.push(...marked);
      bi += added.length;
    }
    for (const old of removed) {
      if (added.length) break;
      lines.push({ number: null, segs: [{ kind: "delete", text: old }], status: "removed" });
    }
    oi = q - 1;
  }

  // Collapse long unchanged runs; change rows keep their neighbours visible.
  const rows: SourceRow[] = [];
  const changes: number[] = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    if (line.status !== "equal") {
      changes.push(rows.length);
      rows.push({ kind: "line", line });
      continue;
    }
    let run = 0;
    while (i + run < lines.length && lines[i + run]!.status === "equal") run++;
    if (run >= collapseFrom) {
      rows.push({ kind: "collapsed", count: run });
      i += run - 1;
    } else {
      for (let k = 0; k < run; k++) rows.push({ kind: "line", line: lines[i + k]! });
      i += run - 1;
    }
  }
  return { rows, changes };
}
