/**
 * 05b research slice: C1 inspector cross-fade plumbing, B1/B3 flip + ghosts,
 * B4 select-mode column, C2 narrow inspector.
 */
import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { CitationRow, CitationsPage } from "~/ipc/client";
import { Toolbar } from "~/shell/Toolbar";
import { CitationsView } from "../CitationsView";

function row(i: number, cited = i % 2 === 0): CitationRow {
  return {
    citekey: `paper${i}`,
    number: i + 1,
    title: `Paper ${i}`,
    authors_short: "Hoffmann",
    venue: "NeurIPS",
    year: 2020,
    used_in: cited ? [{ file: "chapters/03.typ", line: 4, label: "Ch 3", broken: false }] : [],
    issues: [],
    in_library: true,
  };
}

const ALL = Array.from({ length: 4 }, (_, i) => row(i));

const route = { kind: "project" as const, projectId: "p1", view: "citations" as const };

function page(rows: CitationRow[]): CitationsPage {
  return {
    rows,
    counts: { all: ALL.length, cited: 2, uncited: 2, needs_fix: 0 },
    library_total: 46,
  };
}

beforeEach(() => {
  mockCommands({
    citations_list: (args) => (args.filter === "cited" ? page(ALL.filter((r) => r.used_in.length)) : page(ALL)),
    citations_detail: () => null,
  });
});

afterEach(() => {
  clearMocks();
  // FLIP ghosts live on <body> until their fade ends; don't leak them into the next test.
  for (const g of Array.from(document.querySelectorAll("[data-flip-ghost]"))) g.remove();
});

describe("Citations motion (05b research)", () => {
  it("B1/B3: filtering flips the rows and fades the leavers as ghosts", async () => {
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    expect(document.querySelectorAll("[data-flip-key]").length).toBe(4);

    fireEvent.click(screen.getByRole("button", { name: "Filter & sort" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: /Cited/ }));

    await waitFor(() => expect(document.querySelectorAll("[data-flip-key]").length).toBe(2));
    await waitFor(() => expect(document.querySelectorAll("[data-flip-ghost]").length).toBe(2));
  });

  it("B4: Select mode mounts the checkbox column; leaving removes it", async () => {
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");

    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    await waitFor(() => expect(screen.getAllByRole("checkbox").length).toBe(5));

    fireEvent.click(screen.getByRole("button", { name: "Select mode" }));
    await waitFor(() => expect(screen.queryAllByRole("checkbox").length).toBe(0));
  });

  it("C1: selecting another row cross-fades the inspector content", async () => {
    render(() => (
      <>
        <CitationsView route={route} />
        <Toolbar />
      </>
    ));
    await screen.findAllByText("Paper 0");
    const pane = screen.getByLabelText("Reference");
    expect(within(pane).getByText("Paper 0")).toBeInTheDocument();

    fireEvent.click(screen.getByText("Paper 1"));
    await waitFor(() => expect(within(pane).getByText("Paper 1")).toBeInTheDocument());
  });

  it("C2: below 1280 px the inspector is not mounted", async () => {
    const original = window.matchMedia;
    window.matchMedia = ((query: string) => ({
      matches: true,
      media: query,
      onchange: null,
      addEventListener: () => {},
      removeEventListener: () => {},
      addListener: () => {},
      removeListener: () => {},
      dispatchEvent: () => false,
    })) as unknown as typeof window.matchMedia;
    try {
      render(() => (
        <>
          <CitationsView route={route} />
          <Toolbar />
        </>
      ));
      await screen.findAllByText("Paper 0");
      expect(screen.queryByLabelText("Reference")).toBeNull();
    } finally {
      window.matchMedia = original;
    }
  });
});
