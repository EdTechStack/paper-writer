import { readFileSync } from "node:fs";
import { join } from "node:path";
import { render, screen } from "@solidjs/testing-library";
import { vi } from "vitest";
import type { ProjectView, Route } from "~/shell/router";
import { setProjectNav } from "~/shell/projectNav";

const state = vi.hoisted(() => ({
  route: { kind: "home", filter: "all" } as Route,
}));

vi.mock("~/shell/router", () => ({
  router: { current: () => state.route },
}));
vi.mock("~/shell/stores", () => ({
  bootstrap: () => null,
  projects: { counts: null },
  projectById: () => undefined,
  ensureProjectSummary: vi.fn(),
}));
vi.mock("~/shell/slots", () => ({
  palette: { open: vi.fn() },
  setSwitcherAnchor: vi.fn(),
  settings: { isOpen: () => false, close: vi.fn() },
  switcher: { isOpen: () => false, toggle: vi.fn() },
}));
vi.mock("~/shell/actions", () => ({ dispatch: vi.fn(), SHORTCUTS: {} }));
vi.mock("~/shell/ui", () => ({ toggleSidebar: vi.fn() }));
vi.mock("~/features/sync/BackupIndicator", () => ({ BackupIndicator: () => null }));

import { Sidebar } from "~/shell/Sidebar";

const ROOT = join(process.cwd(), "src");
const css = (path: string) => readFileSync(join(ROOT, path), "utf8");

const project = (view: ProjectView): Route => ({ kind: "project", projectId: "p1", view });

describe("sidebar", () => {
  it("renders the home sidebar with Projects and Across projects groups", () => {
    state.route = { kind: "home", filter: "all" };
    render(() => <Sidebar />);
    expect(screen.getByText("Projects")).toBeInTheDocument();
    expect(screen.getByText("Across projects")).toBeInTheDocument();
  });

  it("drops the Manuscript .typ meta and keeps History v24 from data", () => {
    state.route = project("manuscript");
    setProjectNav("counts", { history: "v24" });
    render(() => <Sidebar />);
    const manuscript = screen.getByRole("button", { name: "Manuscript" });
    expect(manuscript).not.toHaveTextContent(".typ");
    expect(screen.getByRole("button", { name: /History/ })).toHaveTextContent("v24");
  });

  it("renders the selected row with the filled icon twin and the pill class", () => {
    state.route = project("library");
    render(() => <Sidebar />);
    const library = screen.getByRole("button", { name: /Library/ });
    expect(library.querySelector("svg[data-filled='true']")).not.toBeNull();
    expect(library.className).toMatch(/selected/);
  });

  it("keeps the 40 px meta slot for every count", () => {
    const itemCss = css("components/SidebarItem.module.css");
    expect(itemCss).toMatch(/\.count \{[^}]*width: 40px/);
    expect(itemCss).toMatch(/font-variant-numeric: tabular-nums/);
    expect(itemCss).not.toMatch(new RegExp(["--f-", "mono"].join("")));
  });

  it("draws the selected row as a white pill with a mono icon, never blue", () => {
    const itemCss = css("components/SidebarItem.module.css");
    const shellCss = css("shell/Sidebar.module.css");
    expect(itemCss).toMatch(/\.ownPill\.selected \{[^}]*background: var\(--c-bg\)/);
    expect(itemCss).toMatch(/\.selected \.icon \{[^}]*var\(--c-text\)/);
    for (const sheet of [itemCss, shellCss]) {
      expect(sheet).not.toMatch(/#2f6beb/i);
      expect(sheet).not.toMatch(/var\(--c-accent/);
    }
  });

  it("styles section headers as SF 11 / 590 caps", () => {
    const itemCss = css("components/SidebarItem.module.css");
    expect(itemCss).toMatch(/\.heading \{[^}]*font-family: var\(--f-ui\)/);
    expect(itemCss).toMatch(/\.heading \{[^}]*font-size: 11px/);
    expect(itemCss).toMatch(/\.heading \{[^}]*font-weight: var\(--w-semibold\)/);
    expect(itemCss).toMatch(/\.heading \{[^}]*letter-spacing: 0\.06em/);
  });

  it("gives the current outline chapter the #0000000A row, number, label and percent", () => {
    const itemCss = css("components/SidebarItem.module.css");
    expect(itemCss).toMatch(/\.current \{[^}]*background: var\(--sb-outline-current\)/);
    expect(itemCss).toMatch(/\.current \.rowLabel \{[^}]*var\(--w-semibold\)/);
    expect(itemCss).toMatch(/\.percent \{[^}]*var\(--c-text-3\)/);
  });
});
