/**
 * Markdown-aware view of a word-level diff (05F). Backend spans preserve every
 * character (including newlines); this groups them into lines and blocks so the
 * rendered note keeps headings, quotes, lists and NEW blocks. Pure + tested.
 */
import type { DiffSpanDto, DiffSpanKind } from "~/ipc/client";

export type Seg = { kind: DiffSpanKind; text: string };
export type Line = { segs: Seg[] };
export type BlockKind = "heading" | "quote" | "bullet" | "task" | "rule" | "para";

export type Block = {
  kind: BlockKind;
  lines: Line[];
  /** Every visible character was inserted (green bar + NEW tag). */
  isNew: boolean;
  /** Task checkbox state (`- [x]`). */
  checked?: boolean;
  /** Heading level. */
  level?: number;
};

/** Split spans into lines, keeping segment kinds. */
export function toLines(spans: readonly DiffSpanDto[]): Line[] {
  const lines: Line[] = [{ segs: [] }];
  for (const span of spans) {
    const parts = span.text.split("\n");
    parts.forEach((part, i) => {
      if (i > 0) lines.push({ segs: [] });
      if (part) lines[lines.length - 1]!.segs.push({ kind: span.kind, text: part });
    });
  }
  return lines;
}

/** Text of a line ignoring deletions (what the target renders). */
export function targetText(line: Line): string {
  return line.segs.filter((s) => s.kind !== "delete").map((s) => s.text).join("");
}

function isEmpty(line: Line): boolean {
  return line.segs.every((s) => !s.text.trim());
}

export function blockKind(line: Line): BlockKind {
  const t = targetText(line).trimStart();
  if (/^#{1,6}\s/.test(t)) return "heading";
  if (t.startsWith(">")) return "quote";
  if (/^[-*]\s+\[[ xX]\]\s/.test(t)) return "task";
  if (/^[-*]\s+/.test(t)) return "bullet";
  if (/^---+$/.test(t)) return "rule";
  return "para";
}

function isNew(lines: readonly Line[]): boolean {
  let inserted = false;
  for (const line of lines) {
    for (const s of line.segs) {
      if (!s.text.trim()) continue;
      if (s.kind === "delete" || s.kind === "equal") return false;
      if (s.kind === "insert") inserted = true;
    }
  }
  return inserted;
}

/** Group lines into renderable markdown blocks (blank lines separate blocks). */
export function toBlocks(lines: readonly Line[]): Block[] {
  const out: Block[] = [];
  let group: Line[] = [];
  const flush = () => {
    if (!group.length) return;
    const kind = blockKind(group[0]!);
    if (kind === "para") {
      // Consecutive prose lines stay one paragraph (soft wraps from word diff).
      out.push({ kind, lines: [...group], isNew: isNew(group) });
    } else {
      for (const line of group) {
        const t = targetText(line).trimStart();
        const task = /^[-*]\s+\[([ xX])\]\s/.exec(t);
        const heading = /^(#{1,6})\s/.exec(t);
        out.push({
          kind: blockKind(line),
          lines: [line],
          isNew: isNew([line]),
          checked: task ? task[1]!.toLowerCase() === "x" : undefined,
          level: heading ? heading[1]!.length : undefined,
        });
      }
    }
    group = [];
  };
  for (const line of lines) {
    if (isEmpty(line)) {
      flush();
      continue;
    }
    const kind = blockKind(line);
    if (group.length && blockKind(group[0]!) !== kind) flush();
    group.push(line);
  }
  flush();
  return out;
}

export type InlineToken =
  | { kind: "text"; text: string }
  | { kind: "cite"; text: string }
  | { kind: "link"; text: string; target: string }
  | { kind: "strong"; text: string }
  | { kind: "em"; text: string }
  | { kind: "code"; text: string };

const INLINE =
  /(\[\[[^\]]+\]\])|(@[\w:.-]+)|(\*\*[^*]+\*\*)|(`[^`]+`)|(\*[^*\n]+\*)/g;

/** Inline markdown inside one text run (`@cite`, `[[link]]`, **bold**, `code`, *italic*). */
export function inline(text: string): InlineToken[] {
  const out: InlineToken[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    const i = m.index ?? 0;
    if (i > last) out.push({ kind: "text", text: text.slice(last, i) });
    const raw = m[0]!;
    if (raw.startsWith("[[")) {
      const target = raw.slice(2, -2).trim();
      out.push({ kind: "link", text: target, target });
    } else if (raw.startsWith("@")) out.push({ kind: "cite", text: raw });
    else if (raw.startsWith("**")) out.push({ kind: "strong", text: raw.slice(2, -2) });
    else if (raw.startsWith("`")) out.push({ kind: "code", text: raw.slice(1, -1) });
    else out.push({ kind: "em", text: raw.slice(1, -1) });
    last = i + raw.length;
  }
  if (last < text.length) out.push({ kind: "text", text: text.slice(last) });
  return out;
}
