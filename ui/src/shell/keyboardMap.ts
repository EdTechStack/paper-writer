/**
 * The keyboard map: the ONE source for shortcut bindings, their display and the
 * Help › Keyboard Shortcuts sheet (12A). `actions.ts` dispatches from it, the
 * sidebar shows `SHORTCUTS`, the sheet lists `shortcutGroups()`.
 *
 * A binding is `<modifier combo> → action id`; the native menu (`menu.rs`) uses
 * the same ids and accelerators. Display labels are macOS notation (⌘⌥⇧⌃).
 */
import { t } from "~/i18n";
import type { ProjectView } from "./router";

export type ActionId =
  | "settings.open"
  | "app.check-updates"
  | "project.new"
  | "project.open"
  | "project.import-overleaf"
  | "version.save"
  | "history.compare-last"
  | "history.restore"
  | "backup.now"
  | "export.pdf"
  | "search.palette"
  | "search.contextual"
  | "view.toggle-sidebar"
  | "view.toggle-inspector"
  | "view.zoom-in"
  | "view.zoom-out"
  | "view.zoom-reset"
  | "nav.back"
  | "nav.forward"
  | `go.${ProjectView}`
  | "go.all-projects"
  | "go.file-back"
  | "go.file-forward"
  | "go.quick-open"
  | "view.preview-window"
  | "app.about"
  | "help.open"
  | "help.shortcuts"
  | "help.typst-basics"
  | "help.latex-basics"
  | "help.report-bug"
  | "help.discussions"
  | "window.close"
  | "note.new"
  | "library.add-paper"
  | "library.import-zotero";

export type Combo = {
  /**
   * The produced character (layout independent, lower-case for letters). Character
   * shortcuts ignore Shift/Option because the layout decides how to type the
   * character: US ⌘+ is ⇧⌘=, QWERTZ ⌘+ is ⌘+; QWERTZ ⌘[ is ⌥⌘5.
   */
  key?: string;
  /**
   * Physical key, for keys whose character is the same on every layout (digits,
   * arrows, numpad) and as a fallback for letters where Option changes `key`.
   */
  code?: string;
  shift?: boolean;
  alt?: boolean;
  /** macOS ⌃ together with ⌘ (`true`), or explicitly without it (`false`); unset = either. */
  ctrl?: boolean;
  /** Only when focus is not in a text field or the editor (⌘← / ⌘→ keep their line meaning there). */
  outsideText?: boolean;
};

/** Letters match by character with their physical code as fallback (⌥⌘K reports ˚ on some layouts). */
const letter = (ch: string, extra: Partial<Combo> = {}): Combo => ({
  key: ch,
  code: `Key${ch.toUpperCase()}`,
  ...extra,
});

