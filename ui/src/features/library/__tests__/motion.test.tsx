/**
 * 05b research slice: C1 library inspector content cross-fades between papers.
 */
import { render, screen, within } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { LibraryPage, PaperDetail, PaperRow } from "~/ipc/client";
import { resetReaderStoresForTests } from "~/features/reader/store";
import { Toolbar } from "~/shell/Toolbar";
import { LibraryView, screenState } from "../LibraryView";
import { resetLibraryStoreForTests } from "../store";

function row(i: number): PaperRow {
  return {
    project_id: "p1",
    citekey: `paper${i}`,
    title: `Paper ${i}`,
    authors_short: "Hoffmann",
    year: 2020,
    venue: "NeurIPS",
    reading: "unread",
    percent: 0,
    cited_in: [],
    highlight_count: 0,
    note_count: 0,
    added: "2026-11-14T08:00:00Z",
    thumb_url: null,
    has_pdf: true,
    attachment_status: "present",
    pdf_sha: null,
    is_new: false,
    needs_review: false,
    project_title: null,
    search_match: null,
  };
}

const PAGE: LibraryPage = {
  rows: [row(0), row(1)],
  total: 2,
  highlight_count: 0,
  counts: { all: 2, unread: 2, annotated: 0, cited: 0 },
  importing: 0,
  missing_pdfs: 0,
};

const DETAIL: PaperDetail = {
  row: row(0),
  authors: [],
  entry_type: "article",
  doi: null,
  arxiv: null,
  url: null,
  pages: null,
  abstract_text: null,
  collections: [],
  attachments: [],
  page_count: 19,
  highlights: [],
  reading: { state: "unread", page: 0, max_page: 0, percent: 0, last_opened: null, seconds_read: 0, queue_position: null },
  note: { headline: null, relevance: "supporting", summary: null, questions: [], edited: null },
  bibtex: "",
  fresh: false,
  pdf_sha: null,
  attachment_status: "present",
  version_changed: false,
  used_in: [],
};

const route = { kind: "project" as const, projectId: "p1", view: "library" as const };

beforeEach(() => {
  screenState.init = { sort: { col: "year", dir: "desc" } };
  mockCommands({
    library_list: () => PAGE,
    library_collections: () => [],
    reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
    citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
    library_paper: () => DETAIL,
  });
});

afterEach(() => {
  clearMocks();
  resetLibraryStoreForTests();
  resetReaderStoresForTests();
});

describe("Library motion (05b research)", () => {
  it("C1: the inspector content is wrapped in a keyed cross-fade", async () => {
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    const pane = screen.getByLabelText("Paper details");
    expect(within(pane).getAllByText("Paper 0").length).toBeGreaterThan(0);
    // C1: the content lives in the keyed Swap wrapper (the card-free cross-fade).
    expect(pane.firstElementChild?.className).toContain("swap");
  });
});
