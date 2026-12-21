import { fireEvent, render, screen } from "@solidjs/testing-library";
import type { PaletteItem, PaletteResults, PaletteSection, Result } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { lastAction, registerAction } from "~/shell/actions";
import { router } from "~/shell/router";
import { CommandPalette, setPaletteSearchForTests } from "../CommandPalette";
import { matchRuns } from "../Highlight";
import "../research";
import { createPaletteSearch } from "../search";
import { groupItems, runPaletteItem } from "../sections";

const tick = () => new Promise((r) => setTimeout(r, 0));

const item = (
  id: string,
  section: PaletteSection,
  title: string,
  more: Partial<PaletteItem> = {},
): PaletteItem => ({
  id,
  section,
  title,
  subtitle: section === "projects" ? "Master's Thesis · Typst" : null,
  icon: section === "projects" ? "doc" : "plus",
  shortcut: null,
  matches: [],
  score: 1,
  extra: null,
  ...more,
});

const ok = (items: PaletteItem[], query = ""): Result<PaletteResults> => ({
  ok: true,
  data: { query, scope: null, items, total: items.length },
});

/** A search whose responses resolve when the test says so. */
function deferredSearch() {
  const pending: Array<{
    q: string;
    scope: PaletteSection | null;
    resolve: (r: Result<PaletteResults>) => void;
  }> = [];
  const fn = (q: string, scope?: PaletteSection | null) =>
    new Promise<Result<PaletteResults>>((resolve) => pending.push({ q, scope: scope ?? null, resolve }));
  return { fn, pending };
}

afterEach(() => {
  setPaletteSearchForTests(null);
  clearMocks();
});

describe("palette search", () => {
  it("sends one call per query and drops a stale late answer", async () => {
    const d = deferredSearch();
    const s = createPaletteSearch(d.fn);
    void s.run("t");
    void s.run("th");
    // One call per keystroke, not one per section.
    expect(d.pending.map((p) => [p.q, p.scope])).toEqual([
      ["t", null],
      ["th", null],
    ]);
    // Newest answers first…
    d.pending[1]!.resolve(ok([item("paper:p/th", "papers", "th")], "th"));
    await tick();
    expect(s.results()?.items.map((i) => i.id)).toEqual(["paper:p/th"]);
    expect(s.results()?.total).toBe(1);
    // …then the older one arrives late and is ignored.
    d.pending[0]!.resolve(ok([item("paper:p/t", "papers", "t")], "t"));
    await tick();
    expect(s.results()?.items.map((i) => i.id)).toEqual(["paper:p/th"]);
  });

  it("cancelled responses are silent; an empty query or a scope is one call", async () => {
    const d = deferredSearch();
    const s = createPaletteSearch(d.fn);
    void s.run("");
    void s.run("gran", "notes");
    expect(d.pending.map((p) => [p.q, p.scope])).toEqual([
      ["", null],
      ["gran", "notes"],
    ]);
    d.pending[1]!.resolve({ ok: false, error: { kind: "Cancelled", message: "Cancelled", detail: null } });
    await tick();
    expect(s.error()).toBeNull();
    expect(s.busy()).toBe(true);
    d.pending[0]!.resolve(ok([], ""));
    await tick();
    expect(s.busy()).toBe(false);
  });
});

describe("palette grouping and highlighting", () => {
  it("groups by section in registry order (Projects before Actions), keeping rank order", () => {
    const groups = groupItems([
      item("action:settings.open", "actions", "Settings"),
      item("project:a", "projects", "A"),
      item("action:project.new", "actions", "New Project…"),
      item("project:b", "projects", "B"),
    ]);
    expect(groups.map((g) => g.label)).toEqual(["Projects", "Actions"]);
    expect(groups[1]!.items.map((i) => i.id)).toEqual(["action:settings.open", "action:project.new"]);
  });

  it("highlights code-point indices", () => {
    expect(matchRuns("Münster", [0, 1])).toEqual([
      { text: "Mü", hit: true },
      { text: "nster", hit: false },
    ]);
    expect(matchRuns("a😀b", [2])).toEqual([
      { text: "a😀", hit: false },
      { text: "b", hit: true },
    ]);
  });
});

