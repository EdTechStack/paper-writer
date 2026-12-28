/**
 * Seams between the Issue 2 UI slices (contract owned by the lead; extend,
 * don't replace). Every registry here is consumed by exactly one owner:
 *
 * | Seam                        | Implemented / consumed by          | Used by                     |
 * |-----------------------------|------------------------------------|-----------------------------|
 * | registerEditorExtension     | editor core (Manuscript editor)    | editor intelligence, Issue 3|
 * | registerCompletionProvider  | editor intelligence (autocomplete) | Issue 3 (library `@` cites) |
 * | editorNav                   | editor core (`setEditorNav`)       | preview, diagnostics, 04A   |
 * | cursorSync                  | editor core publishes              | preview (sync bar)          |
 * | previewNav                  | preview (`setPreviewNav`)          | editor core (outline click) |
 * | registerRightPane           | editor core (toolbar segmented)    | preview, folder, Issue 3    |
 * | openFile                    | editor core publishes (2b)         | folder pane, document bar   |
 * | registerFileViewer          | editor core (non-text files, 2b)   | folder slice                |
 */
import { createSignal, type Component } from "solid-js";
import type { Extension } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";

// ── Editor extensions ────────────────────────────────────────────────────────

/** What an extension knows about the editor it is mounted in. */
export type EditorContext = {
  projectId: string;
  /** Project-relative path of the file in this editor (changes when another file is opened). */
  path: () => string;
  /** The live view once mounted. */
  view: () => EditorView | undefined;
  /** Current server rev of the document (for `doc_*` calls). */
  rev: () => number;
};

export type EditorExtensionFactory = (ctx: EditorContext) => Extension;

const [extensionFactories, setExtensionFactories] = createSignal<{ id: string; factory: EditorExtensionFactory }[]>([]);

/**
 * Add a CodeMirror extension to every `.typ` editor (re-registering an id replaces it).
 * Returns an unregister function. Editors reconfigure live (compartment).
 */
export function registerEditorExtension(id: string, factory: EditorExtensionFactory): () => void {
  setExtensionFactories((list) => [...list.filter((e) => e.id !== id), { id, factory }]);
  return () => setExtensionFactories((list) => list.filter((e) => e.id !== id));
}

export { extensionFactories as editorExtensions };

// ── Completion providers (§2.1) ──────────────────────────────────────────────

export type CompletionRequest = {
  projectId: string;
  path: string;
  /** UTF-16 cursor offset. */
  offset: number;
  /** Text from line start to the cursor. */
  lineBefore: string;
  /** Whole document at the cursor (LaTeX prose/math context, D5). */
  docText?: string;
  /** ⌃Space (true) vs. typing (false). */
  explicit: boolean;
  signal: AbortSignal;
};

export type CompletionRow = {
  /** Title 13/600 ("Tessera: Learning to Retrieve…" or a function name). */
  title: string;
  /**
   * Muted lead-in on the title line ("3.1", "Table 3.1"); grouped rows with an
   * icon thumb render on one line: icon · prefix + title · subtitle right-aligned (2b).
   */
  prefix?: string;
  /** Second line 12 (`--c-text-2`), e.g. the paper title under "Corrigan, Vogel, Costa, et al. · 2024" (2b). */
  detail?: string;
  /** Mono accent subtitle ("@corrigan2024segmentlevel"). */
  subtitle?: string;
  /** Muted meta line 11 ("Corrigan et al. · ICLR 2024 · 12 highlights"). */
  meta?: string;
  /** Leading visual: the 22×28 mini page (`paper`, optionally highlighted) or a kind icon name. */
  thumb?: { kind: "paper"; highlighted?: boolean } | { kind: "icon"; name: string };
  /** Replace `from..offset` with this (CM6 snippet syntax `${}` allowed when `snippet`). */
  apply: string;
  snippet?: boolean;
  /** Extra key actions (⌥↩ with page, ⌘↩ quote, ⇧↩ in the sentence): key → text to apply. */
  alternatives?: Partial<Record<"alt" | "mod" | "shift", string>>;
  /** ⌘↩ quote replaces this range instead of the typed text (e.g. the whole `\autocite{…}`). */
  quoteRange?: { from: number; to: number };
  /** Footer key hints for this row (overrides the provider's `hints`). */
  hints?: string;
  /**
   * Group header this row belongs to (Issue 2b §B3: "References", "Chapters", …).
   * Rows of one group are contiguous; the popover draws an eyebrow header (not
   * selectable) before the first row of each group.
   */
  group?: string;
};

