import type { ExportPresetDto, ExportRecordDto } from "~/ipc/client";
import { OVERVIEW } from "./fixtures";
import {
  budgetFill,
  budgetMeta,
  budgetRemaining,
  budgetTone,
  expandPattern,
  exportEyebrow,
  formatsFor,
  initialSheetState,
  lastExportSubtitle,
  moreOptionsSummary,
  pageRangeError,
  pickPreset,
  presetDescription,
  defaultStem,
  presetFileName,
  presetsFor,
  progressTitle,
  recordMeta,
  sheetMeta,
  texLiveVersion,
  toExportOptions,
  unknownTokens,
  type SheetState,
} from "../model";
import { patternPreview } from "~/features/settings/panes/Export";

describe("page budget", () => {
  it("turns orange above 90 % and red above 100 % of the limit", () => {
    expect(budgetTone(42, 80)).toBe("accent");
    expect(budgetTone(72, 80)).toBe("accent"); // exactly 90 %
    expect(budgetTone(73, 80)).toBe("warning");
    expect(budgetTone(80, 80)).toBe("warning"); // exactly 100 %
    expect(budgetTone(81, 80)).toBe("danger");
    expect(budgetTone(500, null)).toBe("accent");
  });
  it("fills and words the remainder", () => {
    expect(budgetFill(42, 80)).toBeCloseTo(0.525);
    expect(budgetFill(120, 80)).toBe(1);
    expect(budgetRemaining(42, 80)).toEqual({ text: "38 pages to the limit", over: false });
    expect(budgetRemaining(86, 80)).toEqual({ text: "6 pages over the limit", over: true });
    expect(budgetRemaining(79, 80)?.text).toBe("1 page to the limit");
    expect(budgetRemaining(80, 80)?.text).toBe("Right at the limit");
    expect(budgetRemaining(10, null)).toBeNull();
    expect(budgetMeta(OVERVIEW.budget)).toBe("12,480 words · 64 references · 6 chapters");
  });
});

describe("filename pattern", () => {
  const at = new Date(2026, 10, 5);
  it("mirrors services::export::file_stem", () => {
    const p = "{short}_v{version}{-preset}";
    expect(expandPattern(p, { short: "Thesis", version: 24, preset: null, now: at })).toBe("Thesis_v24");
    expect(expandPattern(p, { short: "Thesis", version: 22, preset: "review", now: at })).toBe("Thesis_v22-review");
    expect(expandPattern(p, { short: "Thesis", version: null, preset: null, now: at })).toBe("Thesis");
    expect(expandPattern(p, { short: "Thesis", version: null, preset: "source", now: at })).toBe("Thesis-source");
    expect(expandPattern("{short} {date}", { short: "Paper", version: null, preset: null, now: at })).toBe("Paper 2026-11-05");
    expect(expandPattern("a/b:{short}", { short: "Thesis", version: null, preset: null, now: at })).toBe("a-b-Thesis");
    expect(expandPattern("{version}", { short: "Thesis", version: null, preset: null, now: at })).toBe("Thesis");
  });
  it("previews the resulting names live and flags unknown tokens", () => {
    expect(patternPreview("{short}_v{version}{-preset}", "Thesis", at)).toBe("Thesis.pdf · Supervisor review: Thesis-review.pdf");
    expect(patternPreview("{short}_{date}", "Expose", at)).toBe("Expose_2026-11-05.pdf");
    expect(unknownTokens("{short}_{title}{-preset}")).toEqual(["{title}"]);
    expect(unknownTokens("{short}_v{version}{-preset}")).toEqual([]);
  });
  it("names a preset's file for the 09A footer", () => {
    const [sub, review, source] = OVERVIEW.presets as [ExportPresetDto, ExportPresetDto, ExportPresetDto];
    const p = "{short}_v{version}{-preset}";
    expect(presetFileName(defaultStem(OVERVIEW, false), sub, p)).toBe("Thesis.pdf");
    expect(presetFileName(defaultStem(OVERVIEW, true), review, p)).toBe("Thesis_v25-review.pdf");
    expect(presetFileName(defaultStem(OVERVIEW, false), source, p)).toBe("Thesis-source.zip");
    expect(presetFileName("Thesis", review, "{short}")).toBe("Thesis.pdf");
  });
});

