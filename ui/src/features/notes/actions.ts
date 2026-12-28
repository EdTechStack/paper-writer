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

type NotePageRange = { page: number; lastPage?: number };

/**
 * PDF page range of the page text written in a note quote ("p. 4", "pp. 4–5",
 * "PDF page 4", "p. 6794"). `null` means the quote has no page at all.
 */
async function notePageRange(pid: string, citekey: string, page: string | null): Promise<NotePageRange | null> {
  if (!page) return null;
  const pdf = /^PDF pages? (\d+)(?:\s*[–-]\s*(\d+))?/i.exec(page);
  if (pdf) {
    const first = Math.max(0, Number(pdf[1]) - 1);
    const last = pdf[2] ? Math.max(first, Number(pdf[2]) - 1) : first;
    return last > first ? { page: first, lastPage: last } : { page: first };
  }
  const clean = page.replace(/^(pp?\.|S\.)\s*/i, "").trim();
  const ends = clean.split(/\s*[–—-]\s*/).filter(Boolean);
  const r = await call(commands.libraryPrintedPages(pid, citekey));
  if (r.ok && r.data.labels.length) {
    const find = (label: string) => r.data.labels.findIndex((l) => l.trim() === label);
    const first = find(ends[0] ?? "");
    if (first >= 0) {
      const found = ends.length > 1 ? find(ends[ends.length - 1]!) : first;
      const last = found > first ? found : first;
      return last > first ? { page: first, lastPage: last } : { page: first };
    }
  }
  const nums = ends.map((e) => /(\d+)/.exec(e)?.[1]).filter((n): n is string => !!n).map(Number);
  if (!nums.length) return null;
  const first = Math.max(0, nums[0]! - 1);
  const last = Math.max(first, (nums[nums.length - 1] ?? nums[0]!) - 1);
  return last > first ? { page: first, lastPage: last } : { page: first };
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
    const range = await notePageRange(pid, source.citekey, source.page);
    await quote(pid, {
      citekey: source.citekey,
      page: range?.page ?? null,
      lastPage: range?.lastPage,
      text,
    });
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
  await quote(pid, { citekey: paper.citekey, page: h?.page ?? paper.page ?? null, text });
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
