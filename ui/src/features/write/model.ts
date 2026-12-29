/**
 * Pure state logic of the Manuscript view (unit-tested): the open file and its
 * Back/Forward history, document bar breadcrumb, split ratio, persisted UI
 * state, status bar, sidebar outline mapping. Issue 2b: no tabs; the editor
 * shows one file at a time.
 */
import type { OutlineChapter, OutlinePart } from "~/components/SidebarItem";
import type {
  ChapterDto,
  CompileEvent,
  DiagnosticDto,
  EngineState,
  OutlineDto,
  OutlinePartDto,
  PackageProgressEvent,
  ProjectFile,
} from "~/ipc/client";
import { rubberband } from "~/design/motion";
import { t, tn } from "~/i18n";
import type { ViewMemo } from "./TypstEditor";
import { warningSummary } from "./intel/diagnostics/summary";

// ── File history (‹ › in the document bar, ⌘← / ⌘→, ⌃⌘← / ⌃⌘→) ─────────────

/** Recently opened files, oldest first; `index` points at the open file (-1 = none). */
export type FileHistory = { entries: string[]; index: number };

export const HISTORY_LIMIT = 50;

export const emptyHistory = (): FileHistory => ({ entries: [], index: -1 });

export function historyCurrent(h: FileHistory): string | null {
  return h.entries[h.index] ?? null;
}

/** Opening a file: drops the forward entries (like a browser) unless it is already the current one. */
export function historyVisit(h: FileHistory, path: string): FileHistory {
  if (historyCurrent(h) === path) return h;
  const entries = [...h.entries.slice(0, h.index + 1), path];
  const over = Math.max(0, entries.length - HISTORY_LIMIT);
  return { entries: entries.slice(over), index: entries.length - 1 - over };
}

export const canGoBack = (h: FileHistory) => h.index > 0;
export const canGoForward = (h: FileHistory) => h.index >= 0 && h.index < h.entries.length - 1;

/** Step back (−1) or forward (+1); unchanged at either end. */
export function historyStep(h: FileHistory, dir: 1 | -1): FileHistory {
  const index = h.index + dir;
  if (index < 0 || index >= h.entries.length) return h;
  return { ...h, index };
}

/** Drop files that no longer exist (and the duplicates that leaves next to each other). */
export function historyPrune(h: FileHistory, exists: (path: string) => boolean): FileHistory {
  const entries: string[] = [];
  let index = -1;
  h.entries.forEach((p, i) => {
    if (exists(p) && entries[entries.length - 1] !== p) entries.push(p);
    if (i <= h.index && entries.length) index = entries.length - 1;
  });
  return { entries, index: entries.length ? Math.max(0, index) : -1 };
}

/** A file was renamed/moved (Folder pane): keep its history entries. */
export function historyRename(h: FileHistory, from: string, to: string): FileHistory {
  return { ...h, entries: h.entries.map((p) => (p === from ? to : p)) };
}

// ── What the editor area shows ──────────────────────────────────────────────

/** Extensions that open in the text editor; everything else goes to the file viewer (§B4). */
export const TEXT_EXTENSIONS: readonly string[] = [
  "typ",
  "tex",
  "sty",
  "cls",
  "bst",
  "bib",
  "toml",
  "txt",
  "md",
  "csv",
  "yml",
  "yaml",
];

export function extensionOf(path: string): string {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

export const isTextFile = (path: string) => TEXT_EXTENSIONS.includes(extensionOf(path));
export const isTypFile = (path: string | null | undefined) => !!path && extensionOf(path) === "typ";
export const isLatexFile = (path: string | null | undefined) => !!path && extensionOf(path) === "tex";

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);

// ── Document bar breadcrumb (03A) ────────────────────────────────────────────

/** "Chapter 3 · Retrieval Strategies" for chapters; the file name ("refs.bib") otherwise. */
export type Breadcrumb = { prefix: string | null; title: string };

/** "Chapter 3" / "Section 3": the document's top heading level decides. */
export function topLabel(level: number | null | undefined): string {
  return (level ?? 1) >= 2 ? "Section" : "Chapter";
}

