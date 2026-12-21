/**
 * 05b `lists` slice behaviour on the Library: search waits for the typing pause
 * (B1), Delete removes through the controller (B3), Select mode brings the
 * checkbox lane (B4). The FLIP rows live in the virtualiser (not laid out in
 * jsdom); the primitive itself is covered in `design/__tests__/flip.test.ts`.
 */
import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { LibraryPage, LibraryQuery, PaperDetail, PaperRow } from "~/ipc/client";
import { resetReaderStoresForTests } from "~/features/reader/store";
import { Toolbar } from "~/shell/Toolbar";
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
  rows: Array.from({ length: 12 }, (_, i) => row(i)),
  total: 12,
  highlight_count: 3,
  counts: { all: 12, unread: 12, annotated: 0, cited: 0 },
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

let queries: LibraryQuery[] = [];
let removes = 0;

const route = { kind: "project" as const, projectId: "p1", view: "library" as const };

beforeEach(() => {
  queries = [];
  removes = 0;
  mockCommands({
    library_list: (args) => {
      queries.push(args.query as LibraryQuery);
      return PAGE;
    },
    library_collections: () => [],
    reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
    citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
    library_paper: () => DETAIL,
    library_remove: () => {
      removes += 1;
      return { count: 1, token: "undo-1" };
    },
  });
});

afterEach(() => {
  vi.useRealTimers();
  clearMocks();
  resetLibraryStoreForTests();
  resetReaderStoresForTests();
});

const view = () => (
  <>
    <LibraryView route={route} />
    <Toolbar />
  </>
);

describe("Library motion (05b lists)", () => {
  it("reloads only when typing pauses (B1)", async () => {
    render(view);
    await screen.findAllByText("Paper 0");
    const before = queries.length;

    vi.useFakeTimers();
    const input = screen.getByRole("searchbox", { name: "Search library" });
    fireEvent.input(input, { target: { value: "rag" } });
    await vi.advanceTimersByTimeAsync(100);
    expect(queries.length).toBe(before);

    await vi.advanceTimersByTimeAsync(120);
    expect(queries.length).toBe(before + 1);
    expect(queries.at(-1)?.search).toBe("rag");
  });

  it("Clear search in the no-results state reloads the full list", async () => {
    mockCommands({
      library_list: (args) => {
        const query = args.query as LibraryQuery;
        queries.push(query);
        return query.search ? { ...PAGE, rows: [], total: 0 } : PAGE;
      },
      library_collections: () => [],
      reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
      citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
      library_paper: () => DETAIL,
    });
    render(view);
    await screen.findAllByText("Paper 0");
    fireEvent.input(screen.getByRole("searchbox", { name: "Search library" }), { target: { value: "zzz" } });
    fireEvent.click(await screen.findByRole("button", { name: "Clear search" }, { timeout: 2000 }));
    await waitFor(() => expect(queries.at(-1)?.search ?? "").toBe(""));
    expect(await screen.findAllByText("Paper 0")).not.toHaveLength(0);
  });

  it("Delete removes the selected row through the controller (B3)", async () => {
    render(view);
    await screen.findAllByText("Paper 0");

    fireEvent.keyDown(window, { key: "Delete" });
    await waitFor(() => expect(removes).toBe(1));
  });

  it("Select mode mounts the checkbox lane before the row content (B4)", async () => {
    render(view);
    await screen.findAllByText("Paper 0");
    expect(document.querySelector("[data-check-cell]")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    const header = document.querySelector<HTMLElement>("[data-select-row]");
    expect(header?.querySelector(":scope > [data-check-cell]")).not.toBeNull();
  });
});
