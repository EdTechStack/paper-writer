/**
 * Pure export logic (06A sheet, 09A/09B page, Settings › Export): page budget,
 * filename pattern preview, sheet state → `ExportOptions`, display strings.
 * Everything here is deterministic (takes `now` explicitly) and unit-tested.
 */
import type {
  ExportFormat,
  ExportOptions,
  ExportOverview,
  ExportPresetDto,
  ExportProgress,
  ExportRecordDto,
  PageBudget,
  ProjectKind,
} from "~/ipc/client";
import { t, tn } from "~/i18n";

// ── Page budget (09A header) ─────────────────────────────────────────────────

export type BudgetTone = "accent" | "warning" | "danger";

/** Bar color: accent, `#FF9F0A` above 90 % of the limit, red above 100 %. */
export function budgetTone(pages: number, limit: number | null | undefined): BudgetTone {
  if (!limit || limit <= 0) return "accent";
  const r = pages / limit;
  if (r > 1) return "danger";
  if (r > 0.9) return "warning";
  return "accent";
}

/** Filled share of the bar (0–1). */
export function budgetFill(pages: number, limit: number | null | undefined): number {
  if (!limit || limit <= 0) return 0;
  return Math.max(0, Math.min(1, pages / limit));
}

/** Localized count with a plural catalog key (`export.page`, …). */
const count = (n: number, key: "export.page" | "export.word" | "export.reference" | "export.chapter") =>
  tn(key, n, { count: n.toLocaleString("en-US") });

/** "38 pages to the limit" · "6 pages over the limit" · "Right at the limit" · `null` without a limit. */
export function budgetRemaining(pages: number, limit: number | null | undefined): { text: string; over: boolean } | null {
  if (!limit || limit <= 0) return null;
  const d = limit - pages;
  if (d === 0) return { text: t("export.atLimit"), over: false };
  return d > 0
    ? { text: t("export.toTheLimit", { count: count(d, "export.page") }), over: false }
    : { text: t("export.overTheLimit", { count: count(-d, "export.page") }), over: true };
}

/** "12,480 words · 64 references · 6 chapters". */
export function budgetMeta(b: PageBudget): string {
  return [count(b.words, "export.word"), count(b.references, "export.reference"), count(b.chapters, "export.chapter")].join(" · ");
}

// ── Formatting ───────────────────────────────────────────────────────────────

/** "2.4 MB", "640 KB", "12 bytes" (decimal units, like Finder). */
export function formatBytes(n: number | null | undefined): string {
  if (n == null) return "";
  if (n < 1000) return t("export.bytes", { count: n });
  if (n < 1_000_000) return `${Math.round(n / 1000)} KB`;
  if (n < 1_000_000_000) return `${(n / 1_000_000).toFixed(1)} MB`;
  return `${(n / 1_000_000_000).toFixed(1)} GB`;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "4 Nov" (adds the year when it differs from `now`). */
export function shortDate(iso: string, now: Date): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const base = `${d.getDate()} ${MONTHS[d.getMonth()]}`;
  return d.getFullYear() === now.getFullYear() ? base : `${base} ${d.getFullYear()}`;
}

/** "… changes since {base} marked." with the milestone the user picked (09A). */
export function presetDescription(description: string, base: string | null): string {
  return description.replace("{base}", base ?? "the last milestone");
}

export function formatExt(format: ExportFormat): ".pdf" | ".zip" {
  return format === "zip" ? ".zip" : ".pdf";
}

/** Format select (06A): bold value + muted hint. LaTeX copy mentions .tex files. */
export function formatLabel(format: ExportFormat, latex = false): { value: string; hint: string } {
  switch (format) {
    case "pdf":
      return { value: "PDF", hint: t("export.formatHintPdf") };
    case "pdf-a":
      return { value: "PDF/A-2b", hint: latex ? t("export.formatHintPdfALatex") : t("export.formatHintPdfA") };
    case "zip":
      return {
        value: latex ? t("export.sourceZip") : t("export.sourceBundle"),
        hint: latex ? t("export.zipHintLatex") : t("export.zipHint"),
      };
  }
}

