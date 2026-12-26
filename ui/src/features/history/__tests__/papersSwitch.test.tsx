import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { batch, createSignal } from "solid-js";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  HighlightChangeDto,
  HistoryEntry,
  MarginNoteChangeDto,
  PaperChangeDto,
  PapersCompareDto,
  ReaderDoc,
} from "~/ipc/client";
import { setHistoryApi, type HistoryApi } from "../api";
import { PapersHistory } from "../PapersHistory";

const entry = (over: Partial<HistoryEntry>): HistoryEntry => ({
  id: "t3",
  area: "papers",
  kind: "autosave",
  title: "Annotated Tessera + 2 papers",
  label: "v22.3",
  time: "2026-11-05T09:20:00Z",
  time_label: "10:20",
  day: "2026-11-05",
  day_label: "Today",
  words_added: 0,
  words_removed: 0,
  files: [],
  files_label: null,
  meta: null,
  milestone: null,
  papers: [],
  highlights: null,
  notes: null,
  count: null,
  source: null,
  restore_of: null,
  parent: null,
  merge: false,
  author: "Lena",
  ...over,
});

const v3 = entry({ id: "t3", label: "v22.3", title: "Annotated Tessera + 2 papers" });
const v2 = entry({ id: "b2", label: "v22.2", title: "Added 2 papers" });
const v1 = entry({ id: "b1", label: "v22.1", title: "Removed 1 paper" });

const highlight = (over: Partial<HighlightChangeDto>): HighlightChangeDto => ({
  status: "added",
  id: "h",
  color: "yellow",
  kind: "text",
  page: 0,
  quote: "A highlight",
  spans: [],
  section: null,
  note: null,
  rects: [],
  ...over,
});

const paper = (over: Partial<PaperChangeDto>): PaperChangeDto => ({
  citekey: "corrigan2024segmentlevel",
  file: "library/papers/corrigan2024segmentlevel.toml",
  title: "Tessera: Learning to Retrieve, Generate, and Critique",
  authors: "Corrigan et al.",
  year: 2024,
  venue: "ICLR",
  status: "modified",
  collections: ["Retrieval"],
  highlight_count: 12,
  note_count: 2,
  highlights: [],
  all_highlights: [],
  margin_notes: [],
  first_change_page: 0,
  pdf_sha: "sha-asai",
  ...over,
});

const note = (over: Partial<MarginNoteChangeDto>): MarginNoteChangeDto => ({
  status: "added",
  highlight_id: "h",
  page: 0,
  quote: "A highlight",
  old_note: null,
  new_note: "A note",
  spans: [],
  ...over,
});

const modified = (): PapersCompareDto => ({
  papers: [
    paper({ citekey: "corrigan2024segmentlevel", title: "Tessera: Learning to Retrieve, Generate, and Critique" }),
    paper({ citekey: "brattle2024input", title: "Lost in the Middle", authors: "Liu et al." }),
    paper({ citekey: "garrow2023document", title: "Sentinel", authors: "Shi et al." }),
  ],
  papers_added: 0,
  papers_removed: 0,
  highlights_added: 1,
  highlights_removed: 1,
  highlights_edited: 0,
  notes_added: 0,
  notes_removed: 0,
  notes_edited: 0,
});

const added = (): PapersCompareDto => ({
  papers: [
    paper({
      citekey: "ballard2020twotower",
      title: "Two-Tower Models for Open-Domain Passage Search",
      status: "added",
    }),
    paper({ citekey: "drayton2024stresstesting", title: "Benchmarking Large Language Models", status: "added" }),
  ],
  papers_added: 2,
  papers_removed: 0,
  highlights_added: 0,
  highlights_removed: 0,
  highlights_edited: 0,
  notes_added: 0,
  notes_removed: 0,
  notes_edited: 0,
});

const doc = (citekey: string): ReaderDoc => ({
  project_id: "p",
  citekey,
  sha: `sha-${citekey}`,
  page_count: 3,
  pages: [
    { w: 612, h: 792 },
    { w: 612, h: 792 },
    { w: 612, h: 792 },
  ],
  has_text: true,
  sections: [],
  last_page: 0,
});

let historyApi: Partial<HistoryApi>;

