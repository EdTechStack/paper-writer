import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { toast } from "~/components/Toast";
import { clearMocks, mockCommands, type Handlers } from "~/ipc/mock";
import type { ExportOptions, ExportRecordDto, ProjectSummary } from "~/ipc/client";
import { resetSettingsStoreForTests } from "~/features/settings/store";
import { setProjectsForTests } from "~/shell/stores";
import { ExportSheetHost, openExportSheet } from "../ExportSheet";
import { ExportView } from "../ExportView";
import {
  freshRecordId,
  FRESH_MS,
  handleFinished,
  handleProgress,
  overviewEntry,
  resetExportStoreForTests,
  runningCount,
  setOverviewForTests,
  startExport,
} from "../store";
import { OVERVIEW } from "./fixtures";

const tick = () => new Promise((r) => setTimeout(r, 0));

const RECORD: ExportRecordDto = {
  id: "job-1",
  file_name: "Thesis_v24.pdf",
  path: "/tmp/Thesis_v24.pdf",
  preset_id: "submission",
  preset_name: "University submission",
  pages: 42,
  bytes: 2_400_000,
  version: "v24",
  created_at: "2026-11-10T12:00:00Z",
  exists: true,
};

const OPTS: ExportOptions = {
  preset_id: "submission",
  format: null,
  file_name: null,
  folder: null,
  embed_fonts: true,
  bookmarks: true,
  page_range: null,
  front_matter_numbering: null,
  link_color: null,
  include_drafts: false,
  save_milestone: false,
  milestone_name: null,
  diff_base: null,
};

let runs: Array<{ projectId: string; options: ExportOptions }> = [];
let opened: string[] = [];

function mocks(extra: Handlers = {}) {
  runs = [];
  opened = [];
  mockCommands({
    export_overview: () => OVERVIEW,
    export_run: (a) => {
      runs.push({ projectId: a.projectId as string, options: a.options as ExportOptions });
      return "job-1";
    },
    export_open: (a) => void opened.push(a.path as string),
    export_reveal: () => null,
    export_set_default_preset: () => null,
    ...extra,
  });
}

afterEach(() => {
  clearMocks();
  resetExportStoreForTests();
  resetSettingsStoreForTests();
  setProjectsForTests([], null);
  toast.list().forEach((t) => toast.dismiss(t.id));
  vi.useRealTimers();
});

describe("export toast flow", () => {
  it("tracks progress in one toast, then turns it into the 09B result", async () => {
    mocks();
    setOverviewForTests("p1", { ...OVERVIEW, last_exports: [] });
    const job = await startExport("p1", OPTS, "Thesis_v24.pdf");
    expect(job).toBe("job-1");
    expect(runningCount("p1")).toBe(1);
    const id = toast.list().at(-1)!.id;
    expect(toast.list().at(-1)!.title).toBe("Exporting…");

    handleProgress({ job_id: "job-1", project_id: "p1", phase: "compiling", done: 12, total: 42 });
    expect(toast.list().find((t) => t.id === id)!.title).toBe("Exporting… 12/42 pages");

    handleFinished({ job_id: "job-1", project_id: "p1", record: RECORD, error: null, summary: "PDF/A-2b validated · 42 pages" });
    const t = toast.list().find((x) => x.id === id)!;
    expect(t).toMatchObject({ title: "Exported Thesis_v24.pdf", meta: "PDF/A-2b validated · 42 pages", tone: "success", timestamp: "now" });
    expect(t.actions!.map((a) => a.label)).toEqual(["Show in Finder", "Open"]);
    expect(runningCount("p1")).toBe(0);
    // The new row shows up right away with the fresh tint.
    expect(overviewEntry("p1")!.data!.last_exports[0]!.id).toBe("job-1");
    expect(freshRecordId()).toBe("job-1");
  });

  it("buffers events that arrive before export_run resolves", async () => {
    let resolve!: (v: string) => void;
    mocks({ export_run: () => new Promise<string>((r) => (resolve = r)) });
    const started = startExport("p1", OPTS, "Thesis.pdf");
    await tick();
    handleFinished({ job_id: "job-1", project_id: "p1", record: RECORD, error: null, summary: null });
    resolve("job-1");
    await started;
    expect(toast.list().at(-1)!.title).toBe("Exported Thesis_v24.pdf");
    expect(toast.list().at(-1)!.meta).toBe("42 pages");
  });

  it("shows errors inline in the toast with Try again", async () => {
    mocks();
    await startExport("p1", OPTS, "Thesis.pdf");
    handleFinished({
      job_id: "job-1",
      project_id: "p1",
      record: null,
      error: { kind: "Engine", message: "PDF/A validation failed", detail: "transparency on page 3" },
      summary: null,
    });
    const t = toast.list().at(-1)!;
    expect(t).toMatchObject({ title: "Export failed", tone: "error", meta: "PDF/A validation failed · transparency on page 3", duration: null });
    t.actions![0]!.onClick();
    await tick();
    expect(runs).toHaveLength(2);
  });

  it("the fresh row settles after 10 s", async () => {
    vi.useFakeTimers();
    mocks();
    await startExport("p1", OPTS, "Thesis.pdf");
    handleFinished({ job_id: "job-1", project_id: "p1", record: RECORD, error: null, summary: null });
    expect(freshRecordId()).toBe("job-1");
    vi.advanceTimersByTime(FRESH_MS - 1);
    expect(freshRecordId()).toBe("job-1");
    vi.advanceTimersByTime(1);
    expect(freshRecordId()).toBeNull();
  });
});