describe("palette actions", () => {
  it("maps action ids to dispatch(<menu id>)", () => {
    const h = vi.fn();
    const off = registerAction("project.new", h);
    runPaletteItem(item("action:project.new", "actions", "New Project…"));
    expect(h).toHaveBeenCalledTimes(1);
    expect(lastAction()?.id).toBe("project.new");
    off();
  });

  it("opens projects (manuscript view) and touches last_opened", async () => {
    const opened: string[] = [];
    mockCommands({ projects_open: (a) => (opened.push(a.id as string), null) });
    runPaletteItem(item("project:01ABC", "projects", "Master's Thesis"));
    expect(router.current()).toEqual({ kind: "project", projectId: "01ABC", view: "manuscript" });
    await tick();
    expect(opened).toEqual(["01ABC"]);
  });

  it("routes go.templates (no global action) to the templates view", () => {
    runPaletteItem(item("action:go.templates", "actions", "Templates"));
    expect(router.current()).toEqual({ kind: "templates" });
  });
});

describe("CommandPalette keyboard", () => {
  it("navigates with ↑↓ across groups and runs the selected item on ↩", async () => {
    const items = [
      item("project:p1", "projects", "Master's Thesis", { matches: [9, 10] }),
      item("action:settings.open", "actions", "Settings", { shortcut: "⌘," }),
      item("action:project.new", "actions", "New Project…", { shortcut: "⌘⇧N" }),
    ];
    setPaletteSearchForTests(async (q) => ok(items, q));
    const close = vi.fn();
    const h = vi.fn();
    const off = registerAction("project.new", h);
    render(() => <CommandPalette arg={undefined} close={close} />);
    await tick();

    const input = screen.getByRole("combobox", { name: "Search everything" });
    const options = () => screen.getAllByRole("option");
    expect(options()).toHaveLength(3);
    expect(options()[0]).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("Projects")).toBeInTheDocument();
    expect(screen.getByText("Actions")).toBeInTheDocument();

    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    fireEvent.keyDown(input, { key: "ArrowDown" }); // clamps at the end
    expect(options()[2]).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(options()[1]).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(input, { key: "ArrowDown" });

    fireEvent.keyDown(input, { key: "Enter" });
    expect(close).toHaveBeenCalledTimes(1);
    expect(h).toHaveBeenCalledTimes(1);
    off();
  });

  it("tab scopes the query to one section; typing searches per keystroke", async () => {
    const calls: Array<[string, PaletteSection | null]> = [];
    setPaletteSearchForTests(async (q, scope = null) => {
      calls.push([q, scope]);
      const all = [item("project:p1", "projects", "Thesis"), item("action:settings.open", "actions", "Settings")];
      const items = scope ? all.filter((i) => i.section === scope) : all;
      return ok(items, q);
    });
    render(() => <CommandPalette arg={undefined} close={() => {}} />);
    await tick();
    const input = screen.getByRole("combobox");
    fireEvent.input(input, { target: { value: "th" } });
    await tick();
    // One batched call for "All" (Issue 5: was one per section).
    expect(calls.filter(([q]) => q === "th").map(([, sc]) => sc)).toEqual([null]);
    expect(screen.getAllByRole("option")).toHaveLength(2);

    calls.length = 0;
    fireEvent.keyDown(input, { key: "Tab" }); // home: Papers first
    await tick();
    expect(calls).toEqual([["th", "papers"]]);
    expect(screen.getByRole("button", { name: "Papers" })).toBeInTheDocument();
    fireEvent.keyDown(input, { key: "Tab", shiftKey: true }); // back to All
    await tick();
    fireEvent.keyDown(input, { key: "Tab", shiftKey: true }); // → Actions (last)
    await tick();
    expect(screen.getAllByRole("option")).toHaveLength(1);
    expect(screen.getAllByRole("option")[0]).toHaveTextContent("Settings");
    expect(screen.getByText("⌘↩")).toBeInTheDocument();
    expect(screen.getByText(/open in the editor/)).toBeInTheDocument();
  });

});