// Order matters for display: the first binding of an action is the primary one.
export const KEYMAP: ReadonlyArray<readonly [Combo, ActionId]> = [
  // File history (Issue 2b §B4): ⌃⌘← / ⌃⌘→ everywhere, ⌘← / ⌘→ outside text.
  [{ code: "ArrowLeft", ctrl: true }, "go.file-back"],
  [{ code: "ArrowRight", ctrl: true }, "go.file-forward"],
  [{ code: "ArrowLeft", ctrl: false, outsideText: true }, "go.file-back"],
  [{ code: "ArrowRight", ctrl: false, outsideText: true }, "go.file-forward"],
  [letter("p"), "go.quick-open"],
  // ⌃⌥⌘P is the dev Perf HUD, so the preview window is exactly ⌥⌘P.
  [letter("p", { alt: true, ctrl: false }), "view.preview-window"],
  [{ key: "," }, "settings.open"],
  [letter("n", { shift: true }), "project.new"],
  [letter("n", { alt: true }), "note.new"],
  [letter("a", { shift: true }), "library.add-paper"],
  [letter("o"), "project.open"],
  [letter("s"), "version.save"],
  [letter("e", { shift: true }), "export.pdf"],
  [letter("k"), "search.palette"],
  [letter("f"), "search.contextual"],
  [letter("s", { alt: true }), "view.toggle-sidebar"],
  [letter("i", { alt: true }), "view.toggle-inspector"],
  // ⌘[ / ⌘] by character: on QWERTZ they are ⌥⌘5 / ⌥⌘6 (the produced characters).
  [{ key: "[" }, "nav.back"],
  [{ key: "]" }, "nav.forward"],
  [{ code: "Digit1" }, "go.library"],
  [{ code: "Digit2" }, "go.reading"],
  [{ code: "Digit3" }, "go.notes"],
  [{ code: "Digit4" }, "go.manuscript"],
  [{ code: "Digit5" }, "go.frontmatter"],
  [{ code: "Digit6" }, "go.citations"],
  [{ code: "Digit7" }, "go.history"],
  [{ code: "Digit8" }, "go.export"],
  [letter("p", { shift: true }), "go.all-projects"],
  [letter("w"), "window.close"],
  // ⌥⌘K is Help › Keyboard Shortcuts (owner 2026-11-25); ⌘/ keeps "comment line" in the editor.
  [letter("k", { alt: true }), "help.shortcuts"],
  // Zoom by character: + = − _ 0 on every layout (US ⌘+ = ⇧⌘=, QWERTZ ⌘+ = ⌘+).
  [{ key: "+" }, "view.zoom-in"],
  [{ key: "=" }, "view.zoom-in"],
  [{ code: "NumpadAdd" }, "view.zoom-in"],
  [{ key: "-" }, "view.zoom-out"],
  [{ key: "_" }, "view.zoom-out"],
  [{ code: "NumpadSubtract" }, "view.zoom-out"],
  [{ code: "Digit0" }, "view.zoom-reset"],
];

const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform || navigator.userAgent);

/** Focus is in something that edits text (inputs, CodeMirror, contenteditable). */
export function isTextTarget(target: EventTarget | null | undefined): boolean {
  const el = target as Element | null | undefined;
  if (!el || typeof el.closest !== "function") return false;
  return !!el.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], .cm-editor');
}

type KeyLike = Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "shiftKey" | "altKey"> & {
  target?: EventTarget | null;
  /** The produced character (layout-dependent). */
  key?: string;
};

/** The produced character, lower-cased; named keys (arrows) have no character. */
function producedChar(e: KeyLike): string | undefined {
  return e.key && e.key.length === 1 ? e.key.toLowerCase() : undefined;
}

function comboMatches(c: Combo, e: KeyLike, char: string | undefined): boolean {
  if (c.ctrl !== undefined) {
    // ⌃⌘ combos exist on macOS only (Ctrl is the modifier elsewhere).
    if (!isMac ? c.ctrl : c.ctrl !== e.ctrlKey) return false;
  }
  const charHit = c.key !== undefined && char === c.key;
  const codeHit = c.code !== undefined && c.code === e.code;
  if (!charHit && !codeHit) return false;
  // Character shortcuts ignore Shift/Option: they only produce the character on
  // this layout (US ⌘+ = ⇧⌘=, QWERTZ ⌘+ = ⌘+; QWERTZ ⌘[ = ⌥⌘5). Bindings with a
  // physical code pin the modifiers, so ⌘K and ⌥⌘K cannot shadow each other.
  if (charHit && c.code === undefined) return true;
  return !!c.shift === e.shiftKey && !!c.alt === e.altKey;
}

/** The action a keydown triggers, if any (⌘ on macOS, Ctrl elsewhere). */
export function matchShortcut(e: KeyLike): ActionId | undefined {
  const mod = isMac ? e.metaKey : e.ctrlKey;
  if (!mod) return undefined;
  const char = producedChar(e);
  for (const [c, id] of KEYMAP) {
    if (!comboMatches(c, e, char)) continue;
    if (c.outsideText && isTextTarget(e.target)) continue;
    return id;
  }
  return undefined;
}

