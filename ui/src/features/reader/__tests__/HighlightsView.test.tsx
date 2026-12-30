import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { toast } from "~/components/Toast";
import type { HighlightDto, PaperDetail } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setCursorSync } from "~/features/write/seams";
import { HighlightsView } from "../HighlightsView";
import type { PaperStore } from "../store";

const OUTLINE = {
  chapters: [
    {
      file: "chapters/03-retrieval.typ",
      title: "Retrieval",
      number: 3,
      target_words: null,
      words: 0,
      done: false,
      sections: [],
      missing: false,
    },
  ],
  total_words: 0,
  parts_before: [],
  parts_after: [],
  top_level: 1,
};

const base: Omit<HighlightDto, "id" | "page" | "color" | "text"> = {
  citekey: "abernathy2020selecting",
  kind: "text",
  rects: [{ x0: 0, y0: 100, x1: 10, y1: 110 }],
  section: null,
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-11-10T10:00:00Z",
  edited: null,
  not_found: false,
};

const LIST: HighlightDto[] = [
  { ...base, id: "a", page: 1, color: "pink", text: "their answers still cannot be traced to a source", note: "Motivation sentence", section: "§1 Introduction" },
  { ...base, id: "b", page: 1, color: "yellow", text: "We give a sequence model a small external passage index" },
  { ...base, id: "c", page: 3, color: "green", text: "The Lattice-Sequence model", note: "Variant @corrigan2024segmentlevel", note_cites: ["corrigan2024segmentlevel"], section: "§2 Methods" },
];

function fakeStore(items: HighlightDto[] = LIST) {
  const updates: Array<{ id: string; note?: string }> = [];
  const [list] = createSignal(items);
  const store = {
    projectId: "p1",
    citekey: "abernathy2020selecting",
    highlights: () => ({ data: list(), loading: false, error: null }),
    updateHighlight: async (id: string, patch: { note?: string }) => {
      updates.push({ id, note: patch.note });
      return null;
    },
  } as unknown as PaperStore;
  return { store, updates };
}

const DETAIL = { row: { citekey: "abernathy2020selecting", title: "Retrieval-Grounded Generation" } } as unknown as PaperDetail;

