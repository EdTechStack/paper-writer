/**
 * §B5 model: a paper's highlights and margin notes as shown below a paper note
 * (07A, 03D, 03J): reading order, the note split into text + trailing `@keys`.
 */
import type { HighlightDto } from "~/ipc/client";

/** Rows visible before "Show N more". */
export const HIGHLIGHTS_SHOWN = 3;

export type HighlightRow = {
  id: string;
  page: number;
  color: HighlightDto["color"];
  /** The quoted text in “…” (empty for Area highlights without text). */
  quote: string;
  /** The margin note without the `@keys` (shown after it in mono). */
  note: string;
  cites: string[];
};

const CITE = /(^|[\s(;,])@([\w:./-]*\w)/g;

/** "Retriever = Dune … @ballard2020twotower" → text + ["ballard2020twotower"]. */
export function splitNote(note: string | null, known: readonly string[] = []): { note: string; cites: string[] } {
  if (!note) return { note: "", cites: [] };
  const cites: string[] = [];
  const text = note.replace(CITE, (_m, pre: string, key: string) => {
    if (!cites.includes(key)) cites.push(key);
    return pre;
  });
  for (const k of known) if (!cites.includes(k)) cites.push(k);
  return { note: text.replace(/\s{2,}/g, " ").trim(), cites };
}

const top = (h: HighlightDto) => Math.min(...h.rects.map((r) => r.y0 ?? Infinity), Infinity);

export function highlightRows(list: readonly HighlightDto[]): HighlightRow[] {
  return [...list]
    .sort((a, b) => a.page - b.page || top(a) - top(b) || a.created.localeCompare(b.created))
    .map((h) => {
      const { note, cites } = splitNote(h.note, h.note_cites);
      const text = h.text.trim();
      return {
        id: h.id,
        page: h.page,
        color: h.color,
        quote: text ? `“${text.replace(/^[“"]|[”"]$/g, "")}”` : "",
        note,
        cites,
      };
    })
    .filter((r) => r.quote || r.note);
}