// ── Display ──────────────────────────────────────────────────────────────────
const GLYPH: Record<string, string> = {
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  BracketLeft: "[",
  BracketRight: "]",
  Comma: ",",
  Slash: "/",
  Equal: "=",
  Minus: "−",
  NumpadAdd: "+",
  NumpadSubtract: "−",
  Space: "Space",
};

/** Zoom aliases read as the shortcut everyone knows: ⌘+ and ⌘−. */
const KEY_GLYPH: Record<string, string> = {
  "-": "−",
  _: "−",
  "=": "+",
};

function keyGlyph(c: Combo): string {
  if (c.key) {
    const ch = KEY_GLYPH[c.key] ?? c.key;
    return /^[a-z]$/.test(ch) ? ch.toUpperCase() : ch;
  }
  const code = c.code ?? "";
  const named = GLYPH[code];
  if (named) return named;
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  return code;
}

/** macOS notation for a binding, e.g. `⌘K`, `⌃⌘←`, `⌥⌘K`. */
export function comboLabel(c: Combo): string {
  return `${c.ctrl ? "⌃" : ""}${c.alt ? "⌥" : ""}${c.shift ? "⇧" : ""}⌘${keyGlyph(c)}`;
}

/** Display string per action (primary binding first, alternatives after " / "). */
export const SHORTCUTS: Partial<Record<ActionId, string>> = (() => {
  const out: Partial<Record<ActionId, string>> = {};
  for (const [c, id] of KEYMAP) {
    const label = comboLabel(c);
    if (!out[id]) out[id] = label;
    else if (!out[id]!.split(" / ").includes(label)) out[id] = `${out[id]} / ${label}`;
  }
  return out;
})();

// ── Sheet rows (12A) ─────────────────────────────────────────────────────────
export type ShortcutGroup = "general" | "navigation" | "writing" | "research" | "history";

/** One row of the sheet. `actions` borrow their keys from the binding map; `keys` are
 *  shortcuts owned by a feature (editor, reader) that the shell does not dispatch. */
export type SheetRow = {
  id: string;
  label: string;
  actions?: ActionId[];
  keys?: string[];
  /** Show the first and last key of a range with a dash between (`⌘1 – ⌘8`). */
  range?: boolean;
};

export type SheetGroup = { group: ShortcutGroup; title: string; rows: SheetRow[] };

