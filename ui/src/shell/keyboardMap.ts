/**
 * The keyboard map: the ONE source for shortcut bindings, their display and the
 * Help › Keyboard Shortcuts sheet (12A, Windows 16D). `actions.ts` dispatches from
 * it, the sidebar shows `SHORTCUTS`, the sheet lists `shortcutGroups()`.
 *
 * A binding is `<modifier combo> → action id`; the app menu (`menu.rs`) uses the
 * same ids and accelerators. No other file writes a shortcut by hand: labels come
 * from `SHORTCUTS` or `KEY_LABELS`, so they read right on every platform.
 */
import { t } from "~/i18n";
import { isMac } from "~/lib/platform";
import type { ProjectView } from "./router";

/** The Edit menu off the Mac; each one presses its key in the focused field. */
export const EDIT_ACTIONS = ["undo", "redo", "cut", "copy", "paste", "select-all"] as const;
export type EditAction = (typeof EDIT_ACTIONS)[number];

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
  | "view.fullscreen"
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
  | "window.minimize"
  | "window.maximize"
  | "app.quit"
  | `edit.${EditAction}`
  | "note.new"
  | "library.add-paper"
  | "library.import-zotero"
  | "block.insert"
  | "block.save";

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
  /** Without the primary modifier (⌘ on the Mac, Ctrl elsewhere), e.g. Alt+N or F11. */
  bare?: boolean;
  /** macOS ⌃ together with ⌘ (`true`), or explicitly without it (`false`); unset = either. */
  ctrl?: boolean;
  /** Only when focus is not in a text field or the editor (⌘← / ⌘→ keep their line meaning there). */
  outsideText?: boolean;
};

type Binding = readonly [Combo, ActionId];

/** Letters match by character with their physical code as fallback (⌥⌘K reports ˚ on some layouts). */
const letter = (ch: string, extra: Partial<Combo> = {}): Combo => ({
  key: ch,
  code: `Key${ch.toUpperCase()}`,
  ...extra,
});

// Order matters for display: the first binding of an action is the primary one.

/** The same keys everywhere: ⌘X on the Mac is Ctrl+X on Windows and Linux. */
const COMMON: readonly Binding[] = [
  [letter("p"), "go.quick-open"],
  [{ key: "," }, "settings.open"],
  [letter("n", { shift: true }), "project.new"],
  [letter("a", { shift: true }), "library.add-paper"],
  [letter("o"), "project.open"],
  [letter("s"), "version.save"],
  [letter("e", { shift: true }), "export.pdf"],
  [letter("k"), "search.palette"],
  [letter("f"), "search.contextual"],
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
  // Zoom by character: + = − _ 0 on every layout (US ⌘+ = ⇧⌘=, QWERTZ ⌘+ = ⌘+).
  [{ key: "+" }, "view.zoom-in"],
  [{ key: "=" }, "view.zoom-in"],
  [{ code: "NumpadAdd" }, "view.zoom-in"],
  [{ key: "-" }, "view.zoom-out"],
  [{ key: "_" }, "view.zoom-out"],
  [{ code: "NumpadSubtract" }, "view.zoom-out"],
  [{ code: "Digit0" }, "view.zoom-reset"],
];

const MAC: readonly Binding[] = [
  // File history (Issue 2b §B4): ⌃⌘← / ⌃⌘→ everywhere, ⌘← / ⌘→ outside text.
  [{ code: "ArrowLeft", ctrl: true }, "go.file-back"],
  [{ code: "ArrowRight", ctrl: true }, "go.file-forward"],
  [{ code: "ArrowLeft", ctrl: false, outsideText: true }, "go.file-back"],
  [{ code: "ArrowRight", ctrl: false, outsideText: true }, "go.file-forward"],
  // ⌃⌥⌘P is the dev Perf HUD, so the preview window is exactly ⌥⌘P.
  [letter("p", { alt: true, ctrl: false }), "view.preview-window"],
  [letter("n", { alt: true }), "note.new"],
  [letter("s", { alt: true }), "view.toggle-sidebar"],
  [letter("i", { alt: true }), "view.toggle-inspector"],
  // ⌘[ / ⌘] by character: on QWERTZ they are ⌥⌘5 / ⌥⌘6 (the produced characters).
  [{ key: "[" }, "nav.back"],
  [{ key: "]" }, "nav.forward"],
  // ⌥⌘K is Help › Keyboard Shortcuts (owner 2026-11-25); ⌘/ keeps "comment line" in the editor.
  [letter("k", { alt: true }), "help.shortcuts"],
];

/**
 * Windows and Linux: ⌥⌘X is Alt+X, never Ctrl+Alt+X, because Ctrl+Alt is AltGr
 * (how German keyboards type `@ { } [ ] \ | ~ €`).
 */