describe("export sheet → ExportOptions", () => {
  const base = (): SheetState => initialSheetState(OVERVIEW, pickPreset(OVERVIEW.presets, null));

  it("starts from the default preset and the pattern name", () => {
    const st = base();
    expect(st).toMatchObject({ presetId: "submission", format: "pdf-a", fileName: "Thesis", frontNumbering: "roman", linkColor: "print" });
    expect(toExportOptions(st, false)).toEqual({
      preset_id: "submission",
      format: "pdf-a",
      file_name: null,
      folder: null,
      embed_fonts: true,
      bookmarks: true,
      page_range: null,
      front_matter_numbering: "roman",
      link_color: "print",
      include_drafts: false,
      save_milestone: false,
      milestone_name: null,
      diff_base: null,
    });
  });
  it("forces embedded fonts for PDF/A but not for PDF", () => {
    expect(toExportOptions({ ...base(), embedFonts: false }, false).embed_fonts).toBe(true);
    expect(toExportOptions({ ...base(), format: "pdf", embedFonts: false }, false).embed_fonts).toBe(false);
  });
  it("maps rename, range, numbering, links, drafts and milestone", () => {
    const st: SheetState = {
      ...base(),
      format: "pdf",
      fileName: " When to Retrieve.pdf ",
      folder: "/tmp/out",
      bookmarks: false,
      pageRange: " 1-5, 8 ",
      frontNumbering: "arabic",
      linkColor: "screen",
      includeDrafts: true,
      saveMilestone: true,
    };
    expect(toExportOptions(st, true)).toMatchObject({
      format: "pdf",
      file_name: "When to Retrieve",
      folder: "/tmp/out",
      bookmarks: false,
      page_range: "1-5, 8",
      front_matter_numbering: "arabic",
      link_color: "screen",
      include_drafts: true,
      save_milestone: true,
      milestone_name: "University submission",
    });
    // Without the Issue 4 capability the milestone is never requested.
    expect(toExportOptions(st, false)).toMatchObject({ save_milestone: false, milestone_name: null });
  });
  it("drops PDF-only options for the source bundle", () => {
    const o = toExportOptions({ ...base(), format: "zip", pageRange: "1-3" }, false);
    expect(o).toMatchObject({ format: "zip", page_range: null, front_matter_numbering: null, link_color: null, embed_fonts: false, bookmarks: false });
  });
  it("validates page ranges and summarizes More options", () => {
    expect(pageRangeError("")).toBeNull();
    expect(pageRangeError("1-5, 8, 12-")).toBeNull();
    expect(pageRangeError("5-2")).toMatch(/1-5/);
    expect(pageRangeError("x")).toMatch(/1-5/);
    expect(moreOptionsSummary(base())).toBe("Pages: all, front matter in roman · Links: print");
    expect(sheetMeta(OVERVIEW, "pdf-a")).toBe("42 pages · 2.4 MB · built from v24");
  });
});

describe("display strings", () => {
  const rec = (r: Partial<ExportRecordDto>): ExportRecordDto => ({
    id: "a",
    file_name: "Thesis_v22_review.pdf",
    path: "/x/Thesis_v22_review.pdf",
    preset_id: "review",
    preset_name: "Supervisor review",
    pages: 38,
    bytes: 2_100_000,
    version: "v22",
    created_at: "2026-11-04T10:00:00Z",
    exists: true,
    ...r,
  });
  it("formats rows, the toolbar subtitle and progress", () => {
    const now = new Date("2026-11-10T12:00:00Z");
    expect(recordMeta(rec({}))).toBe("Supervisor review · 38 pages · 2.1 MB");
    expect(recordMeta(rec({ file_name: "thesis-source-v18.zip", preset_name: "Source bundle", bytes: 6_800_000 }))).toBe("Source bundle · 6.8 MB");
    expect(lastExportSubtitle([rec({})], now, null)).toBe("Last export 4 Nov · v22 “Supervisor review”");
    expect(lastExportSubtitle([rec({ version: null })], now, "a")).toBe("Last export just now · “Supervisor review”");
    expect(progressTitle({ job_id: "j", project_id: "p", phase: "compiling", done: 12, total: 42 })).toBe("Exporting… 12/42 pages");
    expect(progressTitle({ job_id: "j", project_id: "p", phase: "validating", done: 0, total: 1 })).toBe("Validating PDF/A…");
  });
});

describe("LaTeX export visibility", () => {
  it("offers the same three formats for every engine", () => {
    expect(formatsFor()).toEqual(["pdf", "pdf-a", "zip"]);
  });

  it("keeps every preset (Supervisor review included)", () => {
    expect(presetsFor(OVERVIEW.presets).map((p) => p.id)).toEqual(["submission", "review", "source"]);
    expect(presetsFor(OVERVIEW.presets)).toEqual(OVERVIEW.presets);
  });

  it("falls back from PDF/A when XeLaTeX blocks it", () => {
    const blocked = { ...OVERVIEW, pdfa_blocked: "PDF/A needs pdfLaTeX or LuaLaTeX" };
    const st = initialSheetState(blocked, OVERVIEW.presets[0]);
    expect(st.format).toBe("pdf");
    expect(initialSheetState(OVERVIEW, OVERVIEW.presets[0]).format).toBe("pdf-a");
  });

  it("names the TeX Live version", () => {
    expect(texLiveVersion("tex-2026")).toBe("TeX Live 2026");
    expect(exportEyebrow("seminar-report")).toBe("Export seminar paper");
  });
});

describe("presetDescription (09A)", () => {
  it("follows the milestone picked in the dropdown", () => {
    expect(presetDescription("Line numbers, wide margins and changes since {base} marked.", "v22")).toBe(
      "Line numbers, wide margins and changes since v22 marked.",
    );
    expect(presetDescription("Written for submission, in the template’s fonts.", "v22")).toBe(
      "Written for submission, in the template’s fonts.",
    );
    expect(presetDescription("changes since {base}", null)).toBe("changes since the last milestone");
  });
});