describe("export sheet (06A)", () => {
  it("maps the controls onto export_run and closes immediately", async () => {
    mocks();
    render(() => <ExportSheetHost />);
    await openExportSheet("p1", { moreOptions: true });
    await tick();
    expect(screen.getByText("Export thesis")).toBeInTheDocument();
    expect(screen.getByText("42 pages · 2.4 MB · built from v24")).toBeInTheDocument();
    // PDF/A locks embedded fonts on.
    expect(screen.getByRole("switch", { name: /Embed all fonts/ })).toBeDisabled();

    // Rename (click the title), turn bookmarks off, pick a page range and screen links.
    fireEvent.click(screen.getByTitle("Rename"));
    const name = screen.getByLabelText("File name") as HTMLInputElement;
    name.value = "When to Retrieve";
    fireEvent.keyDown(name, { key: "Enter" });
    fireEvent.click(screen.getByRole("switch", { name: "PDF bookmarks from outline" }));
    fireEvent.input(screen.getByLabelText("Page range"), { target: { value: "1-5, 8" } });
    fireEvent.click(screen.getByRole("radio", { name: "Screen (blue)" }));

    fireEvent.click(screen.getByRole("button", { name: "Export" }));
    await waitFor(() => expect(runs).toHaveLength(1));
    expect(runs[0]).toEqual({
      projectId: "p1",
      options: {
        ...OPTS,
        format: "pdf-a",
        file_name: "When to Retrieve",
        bookmarks: false,
        page_range: "1-5, 8",
        front_matter_numbering: "roman",
        link_color: "screen",
      },
    });
    expect(toast.list().at(-1)!.meta).toBe("When to Retrieve.pdf");
  });

  it("renders Cancel as a shared secondary button", async () => {
    mocks();
    render(() => <ExportSheetHost />);
    await openExportSheet("p1", { moreOptions: true });
    await tick();
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(cancel.className).toMatch(/secondary/);
    expect(cancel.className).not.toMatch(/plain/);
  });

  it("puts the version in the file name only while Save as milestone is on", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, milestones_available: true }) });
    render(() => <ExportSheetHost />);
    await openExportSheet("p4");
    await tick();
    expect(screen.getByRole("button", { name: "Thesis_v25 .pdf" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Save as milestone" }));
    expect(screen.getByRole("button", { name: "Thesis .pdf" })).toBeInTheDocument();
  });

  it("blocks an invalid page range", async () => {
    mocks();
    render(() => <ExportSheetHost />);
    await openExportSheet("p2", { moreOptions: true });
    await tick();
    fireEvent.input(screen.getByLabelText("Page range"), { target: { value: "9-2" } });
    expect(screen.getByRole("alert")).toHaveTextContent("1-5");
    fireEvent.click(screen.getByRole("button", { name: "Export" }));
    await tick();
    expect(runs).toHaveLength(0);
  });
});

describe("export page (09A)", () => {
  it("renders the budget, presets and exports the selected preset", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, budget: { ...OVERVIEW.budget, pages: 86 }, last_exports: [RECORD] }) });
    render(() => <ExportView route={{ kind: "project", projectId: "p3", view: "export" }} />);
    await waitFor(() => expect(screen.getByText("86")).toBeInTheDocument());
    expect(screen.getByText("6 pages over the limit")).toBeInTheDocument();
    expect(screen.getByRole("meter").firstElementChild!.getAttribute("data-tone")).toBe("danger");
    expect(screen.getByText("Thesis.pdf", { selector: "b" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: /Source bundle/ }));
    expect(screen.getByRole("button", { name: "Export ZIP" })).toBeInTheDocument();
    expect(screen.getByText("Thesis-source.zip")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export ZIP" }));
    await waitFor(() => expect(runs).toHaveLength(1));
    expect(runs[0]!.options.preset_id).toBe("source");
  });

  it("shows built from, Save as milestone and the Supervisor review milestone dropdown", async () => {
    mocks({
      export_overview: () => ({
        ...OVERVIEW,
        built_from: "built from v24.3",
        milestones_available: true,
        next_version: "v25",
      }),
      history_list: () => ({
        entries: [
          { kind: "milestone", label: "v22" },
          { kind: "milestone", label: "v20" },
        ],
        next_cursor: null,
        latest_version: 24,
        versions_label: "24 versions",
      }),
    });
    render(() => <ExportView route={{ kind: "project", projectId: "p3", view: "export" }} />);
    expect(await screen.findByText(/built from v24\.3/)).toBeInTheDocument();
    expect(screen.getByText("Save as milestone")).toBeInTheDocument();
    expect(screen.getByText(/Becomes v25 with this PDF attached/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("radio", { name: /Supervisor review/ }));
    expect(screen.getByRole("button", { name: "Changes since v22" })).toBeInTheDocument();
    // The footer names the file that is written: with the number only as a milestone.
    expect(screen.getByText("Thesis-review.pdf")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("switch", { name: "Save as milestone" }));
    expect(screen.getByText("Thesis_v25-review.pdf")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Export PDF" }));

    await waitFor(() => expect(runs).toHaveLength(1));
    expect(runs[0]!.options).toMatchObject({
      preset_id: "review",
      save_milestone: true,
      diff_base: "v22",
    });
  });
});