export function breadcrumb(path: string | null, outline: OutlineDto | null): Breadcrumb | null {
  if (!path) return null;
  const ch = outline?.chapters.find((c) => c.file === path);
  if (ch && ch.title.trim()) {
    const prefix = topLabel(outline?.top_level) === "Section"
      ? t("write.crumb.section", { number: ch.number })
      : t("write.crumb.chapter", { number: ch.number });
    return { prefix, title: ch.title };
  }
  return { prefix: null, title: fileName(path) };
}

export function breadcrumbLabel(b: Breadcrumb | null): string {
  return b ? [b.prefix, b.title].filter(Boolean).join(" · ") : "";
}

// ── Split view ───────────────────────────────────────────────────────────────

export const SPLIT = {
  /** Body padding-left (8) + handle (12): not shared between the panes. */
  chrome: 20,
  handle: 12,
  minEditor: 420,
  minPane: 360,
  /** 03A: editor 610 | pane 630 of 1240. */
  defaultRatio: 610 / 1240,
} as const;

/** Editor width for `ratio` of the width available to both panes, clamped to the minimums. */
export function splitWidth(available: number, ratio: number): number {
  const w = available * ratio;
  if (available < SPLIT.minEditor + SPLIT.minPane) return Math.round(w);
  return Math.round(Math.min(available - SPLIT.minPane, Math.max(SPLIT.minEditor, w)));
}

/** While dragging: follow the pointer 1:1 inside the limits, rubber-band beyond them. */
export function dragWidth(available: number, raw: number): number {
  const lo = Math.min(SPLIT.minEditor, available / 2);
  const hi = Math.max(available - SPLIT.minPane, available / 2);
  if (raw < lo) return lo + rubberband(raw - lo, available);
  if (raw > hi) return hi + rubberband(raw - hi, available);
  return raw;
}

export function ratioFor(available: number, width: number): number {
  return available > 0 ? splitWidth(available, width / available) / available : SPLIT.defaultRatio;
}

// ── Persisted UI state (`write_ui_state_set`, `.thesis/ui.json`) ─────────────

export type PaneMode = "preview" | "notes" | "paper" | "folder";
/** Deep-link/API selection: the four panes plus the independent Focus toggle. */
export type PaneSelection = PaneMode | "focus";

export type WriteUiState = {
  v: 2;
  /** Back/Forward history; its current entry is the open file. */
  history: FileHistory;
  /** Editor share of the split (null = default). */
  split: number | null;
  /** The pane behind the toggle (one of four is always selected, 05a rule 3). */
  pane: PaneMode;
  /** Focus hides the pane; the selected pane stays put underneath. */
  focus: boolean;
  /** Per-file cursor/scroll. */
  files: Record<string, ViewMemo>;
  /** Status bar word count mode. */
  words: "chapter" | "total";
};

/** Right-pane order (03A): Preview · Notes · Paper · Folder. */
export const PANES: readonly PaneMode[] = ["preview", "notes", "paper", "folder"];

export function defaultUiState(): WriteUiState {
  return { v: 2, history: emptyHistory(), split: null, pane: "preview", focus: false, files: {}, words: "chapter" };
}

/**
 * A file was renamed/moved on disk: the open-file history and the per-file
 * cursor/scroll memo follow it, so the editor never keeps pointing at a path
 * that no longer exists.
 */
export function renameUiPaths(ui: WriteUiState, from: string, to: string): WriteUiState {
  if (from === to) return ui;
  const files = { ...ui.files };
  const memo = files[from];
  if (memo) {
    delete files[from];
    files[to] = memo;
  }
  return { ...ui, history: historyRename(ui.history, from, to), files };
}

const isPath = (t: unknown): t is string => typeof t === "string" && t.length > 0 && !t.startsWith("@");

/**
 * Parse the saved blob defensively. Issue 2 blobs (`v: 1`, `tabs`/`active`)
 * migrate: the active file tab (or the first file tab when the Preview tab was
 * active) becomes the open file.
 */
