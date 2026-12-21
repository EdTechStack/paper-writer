/**
 * Owner review 4: coming back from the reader must keep the loaded Library
 * (no second loading state, no empty list) and restore its selection/scroll.
 */
import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { LibraryPage, PaperDetail, PaperRow } from "~/ipc/client";
import { resetReaderStoresForTests } from "~/features/reader/store";
import { LibraryView } from "../LibraryView";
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
  rows: Array.from({ length: 46 }, (_, i) => row(i)),
  total: 46,
  highlight_count: 12,
  counts: { all: 46, unread: 46, annotated: 0, cited: 0 },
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

let listCalls = 0;

const route = { kind: "project" as const, projectId: "p1", view: "library" as const };

beforeEach(() => {
  listCalls = 0;
  mockCommands({
    library_list: () => {
      listCalls += 1;
      return PAGE;
    },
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

describe("Library back navigation (owner review 4)", () => {
  it("keeps the loaded list on the first frame after coming back", async () => {
    const first = render(() => <LibraryView route={route} />);
    await screen.findAllByText("Paper 0");
    expect(screen.getByRole("grid").getAttribute("aria-rowcount")).toBe("46");
    first.unmount();
    expect(listCalls).toBe(1);

    render(() => <LibraryView route={route} />);
    // Synchronous: the remounted view already has the cached page.
    expect(screen.getAllByText("Paper 0").length).toBeGreaterThan(0);
    expect(screen.queryByText(/Drop PDFs here/)).not.toBeInTheDocument();
    expect(listCalls).toBe(1);
    expect(screen.getByRole("grid").getAttribute("aria-rowcount")).toBe("46");
  });

  it("keeps the selected paper and the scroll offset", async () => {
    const first = render(() => <LibraryView route={route} />);
    await screen.findAllByText("Paper 0");
    const details = () => within(screen.getByLabelText("Paper details"));
    expect(details().getAllByText("Paper 0").length).toBeGreaterThan(0);

    fireEvent.keyDown(window, { key: "ArrowDown" });
    await waitFor(() => expect(details().getAllByText("Paper 1").length).toBeGreaterThan(0));

    const scroller = screen.getByRole("rowgroup") as HTMLElement;
    scroller.scrollTop = 300;
    fireEvent.scroll(scroller);
    first.unmount();

    render(() => <LibraryView route={route} />);
    expect(details().getAllByText("Paper 1").length).toBeGreaterThan(0);
    await waitFor(() => expect((screen.getByRole("rowgroup") as HTMLElement).scrollTop).toBe(300));
  });
});