/** Every engine supports the same three formats (LaTeX since Issue 6b). */
export function formatsFor(): ExportFormat[] {
  return ["pdf", "pdf-a", "zip"];
}

/** Every project offers its presets; LaTeX’s Supervisor review works since Issue 6b. */
export function presetsFor(presets: readonly ExportPresetDto[]): ExportPresetDto[] {
  return [...presets];
}

/** Why a format is unavailable (`PDF/A` on XeLaTeX), else `null`. */
export function formatBlocked(format: ExportFormat, pdfaBlocked: string | null | undefined): string | null {
  return format === "pdf-a" ? (pdfaBlocked ?? null) : null;
}

/** Sheet eyebrow: "Export seminar paper" / "Export thesis". */
export function exportEyebrow(kind: ProjectKind | undefined): string {
  if (kind === "seminar-report") return t("export.eyebrowReport");
  if (kind === "paper") return t("export.eyebrowPaper");
  if (kind === "expose") return t("export.eyebrowExpose");
  return t("export.thesis");
}

/** "TeX Live 2026" from the pinned engine version ("tex-2026"). */
export function texLiveVersion(version: string): string {
  return version === "system" ? t("export.texSystem") : `TeX Live ${version.replace(/^tex-/, "")}`;
}

/** "Supervisor review · 38 pages · 2.1 MB" (Last exports row). */
export function recordMeta(r: ExportRecordDto): string {
  const parts = [r.preset_name];
  if (r.pages != null && !r.file_name.endsWith(".zip")) parts.push(count(r.pages, "export.page"));
  parts.push(formatBytes(r.bytes));
  return parts.join(" · ");
}

/** Toolbar subtitle (09A): "Last export 4 Nov · v22 “Supervisor review”". */
export function lastExportSubtitle(records: readonly ExportRecordDto[], now: Date, freshId: string | null): string {
  const r = records[0];
  if (!r) return t("export.noExports");
  const when = r.id === freshId ? t("export.justNow") : shortDate(r.created_at, now);
  const what = r.version ? `${r.version} “${r.preset_name}”` : `“${r.preset_name}”`;
  return t("export.lastExport", { when, what });
}

// ── Filename pattern (Settings › Export) ─────────────────────────────────────

export type PatternContext = {
  /** Document kind word: "Thesis", "Expose", "Paper", "Report". */
  short: string;
  /** 24 (Issue 4); `null` without versions. */
  version: number | null;
  /** Preset id ("review"); `null` for the default preset. */
  preset: string | null;
  now: Date;
};

/** `{short}` per project kind (mirrors `services::export::short_name`). */
export function shortName(kind: ProjectKind | undefined): string {
  switch (kind) {
    case "expose":
      return "Expose";
    case "paper":
      return "Paper";
    case "seminar-report":
      return "Report";
    default:
      return "Thesis";
  }
}

/** Unsafe file-name characters become "-". */
export function slugPart(s: string): string {
  return s.trim().replace(/[/\\:]/g, "-");
}

const pad = (n: number) => String(n).padStart(2, "0");

/** "2026-11-05" (local calendar day). */
export function isoDay(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/**
 * Expand `{short}`, `{version}`, `{-preset}`, `{preset}`, `{date}` exactly like
 * `services::export::file_stem`: without a version the `v{version}` part and
 * its separator are dropped; the result is never empty.
 */
export function expandPattern(pattern: string, ctx: PatternContext): string {
  let s = pattern;
  if (ctx.version != null) s = s.split("{version}").join(String(ctx.version));
  else for (const sep of ["_v{version}", "-v{version}", " v{version}", ".v{version}", "v{version}", "{version}"]) s = s.split(sep).join("");
  s = s
    .split("{short}")
    .join(ctx.short)
    .split("{-preset}")
    .join(ctx.preset ? `-${ctx.preset}` : "")
    .split("{preset}")
    .join(ctx.preset ?? "")
    .split("{date}")
    .join(isoDay(ctx.now));
  // eslint-disable-next-line no-control-regex
  s = s.replace(/[/:\\\u0000-\u001f\u007f]/g, "-");
  s = s.trim().replace(/^[.\-_]+|[.\-_]+$/g, "");
  return s || ctx.short;
}

/** Unknown `{tokens}` in a pattern (shown as an inline error). */
export function unknownTokens(pattern: string): string[] {
  const known = new Set(["{short}", "{version}", "{-preset}", "{preset}", "{date}"]);
  return [...pattern.matchAll(/\{[^}]*\}/g)].map((m) => m[0]).filter((t) => !known.has(t));
}