beforeEach(() => {
  historyApi = {
    papersCompare: async (_projectId, _base, target) => ({ ok: true, data: target === "t3" ? modified() : added() }),
    readerOpen: async (_projectId, citekey) => ({ ok: true, data: doc(citekey) }),
  };
  setHistoryApi(historyApi);
});

const renderPapers = () => {
  const [target, setTarget] = createSignal(v3);
  const [base, setBase] = createSignal(v2);
  render(() => (
    <PapersHistory
      projectId="p"
      entries={[v3, v2, v1]}
      base={base()}
      target={target()}
      now={new Date("2026-11-05T14:36:00Z")}
      onPickBase={vi.fn()}
      onRestore={vi.fn()}
    />
  ));
  return { target, base, setTarget, setBase };
};

describe("05G Papers · switching points and papers (owner review 4c #2)", () => {
  it("switches papers, then shows the added list and comes back to a working switcher", async () => {
    const readerOpen = vi.fn(async (_projectId: string, citekey: string) => ({ ok: true as const, data: doc(citekey) }));
    setHistoryApi({ ...historyApi, readerOpen });
    const { setTarget, setBase } = renderPapers();
    await waitFor(() => expect(screen.getByText("Tessera · 1 of 3")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Next paper" }));
    expect(screen.getByText("Lost in the Middle · 2 of 3")).toBeInTheDocument();
    await waitFor(() => expect(readerOpen).toHaveBeenCalledWith("p", "brattle2024input"));

    // A slow answer for the new point must not keep the old PDF on screen.
    let answer: (v: { ok: true; data: PapersCompareDto }) => void = () => {};
    setHistoryApi({
      ...historyApi,
      readerOpen,
      papersCompare: (_projectId, _base, target) => {
        if (target === "t3") return Promise.resolve({ ok: true as const, data: modified() });
        return new Promise((resolve) => {
          answer = resolve;
        });
      },
    });
    batch(() => {
      setBase(v1);
      setTarget(v2);
    });
    await waitFor(() => expect(screen.queryByText("Tessera · 1 of 3")).toBeNull());
    expect(screen.queryByText("Two-Tower Models for Open-Domain Passage Search")).toBeNull();
    answer({ ok: true, data: added() });
    await waitFor(() =>
      expect(screen.getByText("Two-Tower Models for Open-Domain Passage Search")).toBeInTheDocument(),
    );
    expect(screen.getByText("Paper list · 2 added since v22.1")).toBeInTheDocument();

    // …and back: the switcher paints the new page and still steps through papers.
    batch(() => {
      setBase(v2);
      setTarget(v3);
    });
    await waitFor(() => expect(screen.getByText("Tessera · 1 of 3")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Next paper" }));
    expect(screen.getByText("Lost in the Middle · 2 of 3")).toBeInTheDocument();
  });

  it("places margin cards on their highlight instead of a fixed column", async () => {
    const paperDto = paper({
      all_highlights: [
        highlight({ id: "h1", page: 0, rects: [{ x0: 72, y0: 100, x1: 300, y1: 120 }] }),
        highlight({ id: "h2", page: 0, rects: [{ x0: 72, y0: 400, x1: 300, y1: 420 }] }),
      ],
      margin_notes: [
        note({ highlight_id: "h1", page: 0, new_note: "First note", spans: [{ kind: "insert", text: "First note" }] }),
        note({ highlight_id: "h2", page: 0, new_note: "Second note", spans: [{ kind: "insert", text: "Second note" }] }),
      ],
    });
    setHistoryApi({
      ...historyApi,
      papersCompare: async () => ({
        ok: true,
        data: {
          ...modified(),
          papers: [paperDto],
        },
      }),
    });
    renderPapers();
    await waitFor(() => expect(screen.getByText("First note")).toBeInTheDocument());
    const cards = [...document.querySelectorAll<HTMLElement>("[data-status]")].filter((el) =>
      el.textContent?.includes("First note") || el.textContent?.includes("Second note"),
    );
    const tops = cards.map((el) => Number.parseFloat(el.style.top));
    expect(tops.length).toBe(2);
    // 100 pt and 400 pt at the page scale used by the rail (unknown in jsdom, but proportional).
    expect(tops[1]! - tops[0]!).toBeGreaterThan(200);
    expect(tops[1]! - tops[0]!).toBeLessThan(400);
    expect(screen.getByText("Margin notes · page 1")).toBeInTheDocument();
  });
});