describe("export for LaTeX", () => {
  const latexProject: ProjectSummary = {
    id: "p1",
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

  it("offers PDF, PDF/A and Source zip, and keeps Supervisor review", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, typst_version: "tex-2026" }) });
    setProjectsForTests([latexProject], null);
    render(() => <ExportSheetHost />);
    await openExportSheet("p1", { moreOptions: true });
    await tick();
    expect(screen.getByText("Export seminar paper")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Format PDF\/A-2b/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Format PDF\/A-2b/ }));
    expect(screen.getByRole("menuitemradio", { name: /PDF\/A-2b/ })).toBeInTheDocument();
    expect(screen.getByRole("menuitemradio", { name: /Source zip/ })).toBeInTheDocument();
    // The LaTeX footer names the compiler and TeX Live version, not Typst.
    expect(screen.getByText("Pinned compiler · pdfLaTeX · TeX Live 2026")).toBeInTheDocument();
  });

  it("disables PDF/A for XeLaTeX with the reason and a compiler link", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, pdfa_blocked: "PDF/A needs pdfLaTeX or LuaLaTeX" }) });
    setProjectsForTests([latexProject], null);
    render(() => <ExportSheetHost />);
    await openExportSheet("p1", { moreOptions: true });
    await tick();
    // The default submission preset asks for PDF/A: the sheet starts at PDF.
    expect(screen.getByRole("button", { name: /Format PDF for reading/ })).toBeInTheDocument();
    expect(screen.getByText(/PDF\/A needs pdfLaTeX or LuaLaTeX/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Change compiler…" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Format PDF for reading/ }));
    expect(await screen.findByRole("menuitemradio", { name: /PDF\/A-2b/ })).toHaveAttribute("aria-disabled", "true");
  });

  it("shows the Supervisor review preset on the Export page", async () => {
    mocks();
    setProjectsForTests([{ ...latexProject, id: "p3" }], null);
    render(() => <ExportView route={{ kind: "project", projectId: "p3", view: "export" }} />);
    await waitFor(() => expect(screen.getByRole("radiogroup", { name: "Export preset" })).toBeInTheDocument());
    expect(screen.getByText("Supervisor review")).toBeInTheDocument();
    expect(screen.getByText("University submission")).toBeInTheDocument();
    expect(screen.getByText("Source bundle")).toBeInTheDocument();
  });

  it("disables the University submission preset for XeLaTeX", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, pdfa_blocked: "PDF/A needs pdfLaTeX or LuaLaTeX" }) });
    setProjectsForTests([{ ...latexProject, id: "p3" }], null);
    render(() => <ExportView route={{ kind: "project", projectId: "p3", view: "export" }} />);
    await waitFor(() => expect(screen.getByRole("radiogroup", { name: "Export preset" })).toBeInTheDocument());
    const submission = screen.getByRole("radio", { name: /University submission/ });
    expect(submission).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByText("PDF/A needs pdfLaTeX or LuaLaTeX")).toBeInTheDocument();
    // Selection falls to the first exportable preset.
    expect(screen.getByRole("radio", { name: /Supervisor review/ })).toHaveAttribute("aria-checked", "true");
  });
});

describe("export sheet · inline failure (09S)", () => {  it("keeps the sheet open with one inline fix when the export cannot start", async () => {
    mocks({
      export_run: () => {
        throw { kind: "Io", message: "Your Mac is out of space", detail: null };
      },
    });
    render(() => <ExportSheetHost />);
    await openExportSheet("p1");
    await tick();
    fireEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Your Mac is out of space");
    expect(screen.getByRole("alert")).toHaveTextContent("Try again");
    expect(screen.getByText("Export thesis")).toBeInTheDocument();
  });
});

describe("export page · no exports yet (09S)", () => {
  it("keeps the budget and offers one Export PDF action", async () => {
    mocks({ export_overview: () => ({ ...OVERVIEW, last_exports: [] }) });
    render(() => <ExportView route={{ kind: "project", projectId: "p9", view: "export" }} />);
    expect(await screen.findByText("No exports yet")).toBeInTheDocument();
    expect(screen.getByText("Your exported PDFs show up here, each with the version it was built from.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Export PDF…" })).toBeInTheDocument();
    expect(screen.getByRole("meter")).toBeInTheDocument();
  });
});
