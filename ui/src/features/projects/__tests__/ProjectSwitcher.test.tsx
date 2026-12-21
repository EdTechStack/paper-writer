import { fireEvent, render, screen } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { setProjectsForTests } from "~/shell/stores";
import { ProjectSwitcher, switcherRows } from "../ProjectSwitcher";
import { COUNTS, DEMO } from "./fixtures";

describe("switcher rows", () => {
  it("puts the current project first, shows 4 recent rows, filters all projects", () => {
    const rows = switcherRows(DEMO, "p3", "", new Date("2026-11-05T13:36:00Z"));
    expect(rows.filter((r) => r.kind === "project").map((r) => r.id)).toEqual(["p3", "p1", "p2", "p5"]);
    expect(rows.slice(-2).map((r) => r.id)).toEqual(["all-projects", "new-project"]);
    expect(switcherRows(DEMO, "p1", "legal", new Date("2026-11-05T13:36:00Z")).filter((r) => r.kind === "project").map((r) => r.id)).toEqual(["p4"]);
  });
});

describe("00E switcher keyboard", () => {
  beforeEach(() => {
    setProjectsForTests(DEMO, COUNTS);
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    mockCommands({ projects_open: () => DEMO[1] });
  });
  afterEach(() => clearMocks());

  it("moves with the arrow keys and opens with ↩", () => {
    const close = vi.fn();
    render(() => <ProjectSwitcher arg={undefined} close={close} />);
    const menu = screen.getByRole("menu", { name: "Switch project" });
    expect(menu).not.toHaveAttribute("aria-activedescendant"); // nothing highlighted at rest (Paper 00E)
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(menu.getAttribute("aria-activedescendant")).toBe("switcher-p2");
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(menu.getAttribute("aria-activedescendant")).toBe("switcher-p2");
    fireEvent.keyDown(menu, { key: "Enter" });
    expect(close).toHaveBeenCalled();
    expect(router.current()).toMatchObject({ kind: "project", projectId: "p2", view: "manuscript" });
  });

  it("type-to-filter narrows the rows and ↩ opens the first match", () => {
    const close = vi.fn();
    render(() => <ProjectSwitcher arg={undefined} close={close} />);
    const menu = screen.getByRole("menu", { name: "Switch project" });
    for (const k of "rag") fireEvent.keyDown(menu, { key: k });
    expect(screen.getByText("Evaluating RAG under Distribution Shift")).toBeInTheDocument();
    expect(screen.queryByText("Sparse vs. Dense Retrieval: A Survey")).toBeNull();
    fireEvent.keyDown(menu, { key: "Enter" });
    expect(router.current()).toMatchObject({ projectId: "p3" });
  });

  it("End reaches “New Project…”, which opens the sheet action", () => {
    const close = vi.fn();
    render(() => <ProjectSwitcher arg={undefined} close={close} />);
    const menu = screen.getByRole("menu", { name: "Switch project" });
    fireEvent.keyDown(menu, { key: "End" });
    expect(menu.getAttribute("aria-activedescendant")).toBe("switcher-new-project");
    fireEvent.keyDown(menu, { key: "Home" });
    fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(menu.getAttribute("aria-activedescendant")).toBe("switcher-new-project");
  });
});