const PC: readonly Binding[] = [
  [{ code: "ArrowLeft", alt: true, shift: true, bare: true }, "go.file-back"],
  [{ code: "ArrowRight", alt: true, shift: true, bare: true }, "go.file-forward"],
  [letter("p", { alt: true, bare: true }), "view.preview-window"],
  [letter("n", { alt: true, bare: true }), "note.new"],
  [letter("s", { alt: true, bare: true }), "view.toggle-sidebar"],
  [letter("i", { alt: true, bare: true }), "view.toggle-inspector"],
  [{ code: "ArrowLeft", alt: true, bare: true }, "nav.back"],
  [{ code: "ArrowRight", alt: true, bare: true }, "nav.forward"],
  [letter("k", { alt: true, bare: true }), "help.shortcuts"],
  [{ code: "F11", bare: true }, "view.fullscreen"],
];

export const KEYMAP: readonly Binding[] = [...(isMac ? MAC : PC), ...COMMON];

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
  getModifierState?: (key: string) => boolean;
};

/** The produced character, lower-cased; named keys (arrows) have no character. */
function producedChar(e: KeyLike): string | undefined {
  return e.key && e.key.length === 1 ? e.key.toLowerCase() : undefined;
}

function modifiersMatch(c: Combo, e: KeyLike): boolean {
  if (isMac) return e.metaKey === !c.bare && (c.ctrl === undefined || c.ctrl === e.ctrlKey);
  return !e.metaKey && e.ctrlKey === !c.bare;
}

function comboMatches(c: Combo, e: KeyLike, char: string | undefined): boolean {
  if (!modifiersMatch(c, e)) return false;
  const charHit = c.key !== undefined && char === c.key;
  const codeHit = c.code !== undefined && c.code === e.code;
  if (!charHit && !codeHit) return false;
  // Character shortcuts ignore Shift/Option: they only produce the character on
  // this layout (US ⌘+ = ⇧⌘=, QWERTZ ⌘+ = ⌘+; QWERTZ ⌘[ = ⌥⌘5). Bindings with a
  // physical code pin the modifiers, so ⌘K and ⌥⌘K cannot shadow each other.
  if (charHit && c.code === undefined) return true;
  return !!c.shift === e.shiftKey && !!c.alt === e.altKey;
}

/** AltGr types a character; Windows may report it as Ctrl+Alt. Never a shortcut. */
function isAltGr(e: KeyLike): boolean {
  return !isMac && ((e.ctrlKey && e.altKey) || !!e.getModifierState?.("AltGraph"));
}

/** The action a keydown triggers, if any. */
export function matchShortcut(e: KeyLike): ActionId | undefined {
  if (isAltGr(e)) return undefined;
  const char = producedChar(e);
  for (const [c, id] of KEYMAP) {
    if (!comboMatches(c, e, char)) continue;
    if (c.outsideText && isTextTarget(e.target)) continue;
    return id;
  }
  return undefined;
}

// ── Display ──────────────────────────────────────────────────────────────────
/** Keys without a character of their own, and the zoom aliases (⌘= reads as ⌘+). */
const KEY_NAME: Record<string, string> = {
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  NumpadAdd: "+",
  NumpadSubtract: isMac ? "−" : "-",
  "=": "+",
  "-": isMac ? "−" : "-",
  _: isMac ? "−" : "-",
  Enter: isMac ? "↩" : "Enter",
  Tab: isMac ? "⇥" : "Tab",
  Backspace: isMac ? "⌫" : "Backspace",
};

function keyName(c: Combo): string {
  const key = c.key ?? c.code ?? "";
  if (KEY_NAME[key]) return KEY_NAME[key];
  if (/^[a-z]$/.test(key)) return key.toUpperCase();
  return key.replace(/^(Key|Digit)/, "");
}