// ── Presets ──────────────────────────────────────────────────────────────────

/** The preset ⌘⇧E uses: the project's default, else Settings › Export, else the first. */
export function pickPreset(
  presets: readonly ExportPresetDto[],
  settingsDefault: string | null | undefined,
): ExportPresetDto | undefined {
  return presets.find((p) => p.is_default) ?? presets.find((p) => p.id === settingsDefault) ?? presets[0];
}

export const DEFAULT_PATTERN = "{short}_v{version}{-preset}";

/**
 * The pattern's name for an export: only one that saves a milestone carries the version number.
 */
export function defaultStem(o: Pick<ExportOverview, "file_stem" | "milestone_file_stem">, milestone: boolean): string {
  return milestone ? o.milestone_file_stem : o.file_stem;
}

/**
 * File name a preset would produce (09A footer "Saves Thesis.pdf").
 * `stem` (`defaultStem`) is the default preset's name; for other presets the
 * `{-preset}` token adds "-<id>" (exact when the pattern ends with it, as the
 * default pattern does; otherwise the backend's name may differ slightly).
 */
export function presetFileName(stem: string, preset: ExportPresetDto, pattern: string): string {
  const ext = formatExt(preset.format);
  if (preset.is_default || !pattern.trimEnd().endsWith("{-preset}")) return `${stem}${ext}`;
  return `${stem}-${slugPart(preset.id)}${ext}`;
}

/** "Export PDF" / "Export ZIP". */
export function exportLabel(format: ExportFormat | undefined): string {
  return format === "zip" ? t("export.exportZip") : t("export.exportPdf");
}

export type PresetExportExtras = {
  /** 09A "changes since v22": the milestone the review marks against. */
  diffBase?: string | null;
  saveMilestone?: boolean;
  milestoneName?: string | null;
};

/** Options for a plain preset export (09A "Export PDF"). */
export function presetOptions(preset: ExportPresetDto, extras: PresetExportExtras = {}): ExportOptions {
  return {
    preset_id: preset.id,
    format: null,
    file_name: null,
    folder: null,
    embed_fonts: true,
    bookmarks: true,
    page_range: null,
    front_matter_numbering: null,
    link_color: null,
    include_drafts: false,
    save_milestone: extras.saveMilestone ?? false,
    milestone_name: extras.milestoneName ?? null,
    diff_base: extras.diffBase ?? null,
  };
}

// ── Export sheet (06A) ───────────────────────────────────────────────────────

export type FrontNumbering = "roman" | "arabic";
export type LinkColor = "print" | "screen";

export type SheetState = {
  presetId: string;
  format: ExportFormat;
  /** Title field without extension. */
  fileName: string;
  /** Pattern default (`defaultStem()`). */
  defaultStem: string;
  /** `null` = settings/default folder. */
  folder: string | null;
  embedFonts: boolean;
  bookmarks: boolean;
  saveMilestone: boolean;
  milestoneName: string | null;
  /** "" = all pages. */
  pageRange: string;
  frontNumbering: FrontNumbering;
  linkColor: LinkColor;
  includeDrafts: boolean;
};

/** Initial sheet state from the overview (preset format, pattern file name). */
export function initialSheetState(
  o: ExportOverview,
  preset: ExportPresetDto | undefined,
): SheetState {
  const blocked = preset?.format === "pdf-a" && o.pdfa_blocked;
  const stem = defaultStem(o, o.milestones_available);
  return {
    presetId: preset?.id ?? "",
    format: blocked ? "pdf" : (preset?.format ?? "pdf"),
    fileName: stem,
    defaultStem: stem,
    folder: null,
    embedFonts: true,
    bookmarks: true,
    saveMilestone: o.milestones_available,
    milestoneName: preset?.name ?? null,
    pageRange: "",
    frontNumbering: "roman",
    linkColor: "print",
    includeDrafts: false,
  };
}

