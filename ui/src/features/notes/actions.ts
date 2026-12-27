/**
 * Research actions on a note (03B card, 03D window): Insert quote (⌘↩), Cite,
 * Open in PDF. All go through `~/features/research` (doc_replace_text).
 */
import { toast } from "~/components/Toast";
import { t } from "~/i18n";
import { call, commands, type NoteDetail } from "~/ipc/client";
import { cite, quote } from "~/features/research";
import { keyResolves } from "~/features/research/quotePaste";
import { firstQuote, noteQuoteSource } from "./model";
import { openPaper } from "./noteDeps";

/** The note's quotable text: its stored highlight or a pasted quote block. */
export function canQuote(d: NoteDetail | null): boolean {
  return !!d && (!!d.highlight || (!!firstQuote(d.body) && (!!d.item.paper || !!noteQuoteSource(d.body))));
}

/** PDF page index of the page text written in a note quote ("p. 4", "PDF page 4", "p. 6794"). */
async function notePageIndex(pid: string, citekey: string, page: string | null): Promise<number> {
  if (!page) return 0;
  const pdf = /^PDF pages? (\d+)/i.exec(page);
  if (pdf) return Math.max(0, Number(pdf[1]) - 1);
  const r = await call(commands.libraryPrintedPages(pid, citekey));
  if (r.ok && r.data.labels.length) {
    const label = page.replace(/^(pp?\.|S\.)\s*/i, "").split(/[–-]/)[0]!.trim();
    const i = r.data.labels.findIndex((l) => l.trim() === label);
    if (i >= 0) return i;
  }
  const n = /(\d+)/.exec(page);
  return n ? Math.max(0, Number(n[1]) - 1) : 0;
}

export async function insertQuote(d: NoteDetail): Promise<void> {
  const pid = d.item.project_id;
  const text = firstQuote(d.body);
  const source = noteQuoteSource(d.body);
  if (source && text) {
    if (!(await keyResolves(pid, source.citekey))) {
      toast.show({ title: t("research.quote.notInLibrary"), tone: "error" });
      return;
    }
    const page = await notePageIndex(pid, source.citekey, source.page);
    await quote(pid, { citekey: source.citekey, page, text });
    return;
  }
  const h = d.highlight;
  if (h) {
    const r = await call(commands.highlightsList(pid, h.citekey));
    const dto = r.ok ? r.data.find((x) => x.id === h.highlight_id) : undefined;
    if (dto?.text) {
      await quote(pid, { id: dto.id, citekey: dto.citekey, page: dto.page, text: dto.text });
      return;
    }
  }
  const paper = d.item.paper;
  if (!text || !paper) {
    toast.show({
      title: "This note has no quote",
      meta: "Add a > quote or create the note from a highlight.",
      tone: "info",
    });
    return;
  }
  await quote(pid, { citekey: paper.citekey, page: h?.page ?? paper.page ?? 0, text });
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
