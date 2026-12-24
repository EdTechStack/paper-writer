import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AdoptDetection, AdoptParams, ProjectSummary } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture, project as projectFixture } from "~/features/projects/__tests__/fixtures";
import { importFolderAt, openProject } from "~/features/projects/actions";
import { AdoptSheetHost } from "../AdoptSheet";
import { OverleafSheetHost } from "../OverleafSheet";
import { openAdoptSheet, openOverleafSheet, closeAdoptSheet, closeOverleafSheet } from "../request";

const dialog = vi.hoisted(() => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: dialog.open }));

function detection(over: Partial<AdoptDetection> = {}): AdoptDetection {
  return {
    path: "/tmp/lena/Documents/Uni/ma-thesis",
    path_display: "~/Documents/Uni/ma-thesis",
    registered: null,
    title: "Retrieval for Long Documents",
    kind: "masters-thesis",
    main_candidates: ["thesis.tex"],
    main: "thesis.tex",
    compiler: "pdflatex",
    compiler_reason: "magic-comment",
    bibliography: "biber",
    chapters: ["ch1.tex", "ch2.tex", "ch3.tex", "ch4.tex"],
    bib_files: ["refs.bib"],
    bib_entries: 86,
    ...over,
  };
}

function summary(over: Partial<ProjectSummary> = {}): ProjectSummary {
  return projectFixture({ id: "adopted", engine: "latex", read_only: false, path: detection().path, ...over });
}

function mount() {
  return render(() => (
    <>
      <AdoptSheetHost />
      <OverleafSheetHost />
    </>
  ));
}

describe("6b one flow into the Set up sheet", () => {
  let calls: Record<string, unknown[]>;
  let applied: AdoptParams | null;
  let detectResult: AdoptDetection | null;

  beforeEach(() => {
    calls = {};
    applied = null;
    detectResult = null;
    setBootstrapForTests(bootstrapFixture());
    router.reset({ kind: "home", filter: "all" });
    dialog.open.mockReset();
    mockCommands({
      adopt_detect: (a) => {
        (calls.adopt_detect ??= []).push(a.path);
        return detectResult;
      },
      adopt_apply: (a) => {
        applied = a.params as AdoptParams;
        return summary();
      },
      projects_list: () => ({ projects: [summary()], counts: { all: 1, theses: 1, papers_reports: 0, archive: 0 } }),
      projects_import_folder: (a) => {
        (calls.projects_import_folder ??= []).push(a.path);
        return summary({ id: "imported" });
      },
      projects_open: () => null,
      overleaf_import_zip: (a) => {
        (calls.overleaf_import_zip ??= []).push(a.path);
        return detection();
      },
      overleaf_discard: (a) => {
        (calls.overleaf_discard ??= []).push(a.path);
        return null;
      },
      overleaf_token_saved: () => false,
      overleaf_token_state: () => "none",
    });
  });

  afterEach(() => {
    clearMocks();
    closeAdoptSheet();
    closeOverleafSheet();
    router.reset({ kind: "home", filter: "all" });
  });

  it("opens a read-only project in the Set up sheet instead of the editor", async () => {
    detectResult = detection();
    mount();
    openProject(projectFixture({ id: "old", path: detection().path, engine: "latex", read_only: true }));
    expect(await screen.findByText("Set up LaTeX project")).toBeInTheDocument();
    expect(calls.adopt_detect).toEqual([detection().path]);
    expect(screen.getByDisplayValue("Retrieval for Long Documents")).toBeInTheDocument();
    expect(router.current()).toEqual({ kind: "home", filter: "all" });
  });

  it("applies the sheet's choices and opens the project", async () => {
    detectResult = detection({ main_candidates: ["thesis.tex", "expose.tex"], main: "expose.tex" });
    mount();
    openProject(projectFixture({ id: "old", path: detection().path, engine: "latex", read_only: true }));
    fireEvent.click(await screen.findByRole("button", { name: "Set Up" }));
    await waitFor(() => expect(applied).not.toBeNull());
    expect(applied).toEqual({
      path: detection().path,
      title: "Retrieval for Long Documents",
      kind: "masters-thesis",
      main: "expose.tex",
      compiler: "pdflatex",
      bibliography: "biber",
    });
    await waitFor(() => expect(router.current()).toMatchObject({ kind: "project", projectId: "adopted" }));
  });

  it("shows the no-main state and disables Set Up", async () => {
    mount();
    openAdoptSheet({ detection: detection(), discardPath: null, noMain: true });
    expect(await screen.findByText("No file with \\documentclass found in this folder.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set Up" })).toBeDisabled();
  });

  it("imports a plain folder when adoption does not detect LaTeX", async () => {
    detectResult = null;
    dialog.open.mockResolvedValue("/tmp/lena/TypstThesis");
    mount();
    const r = await importFolderAt("/tmp/lena/TypstThesis");
    expect(r.kind).toBe("done");
    expect(calls.projects_import_folder).toEqual(["/tmp/lena/TypstThesis"]);
  });

  it("opens the Set up sheet when the picked folder is LaTeX", async () => {
    detectResult = detection({ path: "/tmp/lena/Paper", path_display: "~/Paper" });
    dialog.open.mockResolvedValue("/tmp/lena/Paper");
    mount();
    const r = await importFolderAt("/tmp/lena/Paper");
    expect(r.kind).toBe("adopt");
    expect(await screen.findByText("Set up LaTeX project")).toBeInTheDocument();
    expect(calls.projects_import_folder).toBeUndefined();
  });

  it("imports a zip and follows with the Set up sheet", async () => {
    dialog.open.mockResolvedValue("/tmp/lena/Downloads/paper.zip");
    mount();
    openOverleafSheet();
    expect(await screen.findByText("Import from Overleaf")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Drop your Overleaf zip here or choose a file" }));
    await waitFor(() => expect(calls.overleaf_import_zip).toEqual(["/tmp/lena/Downloads/paper.zip"]));
    expect(await screen.findByText("Set up LaTeX project")).toBeInTheDocument();
  });

  it("discards an Overleaf copy when the Set up sheet is cancelled", async () => {
    mount();
    openAdoptSheet({ detection: detection(), discardPath: "/tmp/lena/Thesis/overleaf-copy" });
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(calls.overleaf_discard).toEqual(["/tmp/lena/Thesis/overleaf-copy"]));
  });

  it("Escape while Set Up runs does not discard the folder being written", async () => {
    let finish!: (v: ProjectSummary) => void;
    mockCommands({
      adopt_apply: () => new Promise<ProjectSummary>((resolve) => (finish = resolve)),
      overleaf_discard: (a) => {
        (calls.overleaf_discard ??= []).push(a.path);
        return null;
      },
      projects_list: () => ({ projects: [summary()], counts: { all: 1, theses: 1, papers_reports: 0, archive: 0 } }),
      projects_open: () => null,
    });
    mount();
    openAdoptSheet({ detection: detection(), discardPath: "/tmp/lena/Thesis/overleaf-copy" });
    fireEvent.click(await screen.findByRole("button", { name: "Set Up" }));
    fireEvent.keyDown(document, { key: "Escape" });
    await Promise.resolve();
    expect(calls.overleaf_discard).toBeUndefined();
    finish(summary());
    await waitFor(() => expect(router.current()).toMatchObject({ kind: "project", projectId: "adopted" }));
    expect(calls.overleaf_discard).toBeUndefined();
  });

  it("leaves a user's own folder alone when cancelled", async () => {
    mount();
    openAdoptSheet({ detection: detection(), discardPath: null });
    fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(calls.overleaf_discard).toBeUndefined();
  });
});
