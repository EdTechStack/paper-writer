/**
 * Research actions on a note (03B card, 03D window): Insert quote (⌘↩), Cite,
 * Open in PDF. All go through `~/features/research` (doc_replace_text).
 */
import { toast } from "~/components/Toast";
import { cite, insertAtLastCursor, quote, quoteText } from "~/features/research";
import { call, commands, type NoteDetail } from "~/ipc/client";
import { firstQuote } from "./model";
import { openPaper } from "./noteDeps";

/** The note's quotable text: its stored highlight, else its first blockquote. */
export function canQuote(d: NoteDetail | null): boolean {
  return !!d && (!!d.highlight || (!!d.item.paper && !!firstQuote(d.body)));
}

export async function insertQuote(d: NoteDetail): Promise<void> {
  const pid = d.item.project_id;
  const h = d.highlight;
  if (h) {
    const r = await call(commands.highlightsList(pid, h.citekey));
    const dto = r.ok ? r.data.find((x) => x.id === h.highlight_id) : undefined;
    if (dto?.text) {
      await quote(pid, { id: dto.id, citekey: dto.citekey, page: dto.page, text: dto.text });
      return;
    }
  }
  const text = firstQuote(d.body);
  const paper = d.item.paper;
  if (!text || !paper) {
    toast.show({
      title: "This note has no quote",
      meta: "Add a > quote or create the note from a highlight.",
      tone: "info",
    });
    return;
  }
  await insertAtLastCursor(pid, quoteText(text, paper.citekey, h?.page ?? paper.page ?? 0), {
    toastTitle: (label, line) => `Quoted in ${label} · line ${line}`,
  });
}

export async function citeNote(d: NoteDetail): Promise<void> {
  const p = d.item.paper;
  if (!p) return;
  await cite(d.item.project_id, [p.citekey], p.page);
}

export function openNoteInPdf(d: NoteDetail) {
  const p = d.item.paper;
  if (!p) return;
  const h = d.highlight;
  const page = h?.page ?? p.page ?? undefined;
  openPaper(d.item.project_id, p.citekey, { page, highlightId: h?.highlight_id });
}