/** A group of a grouped response, in display order (Issue 3 adds "From your Library" above "References"). */
export type CompletionGroup = {
  /** Header label, matches `CompletionRow.group`. */
  label: string;
  /**
   * Entries of the group before filtering and truncation, for the footer
   * "References · 2 of 17" (= rows shown in the group · of `total`; 03A).
   */
  total: number;
};

export type CompletionResponse = {
  /** UTF-16 start of the replaced token. */
  from: number;
  rows: CompletionRow[];
  /** Footer left: "From your Library · 2 of 128". Grouped responses derive it from the active row's group. */
  source?: string;
  /** Set for grouped responses (rows carry `group`). */
  groups?: CompletionGroup[];
};

export type CompletionProvider = {
  id: string;
  /** Higher wins when several providers answer (library `@` = 10, typst-ide = 0). */
  priority: number;
  /** Only asked when this matches the text before the cursor (e.g. /@[\w:-]*$/). */
  trigger?: RegExp;
  complete: (req: CompletionRequest) => Promise<CompletionResponse | null>;
  /** Footer key hints: "↩ cite · ⌥↩ with page · ⌘↩ quote". */
  hints?: string;
  /**
   * Issue 3: handle ⌥↩ / ⌘↩ / ⇧↩ on one of this provider's rows yourself (e.g. open
   * the 03I highlight picker). Return `true` when handled; otherwise the row's
   * `alternatives[key]` text is applied (a `${}` field in it becomes the cursor).
   */
  onAlternative?: (
    key: "alt" | "mod" | "shift",
    row: CompletionRow,
    at: { view: EditorView; from: number; to: number },
  ) => boolean;
};

const [completionProviders, setCompletionProviders] = createSignal<CompletionProvider[]>([]);

export function registerCompletionProvider(p: CompletionProvider): () => void {
  setCompletionProviders((list) => [...list.filter((x) => x.id !== p.id), p].sort((a, b) => b.priority - a.priority));
  return () => setCompletionProviders((list) => list.filter((x) => x.id !== p.id));
}

export { completionProviders };

// ── Navigation into the editor ───────────────────────────────────────────────

export type EditorTarget = {
  path: string;
  /** UTF-16 offset to place the cursor at (or `line`, 0-based). */
  offset?: number;
  line?: number;
  /** Select this range instead of placing a cursor. */
  select?: { from: number; to: number };
  /** Flash the line background (`#2F6BEB1F` fading over 600 ms), click-to-source. */
  flash?: boolean;
  /** Scroll so the target is centered (outline section click). */
  center?: boolean;
};

export type EditorNav = {
  /** Show the file in the Manuscript editor (navigating there if needed) and reveal the target. */
  open: (target: EditorTarget) => void | Promise<void>;
};

let editorNavImpl: EditorNav | null = null;
export function setEditorNav(nav: EditorNav | null) {
  editorNavImpl = nav;
}
export const editorNav: EditorNav = {
  open: (t) => editorNavImpl?.open(t),
};

// ── Cursor sync (editor → preview) ───────────────────────────────────────────

export type CursorPosition = { projectId: string; path: string; offset: number };

/** Published by the editor on cursor moves (the preview debounces 60 ms). */
export const [cursorSync, setCursorSync] = createSignal<CursorPosition | null>(null);

// ── Navigation into the preview ──────────────────────────────────────────────