/** The one shortcut formatter: `⇧⌘K` on the Mac, `Ctrl+Shift+K` elsewhere. */
export function comboLabel(c: Combo): string {
  if (isMac) return `${c.ctrl ? "⌃" : ""}${c.alt ? "⌥" : ""}${c.shift ? "⇧" : ""}${c.bare ? "" : "⌘"}${keyName(c)}`;
  const mods = [(c.ctrl || !c.bare) && "Ctrl", c.alt && "Alt", c.shift && "Shift"].filter(Boolean);
  return [...mods, keyName(c)].join("+");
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

/** Shortcuts a feature owns (editor, reader, sheets), written like the bound ones. */
export const KEY_LABELS = {
  mod: isMac ? "⌘" : "Ctrl",
  alt: isMac ? "⌥" : "Alt",
  enter: comboLabel({ key: "Enter", bare: true }),
  shiftEnter: comboLabel({ key: "Enter", shift: true, bare: true }),
  altEnter: comboLabel({ key: "Enter", alt: true, bare: true }),
  modEnter: comboLabel({ key: "Enter" }),
  tab: comboLabel({ key: "Tab", bare: true }),
  delete: comboLabel({ key: "Backspace", bare: true }),
  /** Finder's ⌘⌫, Explorer's Delete. */
  trash: isMac ? "⌘⌫" : "Delete",
  nextPaper: comboLabel({ key: "Tab", ctrl: true, bare: true }),
  prevPaper: comboLabel({ key: "Tab", ctrl: true, shift: true, bare: true }),
  zoomIn: comboLabel({ key: "+" }),
  zoomOut: comboLabel({ key: "-" }),
  cut: comboLabel({ key: "x" }),
  copy: comboLabel({ key: "c" }),
  paste: comboLabel({ key: "v" }),
  selectAll: comboLabel({ key: "a" }),
  undo: comboLabel({ key: "z" }),
  redo: isMac ? comboLabel({ key: "z", shift: true }) : comboLabel({ key: "y" }),
  bold: comboLabel({ key: "b" }),
  italic: comboLabel({ key: "i" }),
  figure: comboLabel({ key: "g", shift: true }),
  comment: comboLabel({ key: "/" }),
  quickFix: comboLabel({ key: "." }),
  spelling: comboLabel({ key: ";" }),
  headingFirst: comboLabel({ key: "1", alt: true, bare: !isMac }),
  headingLast: comboLabel({ key: "4", alt: true, bare: !isMac }),
  moveUp: comboLabel({ code: "ArrowUp", alt: true, bare: true }),
  moveDown: comboLabel({ code: "ArrowDown", alt: true, bare: true }),
} as const;

/** The primary modifier as `aria-keyshortcuts` spells it. */
export const ARIA_MOD = isMac ? "Meta" : "Control";

/** CodeMirror binding of a heading level: ⌥⌘1–4 on the Mac, Alt+1–4 elsewhere. */
export const headingKey = (level: number) => (isMac ? `Mod-Alt-${level}` : `Alt-${level}`);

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

/** Rows the Mac sheet does not list (artboard 16D). */
const pcOnly = (row: SheetRow): SheetRow[] => (isMac ? [] : [row]);

/** Two columns, top to bottom (artboard 12A). */
function sheetColumns(): ReadonlyArray<ReadonlyArray<SheetGroup>> {
  return [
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
          ...pcOnly({ id: "view.fullscreen", label: t("shell.shortcuts.row.fullScreen"), actions: ["view.fullscreen"] }),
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
          ...pcOnly({ id: "editor.undo-redo", label: t("shell.shortcuts.row.undoRedo"), keys: [KEY_LABELS.undo, KEY_LABELS.redo] }),
          { id: "editor.bold-italic", label: t("shell.shortcuts.row.boldItalic"), keys: [KEY_LABELS.bold, KEY_LABELS.italic] },
          {
            id: "editor.heading",
            label: t("shell.shortcuts.row.heading"),
            keys: [KEY_LABELS.headingFirst, "–", KEY_LABELS.headingLast],
          },
          { id: "editor.figure", label: t("shell.shortcuts.row.figure"), keys: [KEY_LABELS.figure] },
          { id: "editor.comment", label: t("shell.shortcuts.row.comment"), keys: [KEY_LABELS.comment] },
          { id: "editor.cite", label: t("shell.shortcuts.row.cite"), keys: ["@"] },
          { id: "editor.quick-fix", label: t("shell.shortcuts.row.quickFix"), keys: [KEY_LABELS.quickFix] },
          { id: "editor.spelling", label: t("shell.shortcuts.row.spelling"), keys: [KEY_LABELS.spelling] },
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
          { id: "reader.quick-look", label: t("shell.shortcuts.row.quickLook"), keys: isMac ? [KEY_LABELS.enter, "Space"] : [KEY_LABELS.enter] },
          {
            id: "view.zoom",
            label: t("shell.shortcuts.row.zoom"),
            actions: ["view.zoom-in", "view.zoom-out", "view.zoom-reset"],
          },
          {
            id: "reader.paper-step",
            label: t("shell.shortcuts.row.paperStep"),
            keys: [KEY_LABELS.nextPaper, KEY_LABELS.prevPaper],
          },
          { id: "reader.go-to-page", label: t("shell.shortcuts.row.goToPage"), keys: ["G"] },
          { id: "reader.highlight-color", label: t("shell.shortcuts.row.highlightColor"), keys: ["1", "–", "4"] },
          { id: "reader.note-quote", label: t("shell.shortcuts.row.noteQuote"), keys: ["N", "Q"] },
          {
            id: "reading.queue-move",
            label: t("shell.shortcuts.row.queueMove"),
            keys: [KEY_LABELS.moveUp, KEY_LABELS.moveDown],
          },
        ],
      },
    ],
  ];
}

const SHEET = sheetColumns();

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
  "block.insert": t("menu.block.insert"),
  "block.save": t("menu.block.save"),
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
  "view.fullscreen": t("shell.action.fullScreen"),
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
