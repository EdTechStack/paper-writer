import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { LatexStatus, ProjectSummary } from "~/ipc/client";
import { setProjectsForTests } from "~/shell/stores";
import { LatexPane } from "../panes/Latex";

const project: ProjectSummary = {
  id: "p-latex",
  path: "/tmp/sparse",
  title: "Sparse vs. Dense Retrieval",
  short_title: "Seminar paper",
  kind: "seminar-report",
  status: "writing",
  engine: "latex",
  engine_version: "tex-2026",
  template_id: "latex-blank",
  template_variant: null,
  language: "en",
  field: null,
  due: null,
  last_opened: null,
  last_edited: null,
  word_count: null,
  page_count: null,
  chapter_progress: [],
  current_chapter: null,
  thumbnail_url: null,
  missing: false,
  archived: false,
  read_only: false,
};

const STATUS: LatexStatus = {
  managed: { source: "managed", label: "TeX Live 2026", path: "/components/tex/2026/bin/arm64" },
  system: [{ source: "system", label: "MacTeX 2025", path: "/Library/TeX/texbin" }],
  use_system: null,
  auto_install: true,
  disk_bytes: 412_000_000,
  download_bytes: null,
  pinned_by: ["Sparse vs. Dense Retrieval"],
};

let status: LatexStatus = STATUS;
let auto: boolean[] = [];
let revealed: string[] = [];

function mocks() {
  auto = [];
  revealed = [];
  mockCommands({
    latex_status: () => status,
    latex_use_system: (a) => ({
      ...status,
      use_system: (a.path as string | null) ?? null,
    }),
    latex_set_auto_install: (a) => {
      auto.push(a.on as boolean);
      status = { ...status, auto_install: a.on as boolean };
      return status;
    },
    latex_remove: () => ({ ...status, managed: null, pinned_by: [] }),
    latex_reveal_log: (a) => void revealed.push(a.projectId as string),
  });
}

beforeEach(() => {
  status = STATUS;
  setProjectsForTests([project], null);
  mocks();
});

afterEach(() => {
  clearMocks();
  setProjectsForTests([], null);
});

describe("Settings › LaTeX (10A-latex)", () => {
  it("shows the two distributions, disk use and the pinned Remove reason", async () => {
    render(() => <LatexPane />);
    expect(await screen.findByText("Managed TeX Live 2026")).toBeInTheDocument();
    expect(await screen.findByText("Installed")).toBeInTheDocument();
    expect(screen.getByText("Use my own TeX installation")).toBeInTheDocument();
    expect(screen.getByText(/Found MacTeX 2025 in/)).toBeInTheDocument();
    expect(screen.getByText("412 MB")).toBeInTheDocument();
    expect(screen.getByText(/Used by “Sparse vs. Dense Retrieval”/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Remove…" })).toBeDisabled();
  });

  it("persists the automatic package install switch", async () => {
    render(() => <LatexPane />);
    await screen.findByText("Installed");
    const sw = screen.getByRole("switch", { name: "Install missing packages automatically" });
    expect(sw).toHaveAttribute("aria-checked", "true");
    fireEvent.click(sw);
    await waitFor(() => expect(auto).toEqual([false]));
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Install missing packages automatically" })).toHaveAttribute("aria-checked", "false"),
    );
  });

  it("reveals the build log through the LaTeX project", async () => {
    render(() => <LatexPane />);
    await screen.findByText("Installed");
    fireEvent.click(screen.getByRole("button", { name: "Show Build Log" }));
    await waitFor(() => expect(revealed).toEqual(["p-latex"]));
  });

  it("offers Install and hides Packages/Remove when no managed TeX exists", async () => {
    status = { ...STATUS, managed: null, disk_bytes: 0, download_bytes: 110_000_000, pinned_by: [] };
    render(() => <LatexPane />);
    expect(await screen.findByText("About 110 MB download")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Install LaTeX" })).toBeInTheDocument();
    expect(screen.queryByText("Packages")).toBeNull();
    expect(screen.queryByText("Remove LaTeX")).toBeNull();
  });

  it("disables auto-install for an own installation and hides disk use", async () => {
    status = { ...STATUS, use_system: "/Library/TeX/texbin", pinned_by: [] };
    render(() => <LatexPane />);
    expect(await screen.findByText("Your TeX installation manages its own packages.")).toBeInTheDocument();
    const sw = screen.getByRole("switch", { name: "Install missing packages automatically" });
    expect(sw).toBeDisabled();
    expect(screen.getByText("Your TeX installation manages its own packages.")).toBeInTheDocument();
    expect(screen.queryByText("Disk use")).toBeNull();
  });
});
