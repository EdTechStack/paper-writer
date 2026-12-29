/**
 * 05a rule 4: Citations has one filter & sort button (board C8), its on state
 * follows a non-All Show filter, and Select is an icon button.
 */
import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { CitationRow, CitationsPage } from "~/ipc/client";
import { Toolbar } from "~/shell/Toolbar";
import { CitationsView } from "../CitationsView";

function row(i: number): CitationRow {
  return {
    citekey: `paper${i}`,
    number: i + 1,
    title: `Paper ${i}`,
    authors_short: "Hoffmann",
    venue: "NeurIPS",
    year: 2020,
    used_in: [],
    issues: [],
    in_library: true,
  };
}

const PAGE: CitationsPage = {
  rows: Array.from({ length: 8 }, (_, i) => row(i)),
  counts: { all: 8, cited: 6, uncited: 2, needs_fix: 0 },
  library_total: 46,
};

let filters: string[] = [];

const route = { kind: "project" as const, projectId: "p1", view: "citations" as const };

beforeEach(() => {
  filters = [];
  mockCommands({
    citations_list: (args) => {
      filters.push(args.filter as string);
      return PAGE;
    },
    citations_detail: () => null,
  });
});

afterEach(() => clearMocks());

describe("Citations toolbar (05a)", () => {
  it("filter button changes the filter and fills when non-All", async () => {
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");

    const filter = screen.getByRole("button", { name: "Filter & sort" });
    expect(filter).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /Cited/ }));

    await waitFor(() => expect(filters).toContain("cited"));
    expect(screen.getByRole("button", { name: "Filter & sort" })).toHaveAttribute("aria-pressed", "true");
  });

  it("copies cite keys with no chapters using the main file, inside the click", async () => {
    const paths: string[] = [];
    mockCommands({
      citations_list: () => PAGE,
      citations_detail: () => null,
      outline_get: () => ({ chapters: [], total_words: 0, parts_before: [], parts_after: [], top_level: 1 }),
      citations_context: (args) => {
        paths.push(args.path as string);
        return {
          syntax: "latex",
          bib_package: "none",
          csquotes: false,
          style: "plain",
          page_wording: "labelled",
          language: "en",
        };
      },
    });
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    await waitFor(() => expect(paths).toContain(""));
    await new Promise((r) => setTimeout(r, 20));
    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    fireEvent.click(screen.getAllByText("Paper 0")[0]!);
    const copy = await screen.findByRole("button", { name: /Copy cite keys/ });
    fireEvent.click(copy);
    expect(writeText).toHaveBeenCalledExactlyOnceWith("\\cite{paper0}");
    vi.unstubAllGlobals();
  });

  it("Select is an icon button", async () => {
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    expect(screen.getByRole("button", { name: "Select mode" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByText("Done")).not.toBeInTheDocument();
  });
});