/** Two columns, top to bottom (artboard 12A). */
const SHEET: ReadonlyArray<ReadonlyArray<SheetGroup>> = [
  [
    {
      group: "general",
      title: t("shell.shortcuts.group.general"),
      rows: [
        { id: "search.palette", label: t("shell.shortcuts.row.searchEverything"), actions: ["search.palette"] },
        { id: "search.contextual", label: t("shell.shortcuts.row.find"), actions: ["search.contextual"] },
        { id: "project.new", label: t("shell.shortcuts.row.newProject"), actions: ["project.new"] },
        { id: "project.open", label: t("shell.shortcuts.row.open"), actions: ["project.open"] },
        { id: "settings.open", label: t("shell.shortcuts.row.settings"), actions: ["settings.open"] },
        { id: "help.shortcuts", label: t("shell.shortcuts.row.shortcuts"), actions: ["help.shortcuts"] },
        { id: "window.close", label: t("shell.shortcuts.row.close"), actions: ["window.close"] },
      ],
    },
    {
      group: "navigation",
      title: t("shell.shortcuts.group.navigation"),
      rows: [
        { id: "nav.back-forward", label: t("shell.shortcuts.row.backForward"), actions: ["nav.back", "nav.forward"] },
        { id: "go.areas", label: t("shell.shortcuts.row.goToArea"),
          actions: ["go.library", "go.reading", "go.notes", "go.manuscript", "go.frontmatter", "go.citations", "go.history", "go.export"],
          range: true },
        { id: "go.all-projects", label: t("shell.shortcuts.row.allProjects"), actions: ["go.all-projects"] },
        { id: "go.quick-open", label: t("shell.shortcuts.row.quickOpen"), actions: ["go.quick-open"] },
        {
          id: "go.file-step",
          label: t("shell.shortcuts.row.fileStep"),
          actions: ["go.file-back", "go.file-forward"],
        },
        { id: "view.toggle-sidebar", label: t("shell.shortcuts.row.sidebar"), actions: ["view.toggle-sidebar"] },
        { id: "view.toggle-inspector", label: t("shell.shortcuts.row.inspector"), actions: ["view.toggle-inspector"] },
        { id: "view.preview-window", label: t("shell.shortcuts.row.previewWindow"), actions: ["view.preview-window"] },
      ],
    },
    {
      group: "history",
      title: t("shell.shortcuts.group.history"),
      rows: [
        { id: "version.save", label: t("shell.shortcuts.row.saveMilestone"), actions: ["version.save"] },
        { id: "history.change-step", label: t("shell.shortcuts.row.changeStep"), keys: ["J", "K"] },
      ],
    },
  ],
  [
    {
      group: "writing",
      title: t("shell.shortcuts.group.writing"),
      rows: [
        { id: "editor.bold-italic", label: t("shell.shortcuts.row.boldItalic"), keys: ["⌘B", "⌘I"] },
        { id: "editor.heading", label: t("shell.shortcuts.row.heading"), keys: ["⌥⌘1", "–", "⌥⌘4"] },
        { id: "editor.figure", label: t("shell.shortcuts.row.figure"), keys: ["⇧⌘G"] },
        { id: "editor.comment", label: t("shell.shortcuts.row.comment"), keys: ["⌘/"] },
        { id: "editor.cite", label: t("shell.shortcuts.row.cite"), keys: ["@"] },
        { id: "editor.quick-fix", label: t("shell.shortcuts.row.quickFix"), keys: ["⌘."] },
        { id: "editor.spelling", label: t("shell.shortcuts.row.spelling"), keys: ["⌘;"] },
        { id: "editor.definition", label: t("shell.shortcuts.row.definition"), keys: ["F12"] },
        { id: "export.pdf", label: t("shell.shortcuts.row.exportPdf"), actions: ["export.pdf"] },
      ],
    },
    {
      group: "research",
      title: t("shell.shortcuts.group.research"),
      rows: [
        { id: "library.add-paper", label: t("shell.shortcuts.row.addPaper"), actions: ["library.add-paper"] },
        { id: "note.new", label: t("shell.shortcuts.row.newNote"), actions: ["note.new"] },
        { id: "reader.quick-look", label: t("shell.shortcuts.row.quickLook"), keys: ["↩", "Space"] },
        {
          id: "view.zoom",
          label: t("shell.shortcuts.row.zoom"),
          actions: ["view.zoom-in", "view.zoom-out", "view.zoom-reset"],
        },
        {
          id: "reader.paper-step",
          label: t("shell.shortcuts.row.paperStep"),
          keys: ["⌃⇥", "⌃⇧⇥"],
        },
        { id: "reader.go-to-page", label: t("shell.shortcuts.row.goToPage"), keys: ["G"] },
        { id: "reader.highlight-color", label: t("shell.shortcuts.row.highlightColor"), keys: ["1", "–", "4"] },
        { id: "reader.note-quote", label: t("shell.shortcuts.row.noteQuote"), keys: ["N", "Q"] },
        { id: "reading.queue-move", label: t("shell.shortcuts.row.queueMove"), keys: ["⌥↑", "⌥↓"] },
      ],
    },
  ],
];

/** Key caps of a row: bound keys come from the map, so they cannot drift. */
function rowKeys(row: SheetRow): string[] {
  if (row.keys) return row.keys;
  const keys = (row.actions ?? []).flatMap((id) => (SHORTCUTS[id] ? [SHORTCUTS[id]!.split(" / ")[0]!] : []));
  if (row.range && keys.length > 1) return [keys[0]!, "–", keys[keys.length - 1]!];
  return keys;
}

