/**
 * 05a rules 4–6: one filter & sort button (board C8), icon-only Select, and
 * 01K = 01A with the menu open.
 */
import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { LibraryPage, PaperDetail, PaperRow } from "~/ipc/client";
import { resetReaderStoresForTests } from "~/features/reader/store";
import { screenCodes } from "~/shell/screens";
import { Toolbar } from "~/shell/Toolbar";
import { LibraryView, screenState } from "../LibraryView";
import { resetLibraryStoreForTests } from "../store";
import "../screens";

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
  counts: { all: 46, unread: 23, annotated: 5, cited: 2 },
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

let filters: string[] = [];

const route = { kind: "project" as const, projectId: "p1", view: "library" as const };

beforeEach(() => {
  filters = [];
  screenState.init = { sort: { col: "year", dir: "desc" } };
  mockCommands({
    library_list: (args) => {
      const query = args.query as { filter: string };
      filters.push(query.filter);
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

describe("Library toolbar (05a)", () => {
  it("01K is a registered deep link", () => {
    expect(screenCodes()).toContain("01K");
  });

  it("filter button changes the list filter and the subtitle; on iff non-All", async () => {
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");

    const filter = screen.getByRole("button", { name: "Filter & sort" });
    expect(filter).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(filter);

    const unread = await screen.findByRole("menuitemradio", { name: /Unread/ });
    fireEvent.click(unread);

    await waitFor(() => expect(filters).toContain("unread"));
    expect(screen.getByRole("button", { name: "Filter & sort" })).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByText(/Unread · 23 of 46 papers · newest first/)).toBeInTheDocument();
  });

  it("opens the filter & sort menu for the 01K deep link", async () => {
    screenState.filterMenu = true;
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    expect(await screen.findByRole("menu", { name: "Filter & sort" })).toBeInTheDocument();
  });

  it("Select is an icon button that toggles with no Done text", async () => {
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");

    expect(screen.getByRole("button", { name: "Select mode" })).toHaveAttribute("aria-pressed", "false");
    expect(screen.queryByText("Done")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    expect(screen.getByRole("button", { name: "Select mode" })).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    expect(screen.getByRole("button", { name: "Select mode" })).toHaveAttribute("aria-pressed", "false");
  });

  it("Select mode adds no count row; Select sits between Filter & sort and search", async () => {
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    const select = screen.getByRole("button", { name: "Select mode" });
    const filter = screen.getByRole("button", { name: /Filter/ });
    const search = screen.getByRole("searchbox", { name: "Search library" });
    // Document order: Filter & sort → Select → search.
    expect(filter.compareDocumentPosition(select) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(select.compareDocumentPosition(search) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.click(select);
    await Promise.resolve();
    expect(screen.queryByText(/selected of|of 46 papers · sorted by/)).not.toBeInTheDocument();
    expect(document.querySelectorAll("[data-check-cell]").length).toBeGreaterThan(0);
  });

  it("Select mode keeps the subtitle and the Download missing PDFs button", async () => {
    mockCommands({
      library_list: () => ({ ...PAGE, missing_pdfs: 3 }),
      library_collections: () => [],
      reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
      citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
      library_paper: () => DETAIL,
    });
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    const subtitle = () => document.querySelector("[data-toolbar] h1")?.nextElementSibling?.textContent;
    const download = () => screen.queryByRole("button", { name: /Download missing PDFs/ });
    await waitFor(() => expect(subtitle()).toContain("3 PDFs not on this Mac"));
    const before = subtitle();
    expect(download()).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    await Promise.resolve();
    expect(subtitle()).toBe(before);
    expect(download()).toBeInTheDocument();
  });
  it("typing in search keeps the same focused field while results reload", async () => {
    mockCommands({
      library_list: (args) => {
        const query = args.query as { search: string | null };
        return query.search ? { ...PAGE, rows: PAGE.rows.slice(0, 2), total: 2 } : PAGE;
      },
      library_collections: () => [],
      reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
      citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
      library_paper: () => DETAIL,
    });
    render(() => (
      <>
        <LibraryView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    const subtitle = () => document.querySelector("[data-toolbar] h1")?.nextElementSibling?.textContent;
    const before = subtitle();
    const input = screen.getByRole("searchbox", { name: "Search library" }) as HTMLInputElement;
    input.focus();
    input.value = "p";
    fireEvent.input(input);
    // The reload changes the subtitle; the field must survive it (it used to be rebuilt and lose focus).
    await waitFor(() => expect(subtitle()).not.toBe(before), { timeout: 2000 });
    expect(screen.getByRole("searchbox", { name: "Search library" })).toBe(input);
    expect(document.activeElement).toBe(input);
  });
});
