import { render } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { toast } from "~/components/Toast";
import type { HighlightDto, PaperDetail, ReaderDoc } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setReducedMotionOverride } from "~/design/motion";
import { clearCopiedQuote, copiedQuote } from "~/features/research/copiedQuote";
import { PdfView } from "../PdfView";
import { createReaderState } from "../state";
import type { PaperStore } from "../store";

vi.mock("../PdfPage", () => ({ PdfPage: () => null }));

class FakeResizeObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const AREA: HighlightDto = {
  id: "area1",
  citekey: "khan2018",
  page: 1,
  color: "blue",
  kind: "area",
  text: "",
  rects: [{ x0: 10, y0: 10, x1: 60, y1: 60 }],
  section: null,
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-12-01T10:00:00Z",
  edited: null,
};

const DOC: ReaderDoc = {
  project_id: "p1",
  citekey: "khan2018",
  sha: "abc",
  page_count: 3,
  pages: [
    { w: 595, h: 842 },
    { w: 595, h: 842 },
    { w: 595, h: 842 },
  ],
  has_text: true,
  sections: [],
  last_page: 0,
};

const DETAIL = {
  row: { citekey: "khan2018", title: "On Office Letters", authors_short: "Khan", year: 2018 },
  authors: [{ family: "Khan" }],
} as unknown as PaperDetail;

function fakeStore(): PaperStore {
  return {
    projectId: "p1",
    citekey: "khan2018",
    doc: () => ({ data: DOC, loading: false, error: null }),
    detail: () => ({ data: DETAIL, loading: false, error: null }),
    highlights: () => ({ data: [AREA], loading: false, error: null }),
  } as unknown as PaperStore;
}

const CONTEXT = {
  syntax: "typst" as const,
  bib_package: null,
  csquotes: false,
  style: "apa",
  page_wording: "labelled" as const,
  language: "en",
};

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
  setReducedMotionOverride(true);
});
afterEach(() => {
  clearMocks();
  clearCopiedQuote();
  toast.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  setReducedMotionOverride(null);
});

function mount() {
  const state = createReaderState({ page: 0 });
  const r = render(() => (
    <PdfView
      store={fakeStore()}
      doc={DOC}
      state={state}
      variant="reader"
      quoteLabel="Quote in Ch 3"
      onQuote={() => {}}
    />
  ));
  state.setSelected("area1");
  return { ...r, state };
}

async function until(ready: () => boolean, ms = 1000) {
  const start = performance.now();
  while (!ready() && performance.now() - start < ms) await new Promise((r) => setTimeout(r, 10));
  return ready();
}

describe("area highlight copy (Issue 11 §4, review)", () => {
  it("prepares the citation when selected and writes the clipboard at once on ⌘C", async () => {
    let contextCalls = 0;
    mockCommands({
      outline_get: () => ({
        total_words: 0,
        parts_before: [],
        parts_after: [],
        top_level: 1,
        chapters: [{ file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 0, done: false, sections: [], missing: false }],
      }),
      citations_context: () => {
        contextCalls++;
        return CONTEXT;
      },
      library_printed_pages: () => ({ labels: ["1", "2", "3"], source: "label" }),
      highlight_update: () => AREA,
    });
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    mount();
    // Selecting the area highlight fetches its citation before any key press.
    await until(() => contextCalls > 0);
    expect(contextCalls).toBeGreaterThan(0);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "c", metaKey: true, bubbles: true }));
    // Written inside the gesture, not after more IPC calls.
    expect(writeText).toHaveBeenCalledExactlyOnceWith("@khan2018[p. 2]");
    await until(() => copiedQuote()?.clipboard === "@khan2018[p. 2]");
    expect(copiedQuote()?.area).toBe(true);
    expect(copiedQuote()?.highlightId).toBe("area1");
  });

  it("shows an error toast when the clipboard refuses the write", async () => {
    mockCommands({
      outline_get: () => ({
        total_words: 0,
        parts_before: [],
        parts_after: [],
        top_level: 1,
        chapters: [{ file: "chapters/01-introduction.typ", title: "Introduction", number: 1, target_words: null, words: 0, done: false, sections: [], missing: false }],
      }),
      citations_context: () => CONTEXT,
      library_printed_pages: () => ({ labels: ["1", "2", "3"], source: "label" }),
    });
    const writeText = vi.fn(() => Promise.reject(new Error("denied")));
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    mount();
    await until(() => writeText.mock.calls.length >= 0 && document.body.textContent !== null);
    await new Promise((r) => setTimeout(r, 50));
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "c", metaKey: true, bubbles: true }));
    expect(await until(() => toast.list().some((t) => t.title === "Couldn’t copy the citation"))).toBe(true);
    expect(toast.list().find((t) => t.title === "Couldn’t copy the citation")?.tone).toBe("error");
  });
});