export type ShortcutRow = { id: string; label: string; keys: string[]; actions?: ActionId[] };

/** The sheet's two columns, grouped and in reading order. */
export function shortcutColumns(): Array<Array<{ group: ShortcutGroup; title: string; rows: ShortcutRow[] }>> {
  return SHEET.map((column) =>
    column.map((group) => ({
      group: group.group,
      title: group.title,
      rows: group.rows.map((row) => ({
        id: row.id,
        label: row.label,
        keys: rowKeys(row),
        ...(row.actions ? { actions: row.actions } : {}),
      })),
    })),
  );
}

/** Flat reading order (tests, the palette's "Keyboard Shortcuts" action). */
export function shortcutGroups() {
  return shortcutColumns().flat();
}

/** Filter rows for the sheet's search field (label or key sequence); empty groups drop out. */
export function filterShortcutColumns(query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return shortcutColumns();
  return shortcutColumns()
    .map((column) =>
      column
        .map((group) => ({
          ...group,
          rows: group.rows.filter(
            (r) => r.label.toLowerCase().includes(q) || r.keys.join(" ").toLowerCase().includes(q),
          ),
        }))
        .filter((group) => group.rows.length > 0),
    )
    .filter((column) => column.length > 0);
}

/** Rows as one list (search results, tests). */
export function filterShortcutGroups(query: string) {
  return filterShortcutColumns(query).flatMap((column) => column.flatMap((group) => group.rows));
}

const ACTION_LABEL: Record<string, string> = {
  "settings.open": t("shell.action.settings"),
  "project.new": t("shell.action.newProject"),
  "project.open": t("shell.action.openProject"),
  "go.all-projects": t("shell.action.allProjects"),
  "version.save": t("shell.action.saveMilestone"),
  "export.pdf": t("shell.action.exportPdf"),
  "search.palette": t("shell.action.searchPalette"),
  "search.contextual": t("shell.action.find"),
  "note.new": t("shell.action.newNote"),
  "library.add-paper": t("shell.action.addPaper"),
  "view.toggle-sidebar": t("shell.action.toggleSidebar"),
  "view.toggle-inspector": t("shell.action.toggleInspector"),
  "nav.back": t("shell.action.back"),
  "nav.forward": t("shell.action.forward"),
  "go.file-back": t("shell.action.fileBack"),
  "go.file-forward": t("shell.action.fileForward"),
  "go.quick-open": t("shell.action.quickOpen"),
  "view.preview-window": t("shell.action.previewWindow"),
  "window.close": t("shell.action.closeWindow"),
  "help.shortcuts": t("shell.action.shortcuts"),
  "app.about": t("about.action.about"),
  "help.open": t("about.action.help"),
  "help.typst-basics": t("about.action.typstBasics"),
  "help.latex-basics": t("about.action.latexBasics"),
  "help.report-bug": t("about.action.reportBug"),
  "help.discussions": t("about.action.discussions"),
  "view.zoom-in": t("shell.action.zoomIn"),
  "view.zoom-out": t("shell.action.zoomOut"),
  "view.zoom-reset": t("shell.action.actualSize"),
  "history.compare-last": t("shell.action.compareLast"),
  "history.restore": t("shell.action.restore"),
  "backup.now": t("shell.action.backupNow"),
  "go.library": t("shell.nav.library"),
  "go.reading": t("shell.nav.reading"),
  "go.notes": t("shell.nav.notes"),
  "go.manuscript": t("shell.nav.manuscript"),
  "go.frontmatter": t("shell.nav.frontmatter"),
  "go.citations": t("shell.nav.citations"),
  "go.history": t("shell.nav.history"),
  "go.export": t("shell.nav.export"),
};

/** Human label of an action (menus, palette). Falls back to the raw id. */
export function actionLabel(id: string): string {
  return ACTION_LABEL[id] ?? id;
}