describe("Highlights view (02B)", () => {
  it("groups by page and filters + sorts from one menu", async () => {
    const { store } = fakeStore();
    render(() => <HighlightsView store={store} detail={DETAIL} onShowInPaper={() => {}} onQuote={() => {}} onBack={() => {}} />);
    expect(screen.getByText("Page 2")).toBeTruthy();
    expect(screen.getByText("Page 4")).toBeTruthy();
    expect(screen.getByText("· Introduction")).toBeTruthy();
    // The note's @key is shown as a cite chip, not twice.
    expect(screen.getByText("Variant")).toBeTruthy();
    expect(screen.getByText("@corrigan2024segmentlevel")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: /Green/ }));
    expect(screen.queryByText("Page 2")).toBeNull();
    expect(screen.getByText(/1 of 3 highlights from/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: /All/ }));
    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: /With notes/ }));
    expect(screen.queryByText("“We give a sequence model a small external passage index”")).toBeNull();
    expect(screen.getByText("“their answers still cannot be traced to a source”")).toBeTruthy();
  });

  it("edits a note inline and jumps to the paper", async () => {
    const { store, updates } = fakeStore();
    const shown: string[] = [];
    render(() => <HighlightsView store={store} detail={DETAIL} onShowInPaper={(h) => shown.push(h.id)} onQuote={() => {}} onBack={() => {}} />);
    fireEvent.click(screen.getByText("Motivation sentence"));
    const field = screen.getByPlaceholderText("Add a note…") as HTMLTextAreaElement;
    field.value = "Paraphrase, don't quote.";
    fireEvent.keyDown(field, { key: "Enter" });
    expect(updates).toEqual([{ id: "a", note: "Paraphrase, don't quote." }]);
    fireEvent.click(screen.getByText("Show in paper →"));
    expect(shown).toEqual(["a"]);
  });

  it("copies the focused highlight as clean plain text", async () => {
    mockCommands({
      outline_get: () => OUTLINE,
      citations_context: () => ({
        syntax: "typst",
        bib_package: null,
        csquotes: false,
        style: "apa",
        page_wording: "labelled",
        language: "en",
      }),
      library_printed_pages: () => ({
        labels: ["i", "4453", "4454", "4455"],
        source: "entry",
      }),
    });
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    render(() => <HighlightsView store={fakeStore().store} detail={DETAIL} onShowInPaper={() => {}} onQuote={() => {}} onBack={() => {}} />);
    const item = screen.getAllByRole("article")[0]!;
    await new Promise((r) => setTimeout(r, 20));
    fireEvent.keyDown(item, { key: "c", metaKey: true });
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledExactlyOnceWith("their answers still cannot be traced to a source"),
    );
    vi.unstubAllGlobals();
    clearMocks();
  });

  it("refreshes the quote context when the cursor moves to another file", async () => {
    const paths: string[] = [];
    mockCommands({
      outline_get: () => OUTLINE,
      citations_context: (args) => {
        const path = args.path as string;
        paths.push(path);
        const bare = path === "chapters/04-evaluation.typ";
        return {
          syntax: "typst",
          bib_package: null,
          csquotes: false,
          style: bare ? "chicago-author-date" : "apa",
          page_wording: bare ? "bare" : "labelled",
          language: "en",
        };
      },
    });
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    render(() => <HighlightsView store={fakeStore().store} detail={DETAIL} onShowInPaper={() => {}} onQuote={() => {}} onBack={() => {}} />);
    await waitFor(() => expect(paths).toContain("chapters/03-retrieval.typ"));
    await new Promise((r) => setTimeout(r, 20));
    setCursorSync({ projectId: "p1", path: "chapters/04-evaluation.typ", offset: 0 });
    await waitFor(() => expect(paths).toContain("chapters/04-evaluation.typ"));
    await new Promise((r) => setTimeout(r, 20));
    const item = screen.getAllByRole("article")[0]!;
    const setData = vi.fn();
    fireEvent.dragStart(item, { dataTransfer: { setData } });
    expect(setData).toHaveBeenCalledWith(
      "text/plain",
      '#quote[their answers still cannot be traced to a source] @abernathy2020selecting[2]',
    );
    writeText.mockClear();
    fireEvent.keyDown(item, { key: "c", metaKey: true });
    await waitFor(() =>
      expect(writeText).toHaveBeenCalledWith("their answers still cannot be traced to a source"),
    );
    setCursorSync(null);
    vi.unstubAllGlobals();
    clearMocks();
  });

  it("area highlight copy without a citation context writes no @key to the clipboard", async () => {
    mockCommands({
      outline_get: () => OUTLINE,
      citations_context: () => {
        throw new Error("no context");
      },
    });
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    const area: HighlightDto = { ...base, id: "area", page: 1, color: "blue", kind: "area", text: "", rects: [{ x0: 10, y0: 10, x1: 60, y1: 60 }] };
    render(() => <HighlightsView store={fakeStore([area]).store} detail={DETAIL} onShowInPaper={() => {}} onQuote={() => {}} onBack={() => {}} />);
    await new Promise((r) => setTimeout(r, 20));
    fireEvent.keyDown(screen.getAllByRole("article")[0]!, { key: "c", metaKey: true });
    await waitFor(() =>
      expect(toast.list().some((t) => t.title === "Couldn't read the citation setup")).toBe(true),
    );
    expect(writeText).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
    clearMocks();
  });

  it("says so with a toast when the citation context is missing", async () => {
    mockCommands({
      outline_get: () => OUTLINE,
      citations_context: () => {
        throw new Error("no context");
      },
    });
    render(() => <HighlightsView store={fakeStore().store} detail={DETAIL} onShowInPaper={() => {}} onQuote={() => {}} onBack={() => {}} />);
    await new Promise((r) => setTimeout(r, 20));
    const setData = vi.fn();
    fireEvent.dragStart(screen.getAllByRole("article")[0]!, { dataTransfer: { setData } });
    await waitFor(() =>
      expect(toast.list().some((t) => t.title === "Couldn't read the citation setup")).toBe(true),
    );
    clearMocks();
  });
});
