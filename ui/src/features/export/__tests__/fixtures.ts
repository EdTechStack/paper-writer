import type { ExportOverview, ExportPresetDto } from "~/ipc/client";

export const preset = (p: Partial<ExportPresetDto>): ExportPresetDto => ({
  id: "submission",
  name: "University submission",
  description: "",
  format: "pdf-a",
  tag: "PDF/A-2b",
  is_default: false,
  diff_against: null,
  ...p,
});

export const OVERVIEW: ExportOverview = {
  title: "When to Retrieve",
  file_stem: "Thesis",
  milestone_file_stem: "Thesis_v25",
  presets: [
    preset({ id: "submission", is_default: true }),
    preset({ id: "review", name: "Supervisor review", format: "pdf", tag: "PDF · diff v22", diff_against: "last-milestone" }),
    preset({ id: "source", name: "Source bundle", format: "zip", tag: ".zip" }),
  ],
  last_exports: [],
  budget: { pages: 42, limit: 80, words: 12480, references: 64, chapters: 6 },
  folder: "/tmp/lena/Thesis/Exports",
  folder_display: "~/Thesis/Exports",
  typst_version: "0.15.1",
  compiler_sha: "8f2c·91ab",
  built_from: "built from v24",
  estimated_bytes: 2_400_000,
  milestones_available: false,
  next_version: "v25",
  pdfa_blocked: null,
  latex_compiler: null,
};

