/**
 * Pure diagnostics logic (unit-tested): which compile diagnostics belong to an
 * editor, how their ranges follow local edits, and which one the inline card
 * shows for a cursor position.
 *
 * Staleness: a compile result describes the text the engine saw when the
 * compile started. Edits typed after that (still in flight, or acked after the
 * compile began) would shift its positions, so the editor keeps a short log of
 * local changes and maps incoming ranges through the ones newer than
 * `arrival − duration − SEND_SLACK`. A diagnostic whose range was deleted by
 * such an edit would be mislocated and is dropped (the next compile reports it
 * again if it still applies).
 */
import { MapMode, type ChangeDesc, type ChangeSet, type Text } from "@codemirror/state";
import type { DiagnosticDto, FileEdit, QuickFix } from "~/ipc/client";

export type DiagEntry = {
  dto: DiagnosticDto;
  /** Current UTF-16 range in this editor's document. */
  from: number;
  to: number;
  /** `dto.fixes` with this file's edits mapped like the range. */
  fixes: QuickFix[];
};

/** Local edits reach Rust within a frame or two; edits closer than this to the compile start may be missing. */
export const SEND_SLACK_MS = 50;
const LOG_KEEP_MS = 10_000;

export class ChangeLog {
  private items: { t: number; changes: ChangeSet }[] = [];

  add(t: number, changes: ChangeSet) {
    if (changes.empty) return;
    this.items.push({ t, changes });
    while (this.items.length && this.items[0]!.t < t - LOG_KEEP_MS) this.items.shift();
  }

  /** Composition of every change recorded after `cutoff` (`null` = none). */
  since(cutoff: number): ChangeDesc | null {
    let out: ChangeSet | null = null;
    for (const it of this.items) {
      if (it.t <= cutoff) continue;
      out = out ? out.compose(it.changes) : it.changes;
    }
    return out?.desc ?? null;
  }

  clear() {
    this.items = [];
  }
}

function mapStrict(pos: number, changes: ChangeDesc | null, assoc: -1 | 1): number | null {
  if (!changes) return pos;
  return changes.mapPos(pos, assoc, MapMode.TrackDel);
}

function mapRange(from: number, to: number, changes: ChangeDesc | null): [number, number] | null {
  const a = mapStrict(from, changes, 1);
  const b = mapStrict(to, changes, -1);
  if (a === null || b === null) return null;
  return [a, Math.max(a, b)];
}

/**
 * Diagnostics of `path` as editor entries. `pending` = local changes the
 * compile didn't see yet (see `ChangeLog.since`).
 */
export function entriesForPath(
  dtos: readonly DiagnosticDto[],
  path: string,
  docLength: number,
  pending: ChangeDesc | null = null,
): DiagEntry[] {
  const out: DiagEntry[] = [];
  for (const dto of dtos) {
    if (dto.path !== path) continue;
    const lo = Math.min(dto.from, dto.to);
    const hi = Math.max(dto.from, dto.to);
    if (pending && hi > pending.length) continue;
    const r = mapRange(lo, hi, pending);
    if (!r) continue;
    const fixes: QuickFix[] = [];
    for (const fix of dto.fixes) {
      const edits: FileEdit[] = [];
      let ok = true;
      for (const e of fix.edits) {
        if (e.path !== path) {
          edits.push(e);
          continue;
        }
        const m = pending && e.to > pending.length ? null : mapRange(e.from, e.to, pending);
        if (!m) {
          ok = false;
          break;
        }
        edits.push({ ...e, from: m[0], to: m[1] });
      }
      if (ok) fixes.push({ ...fix, edits });
    }
    const from = Math.min(r[0], docLength);
    const to = Math.min(r[1], docLength);
    out.push({ dto, from, to, fixes });
  }
  return out.sort((a, b) => a.from - b.from || a.to - b.to);
}

/** Follow a local transaction (ranges stick to their text). */
export function mapEntries(entries: readonly DiagEntry[], changes: ChangeDesc): DiagEntry[] {
  if (changes.empty || !entries.length) return entries as DiagEntry[];
  return entries.map((e) => {
    const from = changes.mapPos(e.from, 1);
    const to = Math.max(from, changes.mapPos(e.to, -1));
    const fixes = e.fixes.map((f) => ({
      ...f,
      edits: f.edits.map((ed) =>
        ed.path === e.dto.path
          ? {
              ...ed,
              from: changes.mapPos(ed.from, 1),
              to: Math.max(changes.mapPos(ed.from, 1), changes.mapPos(ed.to, -1)),
            }
          : ed,
      ),
    }));
    return { ...e, from, to, fixes };
  });
}

/** The entry the inline card shows for a cursor at `head` (errors first, then the tightest range). */
export function entryAt(entries: readonly DiagEntry[], head: number): DiagEntry | null {
  let best: DiagEntry | null = null;
  for (const e of entries) {
    if (head < e.from || head > e.to) continue;
    if (
      !best ||
      (e.dto.severity === "error" && best.dto.severity !== "error") ||
      (e.dto.severity === best.dto.severity && e.to - e.from < best.to - best.from)
    )
      best = e;
  }
  return best;
}

/** Range to underline: empty ranges widen to the adjacent word/character on the same line. */
export function underlineRange(doc: Text, from: number, to: number): [number, number] | null {
  if (to > from) return [from, to];
  const line = doc.lineAt(from);
  if (line.length === 0) return null;
  const text = line.text;
  let a = from - line.from;
  let b = a;
  while (b < text.length && /[\w@#.:-]/.test(text[b]!)) b++;
  while (a > 0 && /[\w@#.:-]/.test(text[a - 1]!)) a--;
  if (b > a) return [line.from + a, line.from + b];
  if (from < line.to) return [from, from + 1];
  return [from - 1, from];
}

/**
 * Split a title around the source token so it can be set in mono
 * ("Unknown citation key ⟨corrigan2024sirg⟩"). `token` is the diagnostic's
 * source text; leading `@`/`#`/`<` and quotes are ignored.
 */
export function splitTitle(title: string, token: string): [string, string, string] | null {
  const core = token.trim().replace(/^[@#<"']+|[>"']+$/g, "");
  if (core.length < 2) return null;
  const i = title.lastIndexOf(core);
  if (i < 0) return null;
  return [title.slice(0, i), core, title.slice(i + core.length)];
}

/**
 * Missing letters of a compiler diagnostic ("Missing letters: 3 letters (王小明)"
 * or "Missing letters (pdfLaTeX): …"), for the export sheet's quiet note.
 */
export function missingLettersOf(d: Pick<DiagnosticDto, "message">): { count: number; letters: string } | null {
  const m = /^Missing letters(?: \(pdfLaTeX\))?: (\d+) letters? \((.+)\)$/.exec(d.message.trim());
  if (!m) return null;
  return { count: Number(m[1]), letters: m[2]! };
}