export function parseUiState(raw: string | null | undefined): WriteUiState {
  const d = defaultUiState();
  if (!raw) return d;
  try {
    const j = JSON.parse(raw) as Record<string, unknown> & Partial<WriteUiState>;
    let history = emptyHistory();
    const h = j.history as Partial<FileHistory> | undefined;
    if (h && Array.isArray(h.entries)) {
      const entries = h.entries.filter(isPath).slice(-HISTORY_LIMIT);
      const index = typeof h.index === "number" && Number.isInteger(h.index) ? h.index : entries.length - 1;
      history = { entries, index: entries.length ? Math.min(Math.max(0, index), entries.length - 1) : -1 };
    } else if (Array.isArray(j.tabs)) {
      const tabs = j.tabs.filter(isPath);
      const open = isPath(j.active) && tabs.includes(j.active) ? j.active : tabs[0];
      if (open) history = { entries: [open], index: 0 };
    }
    const files: Record<string, ViewMemo> = {};
    if (j.files && typeof j.files === "object") {
      for (const [k, m] of Object.entries(j.files)) {
        if (m && [m.anchor, m.head, m.top].every((n) => Number.isFinite(n) && n >= 0)) files[k] = m;
      }
    }
    // Older blobs stored Focus as a pane; Focus is an independent toggle now.
    const legacyFocus = (j.pane as string | undefined) === "focus";
    return {
      v: 2,
      history,
      split: typeof j.split === "number" && j.split > 0.1 && j.split < 0.9 ? j.split : null,
      pane: !legacyFocus && PANES.includes(j.pane as PaneMode) ? (j.pane as PaneMode) : d.pane,
      focus: typeof j.focus === "boolean" ? j.focus : legacyFocus,
      files,
      words: j.words === "total" ? "total" : "chapter",
    };
  } catch {
    return d;
  }
}

/** File for a project without saved UI state: the chapter being written, else the first other .typ, else main. */
export function initialFile(files: readonly ProjectFile[], main: string, outline: OutlineDto | null): string {
  const chapters = outline?.chapters.filter((c) => !c.missing) ?? [];
  const current = chapters.find((c) => !c.done) ?? chapters[0];
  const fallback = files.find((f) => f.kind === "typ" && f.path !== main)?.path;
  return current?.file ?? fallback ?? main;
}

// ── Status bar (03A / 03E) ───────────────────────────────────────────────────

export type CompileStatus =
  | { kind: "idle" }
  | { kind: "compiled"; ms: number; engine: string | null }
  | { kind: "errors"; count: number; first: DiagnosticDto; elsewhere: boolean }
  | { kind: "compiling" }
  | { kind: "restarting" }
  | { kind: "starting" }
  | { kind: "crashed" }
  | { kind: "not-installed" };

/** Spinner/"Compiling…" only after this long; quicker compiles keep the last result visible. */
export const COMPILING_DELAY_MS = 400;

export function compileStatus(
  state: EngineState,
  compile: CompileEvent | null,
  compilingFor: number,
  /** File in the editor: its errors are listed first. */
  currentPath: string | null = null,
  /** Engine name for the LaTeX status ("pdfLaTeX"); null keeps the Typst copy. */
  engine: string | null = null,
): CompileStatus {
  if (state === "not-installed") return { kind: "not-installed" };
  if (state === "restarting") return { kind: "restarting" };
  if (state === "crashed") return { kind: "crashed" };
  if (state === "compiling" && (compilingFor >= COMPILING_DELAY_MS || !compile)) return { kind: "compiling" };
  if (!compile) return state === "starting" ? { kind: "starting" } : { kind: "idle" };
  const errors = compile.diagnostics.filter((d) => d.severity === "error");
  if (errors.length) {
    const first = errors.find((d) => currentPath && d.path === currentPath) ?? errors.find((d) => d.path) ?? errors[0]!;
    const elsewhere = !!first.path && !!currentPath && first.path !== currentPath;
    return { kind: "errors", count: Math.max(compile.errors, errors.length), first, elsewhere };
  }
  return { kind: "compiled", ms: compile.duration_ms, engine };
}

/** "0.9 s" from milliseconds (LaTeX status copy). */
export function formatSeconds(ms: number): string {
  return `${(ms / 1000).toFixed(1)} s`;
}