export type PreviewNav = {
  /** Scroll the preview so `page` (0-based) is visible (outline subsection click). */
  revealPage: (page: number) => void;
};

let previewNavImpl: PreviewNav | null = null;
export function setPreviewNav(nav: PreviewNav | null) {
  previewNavImpl = nav;
}
export const previewNav: PreviewNav = {
  revealPage: (p) => previewNavImpl?.revealPage(p),
};

// ── Right pane (03A toolbar segmented: Preview | Notes | Paper | Folder | Focus)

export type RightPaneId = "preview" | "notes" | "paper" | "folder";
export type RightPaneProps = { projectId: string };

const [rightPanes, setRightPanes] = createSignal<Partial<Record<RightPaneId, Component<RightPaneProps>>>>({});

/** Preview registers "preview", the folder slice "folder"; Issue 3 registers "notes" and "paper". Unregistered panes show "Available after research features". */
export function registerRightPane(id: RightPaneId, component: Component<RightPaneProps>) {
  setRightPanes((p) => ({ ...p, [id]: component }));
}
export { rightPanes };

// ── The file shown in the editor (Issue 2b: one file at a time) ─────────────

export type OpenFile = { projectId: string; path: string };

/** Published by the Manuscript view whenever the editor shows another file (Folder pane highlight). */
export const [openFile, setOpenFile] = createSignal<OpenFile | null>(null);

// ── Viewer for files the text editor can't show (Issue 2b §B4) ──────────────

export type FileViewerProps = {
  projectId: string;
  /** Project-relative path of an image, PDF or other binary file. */
  path: string;
};

const [fileViewer, setFileViewer] = createSignal<Component<FileViewerProps> | null>(null);

/**
 * The folder slice registers the read-only viewer (images/PDFs with "Insert as
 * figure", other files with "Open with default app"); the Manuscript view shows
 * it in the editor area when a non-text file is opened.
 */
export function registerFileViewer(c: Component<FileViewerProps>) {
  setFileViewer(() => c);
}
export { fileViewer };

// ── Diagnostics list popover (status bar "2 warnings" → list) ────────────────

export type DiagnosticsUi = {
  /** Open the diagnostics popover anchored at the status bar counter. */
  openList: (anchor: HTMLElement, projectId: string) => void;
};

let diagnosticsUiImpl: DiagnosticsUi | null = null;
/** Set by editor intelligence; the status bar (editor core) calls `diagnosticsUi.openList`. */
export function setDiagnosticsUi(ui: DiagnosticsUi | null) {
  diagnosticsUiImpl = ui;
}
export const diagnosticsUi: DiagnosticsUi = {
  openList: (a, p) => diagnosticsUiImpl?.openList(a, p),
};

// ── Keystroke → visible preview latency (acceptance §10, dev overlay) ────────

const pendingKeys: number[] = [];
const samples: number[] = [];

/**
 * The editor calls `keydown()` for every text-changing key; the preview calls
 * `pageSwapped()` when a re-rendered page image was swapped in. Each swap
 * closes all pending keystrokes (their latency = swap time − key time).
 */
export const perfProbe = {
  keydown(t = performance.now()) {
    pendingKeys.push(t);
  },
  pageSwapped(t = performance.now()) {
    while (pendingKeys.length) samples.push(t - pendingKeys.shift()!);
    if (samples.length > 500) samples.splice(0, samples.length - 500);
  },
  /** `{ n, p50, p95 }` in ms over the last ≤ 500 keystrokes. */
  stats() {
    const sorted = [...samples].sort((a, b) => a - b);
    const q = (p: number) => (sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))]! : 0);
    return { n: sorted.length, p50: q(0.5), p95: q(0.95) };
  },
  /** Raw latencies (ms) in arrival order, for the dev perf report. */
  samples(): readonly number[] {
    return samples;
  },
  reset() {
    pendingKeys.length = 0;
    samples.length = 0;
  },
};