/** PDF/A requires embedded fonts: the toggle is forced on (and disabled). */
export function embedFontsLocked(format: ExportFormat): boolean {
  return format === "pdf-a";
}

/** Strip a typed extension and surrounding whitespace ("Thesis.pdf " → "Thesis"). */
export function cleanFileName(name: string): string {
  return name.trim().replace(/\.(pdf|zip)$/i, "").trim();
}

/** Validate "1-5, 8" style page ranges (1-based); returns an error message or null. */
export function pageRangeError(range: string): string | null {
  const text = range.trim();
  if (!text || /^all$/i.test(text)) return null;
  for (const part of text.split(",")) {
    // "1-5", "8", "12-" (open end), 1-based.
    const m = /^\s*(\d+)\s*(?:([-–])\s*(\d+)?\s*)?$/.exec(part);
    if (!m) return t("export.rangeError");
    const a = Number(m[1]);
    const b = m[3] ? Number(m[3]) : a;
    if (a < 1 || b < a) return t("export.rangeError");
  }
  return null;
}

/** Map the sheet's controls onto the IPC `ExportOptions`. */
export function toExportOptions(st: SheetState, milestonesAvailable: boolean): ExportOptions {
  const zip = st.format === "zip";
  const name = cleanFileName(st.fileName);
  const range = st.pageRange.trim();
  const milestone = milestonesAvailable && st.saveMilestone;
  return {
    preset_id: st.presetId,
    format: st.format,
    file_name: name && name !== st.defaultStem ? name : null,
    folder: st.folder,
    embed_fonts: zip ? false : embedFontsLocked(st.format) || st.embedFonts,
    bookmarks: zip ? false : st.bookmarks,
    page_range: zip || !range || /^all$/i.test(range) ? null : range,
    front_matter_numbering: zip ? null : st.frontNumbering,
    link_color: zip ? null : st.linkColor,
    include_drafts: st.includeDrafts,
    save_milestone: milestone,
    milestone_name: milestone ? st.milestoneName : null,
    diff_base: null,
  };
}

/** Collapsed "More options" summary: "Pages: all, front matter in roman · Links: print". */
export function moreOptionsSummary(st: SheetState, latex = false): string {
  if (st.format === "zip") return st.includeDrafts ? t("export.more.zipDrafts") : t("export.more.zipNoDrafts");
  const range = st.pageRange.trim();
  const pages = !range || /^all$/i.test(range) ? t("export.more.allPages") : range;
  const parts = [
    latex ? t("export.more.pagesShort", { pages }) : t("export.more.pages", { pages, numbering: st.frontNumbering }),
    t("export.more.links", { links: st.linkColor }),
  ];
  if (st.includeDrafts) parts.push(t("export.more.drafts"));
  return parts.join(" · ");
}

/** "47 pages · 2.4 MB · built from v24". */
export function sheetMeta(o: ExportOverview, format: ExportFormat): string {
  const parts: string[] = [];
  if (format !== "zip") parts.push(count(o.budget.pages, "export.page"));
  if (o.estimated_bytes != null && format !== "zip") parts.push(formatBytes(o.estimated_bytes));
  parts.push(o.built_from);
  return parts.join(" · ");
}

// ── Progress toast ───────────────────────────────────────────────────────────

/** Toast title while an export runs: "Exporting… 12/42 pages". */
export function progressTitle(p: ExportProgress | null): string {
  if (!p || p.total === 0) return t("export.progressStarting");
  switch (p.phase) {
    case "compiling":
      return p.done > 0
        ? t("export.progressCompiling", { done: p.done, total: p.total })
        : t("export.progressCompilingTotal", { total: p.total });
    case "writing":
      return t("export.progressWriting");
    case "validating":
      return t("export.progressValidating");
    case "zipping":
      return t("export.progressZipping", { done: p.done, total: p.total });
    default:
      return t("export.progressDefault", { done: p.done, total: p.total });
  }
}
