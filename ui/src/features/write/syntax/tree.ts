/**
 * UTF-16 facade over the wasm `SyntaxTree` (which speaks UTF-8 bytes).
 * Requires `loadSyntax()` (or `loadSyntaxSync`) to have completed.
 */
import type { ChangeSet } from "@codemirror/state";
import { parse, type SyntaxTree } from "./pkg/typst_syntax.js";
import { bytesToUtf16 } from "./offsets";
import { tagName, type SyntaxTag } from "./tags";

/** Highlighted range in UTF-16 offsets. Spans may nest (pre-order) but never cross. */
export type HighlightSpan = { from: number; to: number; tag: SyntaxTag };

/** Foldable range in UTF-16 offsets (`from` = end of the fold's first line / after the opening delimiter). */
export type FoldRange = { from: number; to: number };

export type OutlineHeading = {
  level: number;
  /** Plain text (markup stripped, label excluded). */
  text: string;
  label: string | null;
  /** UTF-16 range of the whole heading. */
  from: number;
  to: number;
  /** UTF-16 range of the heading body. */
  bodyFrom: number;
  bodyTo: number;
  /** 0-based line. */
  line: number;
};

type RawHeading = {
  level: number;
  text: string;
  label: string | null;
  start: number;
  end: number;
  bodyStart: number;
  bodyEnd: number;
  line: number;
};

/** Reads `from..to` (UTF-16) of the current document. */
export type TextSource = (from: number, to: number) => string;

export class TypstTree {
  private tree: SyntaxTree;
  private text: string | null;

  /** Parse `text`. Keep the tree in sync with `applyChanges` / `setText`. */
  constructor(text: string) {
    this.tree = parse(text);
    this.text = text;
  }

  /** Apply a CodeMirror change set (old doc → new doc) incrementally. */
  applyChanges(changes: ChangeSet): void {
    // Sequential application: each change is expressed in the coordinates of
    // the document with all previous changes applied (`fromB`, old length).
    changes.iterChanges((fromA, toA, fromB, _toB, inserted) => {
      const from = this.tree.utf16ToByte(fromB);
      const to = this.tree.utf16ToByte(fromB + (toA - fromA));
      this.tree.edit(from, to, inserted.toString());
    });
    this.text = null;
  }

  /** Apply one UTF-16 edit. */
  edit(from: number, to: number, insert: string): void {
    this.tree.edit(this.tree.utf16ToByte(from), this.tree.utf16ToByte(to), insert);
    this.text = null;
  }

  /** Replace the whole text (cheap when mostly unchanged). */
  setText(text: string): void {
    this.tree.replace(text);
    this.text = text;
  }

  /** Current text (as the tree sees it). */
  getText(): string {
    this.text ??= this.tree.text();
    return this.text;
  }

  private source(read?: TextSource): TextSource {
    return read ?? ((a, b) => this.getText().slice(a, b));
  }

  /** Convert byte offsets to UTF-16 with one scan over the covered text. */
  private toUtf16(bytes: Iterable<number>, read?: TextSource): Map<number, number> {
    const sorted = [...new Set(bytes)].sort((a, b) => a - b);
    if (sorted.length === 0) return new Map();
    const lo = sorted[0]!;
    const hi = sorted[sorted.length - 1]!;
    const from16 = this.tree.byteToUtf16(lo);
    const to16 = this.tree.byteToUtf16(hi);
    // The anchor may sit after `lo` when `lo` is mid-character; rescan from `lo`'s char start.
    const anchorByte = this.tree.utf16ToByte(from16);
    const slice = this.source(read)(from16, to16 + 2);
    const map = bytesToUtf16(slice, sorted, from16, anchorByte, from16);
    if (anchorByte > lo) map.set(lo, from16);
    return map;
  }

  /**
   * Highlights for `from..to` (UTF-16, the visible range). `read` reads the
   * current document (defaults to the tree's own text copy).
   */
  highlight(from: number, to: number, read?: TextSource): HighlightSpan[] {
    const raw = this.tree.highlight(this.tree.utf16ToByte(from), this.tree.utf16ToByte(to));
    const offsets: number[] = [];
    for (let i = 0; i + 2 < raw.length; i += 3) offsets.push(raw[i]!, raw[i + 1]!);
    const map = this.toUtf16(offsets, read);
    const out: HighlightSpan[] = [];
    for (let i = 0; i + 2 < raw.length; i += 3) {
      const tag = tagName(raw[i + 2]!);
      const a = map.get(raw[i]!);
      const b = map.get(raw[i + 1]!);
      if (tag && a !== undefined && b !== undefined && b > a) out.push({ from: a, to: b, tag });
    }
    return out;
  }

  /** True when a caret at UTF-16 `pos` sits in prose (Issue 11 §4). */
  proseAt(pos: number): boolean {
    return this.tree.proseAt(this.tree.utf16ToByte(pos));
  }

  /** Foldable ranges (heading sections, multi-line blocks), sorted by `from`. */
  foldRanges(read?: TextSource): FoldRange[] {
    const raw = this.tree.foldRanges();
    const map = this.toUtf16(raw, read);
    const out: FoldRange[] = [];
    for (let i = 0; i + 1 < raw.length; i += 2) {
      const a = map.get(raw[i]!);
      const b = map.get(raw[i + 1]!);
      if (a !== undefined && b !== undefined && b > a) out.push({ from: a, to: b });
    }
    return out;
  }

  /** Markup headings in document order. */
  outline(read?: TextSource): OutlineHeading[] {
    return convertOutline(JSON.parse(this.tree.outline()) as RawHeading[], (bytes) =>
      this.toUtf16(bytes, read),
    );
  }

  /** Release the wasm memory. The tree is unusable afterwards. */
  free(): void {
    this.tree.free();
  }
}

export function convertOutline(
  raw: RawHeading[],
  toUtf16: (bytes: number[]) => Map<number, number>,
): OutlineHeading[] {
  const map = toUtf16(raw.flatMap((h) => [h.start, h.end, h.bodyStart, h.bodyEnd]));
  return raw.map((h) => ({
    level: h.level,
    text: h.text,
    label: h.label,
    from: map.get(h.start) ?? 0,
    to: map.get(h.end) ?? 0,
    bodyFrom: map.get(h.bodyStart) ?? 0,
    bodyTo: map.get(h.bodyEnd) ?? 0,
    line: h.line,
  }));
}
