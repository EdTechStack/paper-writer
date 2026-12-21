import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { tapMotion } from "~/design/motion";
import { Toolbar } from "~/shell/Toolbar";
import { setBootstrapForTests } from "~/shell/stores";
import { ProjectsHome } from "../ProjectsHome";
import { bootstrapFixture, COUNTS, DEMO } from "./fixtures";

type ListArgs = { filter: string; sort: string };

describe("00B projects home", () => {
  let calls: ListArgs[];
  beforeEach(() => {
    calls = [];
    setBootstrapForTests(bootstrapFixture());
    mockCommands({
      projects_list: (a) => {
        calls.push(a as ListArgs);
        const filter = (a as ListArgs).filter;
        const list = filter === "theses" ? DEMO.filter((p) => p.kind.endsWith("thesis")) : DEMO;
        return { projects: list, counts: COUNTS };
      },
    });
  });
  afterEach(() => {
    tapMotion(null);
    clearMocks();
  });

  it("animates the card grid on its first appearance (B7)", async () => {
    const seen: Element[] = [];
    tapMotion((el) => seen.push(el));
    render(() => (
      <>
        <Toolbar />
        <ProjectsHome route={{ kind: "home", filter: "all" }} />
      </>
    ));
    await screen.findByText("Continue where you left off");
    await waitFor(() => expect(seen.some((el) => el.hasAttribute("data-project-card"))).toBe(true));
    tapMotion(null);
  });

  it("renders hero, grid and toolbar from projects_list", async () => {
    render(() => (
      <>
        <Toolbar />
        <ProjectsHome route={{ kind: "home", filter: "all" }} />
      </>
    ));
    await screen.findByText("Continue where you left off");
    // A4 cross-fade: a leaving copy may still be on screen (inert, aria-hidden).
    const live = screen.getAllByText("3 theses · 4 papers & reports").filter((el) => !el.closest('[aria-hidden="true"]'));
    expect(live).toHaveLength(1);
    expect(screen.getByText("Chapter 3 of 6")).toBeInTheDocument();
    expect(screen.getByText("due · 101 days")).toBeInTheDocument();
    // The hero project is not repeated in the grid; 3 cards + "Show all 7".
    expect(screen.getByText("Seminar paper · edited 2 d ago")).toBeInTheDocument();
    expect(screen.getByText("Workshop paper · edited 5 d ago")).toBeInTheDocument();
    expect(screen.getByText("Bachelor’s thesis · Jul 2024")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open Reading Group Report: Dense Passage Retrieval" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show all 7" }));
    expect(screen.getByRole("button", { name: "Open Reading Group Report: Dense Passage Retrieval" })).toBeInTheDocument();
  });

  it("wires the sort menu to projects_list", async () => {
    render(() => (
      <>
        <Toolbar />
        <ProjectsHome route={{ kind: "home", filter: "all" }} />
      </>
    ));
    await screen.findByText("Continue where you left off");
    const filter = screen.getByRole("button", { name: "Sort projects" });
    // Sort-only menu: the button never turns on (nothing is filtered out).
    expect(filter).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "Due date" }));
    await waitFor(() => expect(calls.at(-1)).toEqual({ filter: "all", sort: "due-date" }));
    expect(filter).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "A–Z" }));
    await waitFor(() => expect(calls.at(-1)).toEqual({ filter: "all", sort: "alphabetical" }));
    fireEvent.click(filter);
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "Recent" }));
    await waitFor(() => expect(calls.at(-1)?.sort).toBe("recent"));
  });

  it("drives the projects_list filter from the sidebar route", async () => {
    render(() => (
      <>
        <Toolbar />
        <ProjectsHome route={{ kind: "home", filter: "theses" }} />
      </>
    ));
    await waitFor(() => expect(calls.some((c) => c.filter === "theses")).toBe(true));
    expect(await screen.findByRole("heading", { name: "Theses" })).toBeInTheDocument();
    // No hero outside "All Projects".
    expect(screen.queryByText("Continue where you left off")).toBeNull();
  });

  it("offers Import from Overleaf as a live link (no Coming soon)", async () => {
    render(() => (
      <>
        <Toolbar />
        <ProjectsHome route={{ kind: "home", filter: "all" }} />
      </>
    ));
    await screen.findByText("Continue where you left off");
    const overleaf = screen.getByRole("button", { name: "Overleaf" });
    expect(overleaf).not.toHaveAttribute("aria-disabled");
    expect(screen.queryByText("Coming soon")).toBeNull();
  });
});