export function compileStatusLabel(s: CompileStatus): string {
  switch (s.kind) {
    case "compiled":
      return s.engine
        ? t("write.status.compiledWith", { engine: s.engine, seconds: formatSeconds(s.ms) })
        : t("write.status.compiled", { ms: s.ms });
    case "errors": {
      const base = tn("write.status.errors", s.count);
      if (!s.first.path) return base;
      const at = s.elsewhere
        ? t("write.status.fileLine", { file: s.first.path.split("/").pop() ?? s.first.path, line: s.first.line })
        : t("write.status.line", { line: s.first.line });
      return `${base} · ${at}`;
    }
    case "compiling":
      return t("write.status.compiling");
    case "restarting":
      return t("write.status.restarting");
    case "starting":
      return t("write.status.starting");
    case "crashed":
      return t("write.status.crashed");
    case "not-installed":
      return t("write.status.notInstalled");
    case "idle":
      return t("write.status.ready");
  }
}

/** Second status item: "No errors" / "2 fields to fill" / "2 warnings · line 9"; hidden while errors show on the left (03E). */
export function diagnosticsLabel(compile: CompileEvent | null): string | null {
  if (!compile) return null;
  const summary = warningSummary(compile.diagnostics, compile.warnings);
  const errors = compile.diagnostics.some((d) => d.severity === "error") || compile.errors > 0;
  if (errors) return summary.total ? tn("write.status.warnings", summary.total) : null;
  if (!summary.total) return t("write.status.noErrors");
  return summary.label;
}

/**
 * "Downloading package cetz 0.3…" (Typst) / "Installing siunitx…" (LaTeX
 * package via tlmgr), for the first download in progress.
 */
export function packageLabel(list: readonly PackageProgressEvent[], latex = false): string | null {
  const p = list[0];
  if (!p) return null;
  if (latex) return t("write.status.installing", { spec: p.spec });
  const spec = p.spec.replace(/^@[^/]+\//, "").replace(":", " ");
  const pct = p.total ? ` ${Math.round((p.downloaded / p.total) * 100)}%` : "";
  return `${t("write.status.downloading", { spec })}${pct}`;
}

export function formatWords(n: number): string {
  return tn("write.status.words", n, { count: n.toLocaleString("en-US") });
}

// ── Sidebar OUTLINE (03A) ────────────────────────────────────────────────────

/** "3.1 Sequence vs. token": number prefix unless the heading already has one. */
export function sectionLabel(chapter: number, index: number, title: string): string {
  return /^\d+(\.\d+)*\s/.test(title) ? title : `${chapter}.${index + 1} ${title}`;
}

export function toOutlineChapters(dto: OutlineDto, currentFile: string | null): OutlineChapter[] {
  return dto.chapters.map((c) => {
    const current = c.file === currentFile;
    return {
      number: c.number,
      title: c.title,
      done: c.done,
      progress: c.target_words ? Math.min(1, c.words / c.target_words) : null,
      current,
      sections: current ? level2(c).map((s, i) => sectionLabel(c.number, i, s.title)) : undefined,
    };
  });
}

/** Switched-on document parts the user writes, for the OUTLINE (before/after the chapters). */
export function toOutlineParts(parts: OutlinePartDto[], currentFile: string | null): OutlinePart[] {
  return parts.map((p) => {
    const current = !!currentFile && p.files.some((f) => f.path === currentFile);
    const labels = p.files.map((f) => f.label).filter((l): l is string => !!l);
    return {
      key: p.key,
      title: p.label,
      current,
      sections: current && labels.length > 1 ? labels : undefined,
    };
  });
}

export function level2(c: ChapterDto) {
  return c.sections.filter((s) => s.level === 2);
}

/** Title for the toolbar: first `= Heading` of the file (labels stripped). */
export function firstHeading(text: string, maxLines = 200): string | null {
  let start = 0;
  for (let n = 0; n < maxLines && start <= text.length; n++) {
    const end = text.indexOf("\n", start);
    const line = text.slice(start, end < 0 ? text.length : end);
    const m = /^\s*=\s+(.+?)\s*$/.exec(line);
    if (m) {
      const title = m[1]!.replace(/\s*<[\w:.-]+>\s*$/, "").trim();
      if (title) return title;
    }
    if (end < 0) break;
    start = end + 1;
  }
  return null;
}
