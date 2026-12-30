/**
 * The keyboard map: the ONE list of commands (`COMMANDS`), their standard keys
 * as key text and the shortcut formatting. Issue 13: changeable commands use
 * `SHORTCUTS`/`KEY_LABELS` from `shortcuts.ts` (a Solid store); fixed keys and
 * the editor library's keys are locked entries here.
 */
import { t } from "~/i18n";
import { isMac, type Platform } from "~/lib/platform";
import type { ProjectView } from "./router";

/** The Edit menu off the Mac; each one presses its key in the focused field. */
export const EDIT_ACTIONS = ["undo", "redo", "cut", "copy", "paste", "select-all"] as const;
export type EditAction = (typeof EDIT_ACTIONS)[number];

export type ActionId =
  | "settings.open"
  | "project.settings"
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
  /** macOS ⌃ together with ⌘ (`true`), or explicitly without it (`false`). */
  ctrl?: boolean;
};

export type ShortcutGroup = "general" | "navigation" | "writing" | "research" | "history";

// ── Commands (Issue 13) ──────────────────────────────────────────────────────
/** Where a command works. Two commands meet when their places are equal or one is `everywhere`; `editor` and `notes` never meet. */
export type CommandPlace = "everywhere" | "editor" | "notes" | "reader" | "history";
export type CommandGroup = ShortcutGroup;
export type CommandDefaults = Partial<Record<Platform, readonly string[]>>;

export type Command = {
  id: string;
  label: string;
  /** Short name on the keyboard picture; at most about 11 characters. */
  short: string;
  group: CommandGroup;
  place: CommandPlace;
  /** Standard keys per platform as key text (`mod+shift+e`); empty = no standard key. */
  defaults: CommandDefaults;
  /** Fixed key: shown in the list and on the keyboard, never changed. */
  locked?: boolean;
  /** Mac only: extra ⌃ must not be held (the dev Perf HUD is ⌃⌥⌘P). */
  exactCtrl?: boolean;
  /** Mac only: these standard keys match only outside text fields and the editor (⌘← / ⌘→). */
  outsideText?: CommandDefaults;
};

const on = (mac: readonly string[] = [], pc: readonly string[] = []): CommandDefaults => ({
  mac,
  windows: pc,
  linux: pc,
});
const pcDefaults = (keys: readonly string[]): CommandDefaults => on([], keys);
const macDefaults = (keys: readonly string[]): CommandDefaults => on(keys, []);
const both = (keys: readonly string[]): CommandDefaults => on(keys, keys);
const none = (): CommandDefaults => on();

/** Every command of the app, the editor, the reader and History. The one key map. */
export const COMMANDS: readonly Command[] = [
  // ── General ────────────────────────────────────────────────────────────────
  { id: "search.palette", label: t("shell.shortcuts.row.searchEverything"), short: "Search", group: "general", place: "everywhere", defaults: both(["mod+k"]) },
  { id: "search.contextual", label: t("shell.shortcuts.row.find"), short: "Find", group: "general", place: "everywhere", defaults: both(["mod+f"]) },
  { id: "project.new", label: t("shell.shortcuts.row.newProject"), short: "New project", group: "general", place: "everywhere", defaults: both(["mod+shift+n"]) },
  { id: "project.open", label: t("shell.shortcuts.row.open"), short: "Open", group: "general", place: "everywhere", defaults: both(["mod+o"]) },
  { id: "project.import-overleaf", label: t("menu.project.import-overleaf"), short: "Overleaf", group: "general", place: "everywhere", defaults: none() },
  { id: "settings.open", label: t("shell.shortcuts.row.settings"), short: "Settings", group: "general", place: "everywhere", defaults: both(["mod+,"]) },
  { id: "project.settings", label: t("menu.project.settings"), short: "Project", group: "general", place: "everywhere", defaults: none() },
  { id: "help.shortcuts", label: t("shell.shortcuts.row.shortcuts"), short: "Shortcuts", group: "general", place: "everywhere", defaults: on(["mod+alt+k"], ["alt+k"]) },
  { id: "window.close", label: t("shell.shortcuts.row.close"), short: "Close", group: "general", place: "everywhere", defaults: both(["mod+w"]) },
  { id: "app.check-updates", label: t("menu.app.check-updates"), short: "Updates", group: "general", place: "everywhere", defaults: none() },
  { id: "app.about", label: t("menu.app.about"), short: "About", group: "general", place: "everywhere", defaults: none() },
  { id: "help.open", label: t("menu.help.open"), short: "Help", group: "general", place: "everywhere", defaults: none() },
  { id: "help.typst-basics", label: t("menu.help.typst-basics"), short: "Typst help", group: "general", place: "everywhere", defaults: none() },
  { id: "help.latex-basics", label: t("menu.help.latex-basics"), short: "LaTeX help", group: "general", place: "everywhere", defaults: none() },
  { id: "help.report-bug", label: t("menu.help.report-bug"), short: "Report bug", group: "general", place: "everywhere", defaults: none() },
  { id: "help.discussions", label: t("menu.help.discussions"), short: "Discuss", group: "general", place: "everywhere", defaults: none() },

  // ── Navigation ─────────────────────────────────────────────────────────────
  { id: "nav.back", label: t("shell.action.back"), short: "Back", group: "navigation", place: "everywhere", defaults: on(["mod+["], ["alt+left"]) },
  { id: "nav.forward", label: t("shell.action.forward"), short: "Forward", group: "navigation", place: "everywhere", defaults: on(["mod+]"], ["alt+right"]) },
  {
    id: "go.file-back", label: t("shell.action.fileBack"), short: "File ←", group: "navigation", place: "everywhere",
    defaults: on(["mod+ctrl+left"], ["alt+shift+left"]), outsideText: { mac: ["mod+left"] },
  },
  {
    id: "go.file-forward", label: t("shell.action.fileForward"), short: "File →", group: "navigation", place: "everywhere",
    defaults: on(["mod+ctrl+right"], ["alt+shift+right"]), outsideText: { mac: ["mod+right"] },
  },
  { id: "go.quick-open", label: t("shell.action.quickOpen"), short: "Quickly", group: "navigation", place: "everywhere", defaults: both(["mod+p"]) },
  { id: "go.library", label: t("shell.nav.library"), short: "Library", group: "navigation", place: "everywhere", defaults: both(["mod+1"]) },
  { id: "go.reading", label: t("shell.nav.reading"), short: "Reading", group: "navigation", place: "everywhere", defaults: both(["mod+2"]) },
  { id: "go.notes", label: t("shell.nav.notes"), short: "Notes", group: "navigation", place: "everywhere", defaults: both(["mod+3"]) },
  { id: "go.manuscript", label: t("shell.nav.manuscript"), short: "Manuscript", group: "navigation", place: "everywhere", defaults: both(["mod+4"]) },
  { id: "go.frontmatter", label: t("shell.nav.frontmatter"), short: "Document", group: "navigation", place: "everywhere", defaults: both(["mod+5"]) },
  { id: "go.citations", label: t("shell.nav.citations"), short: "Citations", group: "navigation", place: "everywhere", defaults: both(["mod+6"]) },
  { id: "go.history", label: t("shell.nav.history"), short: "History", group: "navigation", place: "everywhere", defaults: both(["mod+7"]) },
  { id: "go.export", label: t("shell.nav.export"), short: "Export", group: "navigation", place: "everywhere", defaults: both(["mod+8"]) },
  { id: "go.all-projects", label: t("shell.action.allProjects"), short: "Projects", group: "navigation", place: "everywhere", defaults: both(["mod+shift+p"]) },
  { id: "view.toggle-sidebar", label: t("shell.shortcuts.row.sidebar"), short: "Sidebar", group: "navigation", place: "everywhere", defaults: on(["mod+alt+s"], ["alt+s"]) },
  { id: "view.toggle-inspector", label: t("shell.shortcuts.row.inspector"), short: "Inspector", group: "navigation", place: "everywhere", defaults: on(["mod+alt+i"], ["alt+i"]) },
  { id: "view.preview-window", label: t("shell.shortcuts.row.previewWindow"), short: "Preview", group: "navigation", place: "everywhere", defaults: on(["mod+alt+p"], ["alt+p"]), exactCtrl: true },
  { id: "view.fullscreen", label: t("shell.shortcuts.row.fullScreen"), short: "Full screen", group: "navigation", place: "everywhere", defaults: pcDefaults(["f11"]) },

  // ── Writing ────────────────────────────────────────────────────────────────
  { id: "export.pdf", label: t("shell.shortcuts.row.exportPdf"), short: "Export", group: "writing", place: "everywhere", defaults: both(["mod+shift+e"]) },
  { id: "editor.bold", label: t("shell.command.bold"), short: "Bold", group: "writing", place: "editor", defaults: both(["mod+b"]) },
  { id: "editor.italic", label: t("shell.command.italic"), short: "Italic", group: "writing", place: "editor", defaults: both(["mod+i"]) },
  { id: "editor.heading-1", label: t("shell.command.heading1"), short: "Heading 1", group: "writing", place: "editor", defaults: on(["mod+alt+1"], ["alt+1"]) },
  { id: "editor.heading-2", label: t("shell.command.heading2"), short: "Heading 2", group: "writing", place: "editor", defaults: on(["mod+alt+2"], ["alt+2"]) },
  { id: "editor.heading-3", label: t("shell.command.heading3"), short: "Heading 3", group: "writing", place: "editor", defaults: on(["mod+alt+3"], ["alt+3"]) },
  { id: "editor.heading-4", label: t("shell.command.heading4"), short: "Heading 4", group: "writing", place: "editor", defaults: on(["mod+alt+4"], ["alt+4"]) },
  { id: "editor.figure", label: t("shell.shortcuts.row.figure"), short: "Figure", group: "writing", place: "editor", defaults: both(["mod+shift+g"]) },
  { id: "editor.comment", label: t("shell.shortcuts.row.comment"), short: "Comment", group: "writing", place: "editor", defaults: both(["mod+/"]) },
  { id: "editor.quick-fix", label: t("shell.shortcuts.row.quickFix"), short: "Quick fix", group: "writing", place: "editor", defaults: both(["mod+."]) },
  { id: "editor.spelling", label: t("shell.shortcuts.row.spelling"), short: "Spelling", group: "writing", place: "editor", defaults: both(["mod+;"]) },
  { id: "editor.definition", label: t("shell.shortcuts.row.definition"), short: "Definition", group: "writing", place: "editor", defaults: both(["f12"]) },
  { id: "block.insert", label: t("menu.block.insert"), short: "Add block", group: "writing", place: "everywhere", defaults: none() },
  { id: "block.save", label: t("menu.block.save"), short: "Save block", group: "writing", place: "everywhere", defaults: none() },

  // ── Research ───────────────────────────────────────────────────────────────
  { id: "library.add-paper", label: t("shell.shortcuts.row.addPaper"), short: "Add paper", group: "research", place: "everywhere", defaults: both(["mod+shift+a"]) },
  { id: "library.import-zotero", label: t("menu.library.import-zotero"), short: "Zotero", group: "research", place: "everywhere", defaults: none() },
  { id: "note.new", label: t("shell.shortcuts.row.newNote"), short: "New note", group: "research", place: "everywhere", defaults: on(["mod+alt+n"], ["alt+n"]) },
  { id: "view.zoom-in", label: t("shell.action.zoomIn"), short: "Zoom in", group: "research", place: "everywhere", defaults: both(["mod++", "mod+=", "mod+numpadadd"]) },
  { id: "view.zoom-out", label: t("shell.action.zoomOut"), short: "Zoom out", group: "research", place: "everywhere", defaults: both(["mod+-", "mod+_", "mod+numpadsubtract"]) },
  { id: "view.zoom-reset", label: t("shell.action.actualSize"), short: "100 %", group: "research", place: "everywhere", defaults: both(["mod+0"]) },
  { id: "reader.go-to-page", label: t("shell.shortcuts.row.goToPage"), short: "Page", group: "research", place: "reader", defaults: both(["g"]) },
  { id: "reader.note", label: t("shell.command.readerNote"), short: "Note", group: "research", place: "reader", defaults: both(["n"]) },
  { id: "reader.quote", label: t("shell.command.readerQuote"), short: "Quote", group: "research", place: "reader", defaults: both(["q"]) },
  { id: "reader.highlight-1", label: t("shell.command.highlightYellow"), short: "Color 1", group: "research", place: "reader", defaults: both(["1"]) },
  { id: "reader.highlight-2", label: t("shell.command.highlightGreen"), short: "Color 2", group: "research", place: "reader", defaults: both(["2"]) },
  { id: "reader.highlight-3", label: t("shell.command.highlightBlue"), short: "Color 3", group: "research", place: "reader", defaults: both(["3"]) },
  { id: "reader.highlight-4", label: t("shell.command.highlightPink"), short: "Color 4", group: "research", place: "reader", defaults: both(["4"]) },
  { id: "reader.next-paper", label: t("shell.command.nextPaper"), short: "Next paper", group: "research", place: "reader", defaults: on(["ctrl+tab"], ["mod+tab"]) },
  { id: "reader.previous-paper", label: t("shell.command.previousPaper"), short: "Prev paper", group: "research", place: "reader", defaults: on(["ctrl+shift+tab"], ["mod+shift+tab"]) },
  { id: "reading.move-up", label: t("shell.command.moveUpQueue"), short: "Move up", group: "research", place: "reader", defaults: both(["alt+up"]) },
  { id: "reading.move-down", label: t("shell.command.moveDownQueue"), short: "Move down", group: "research", place: "reader", defaults: both(["alt+down"]) },

  // ── History ────────────────────────────────────────────────────────────────
  { id: "version.save", label: t("shell.shortcuts.row.saveMilestone"), short: "Milestone", group: "history", place: "everywhere", defaults: both(["mod+s"]) },
  { id: "backup.now", label: t("shell.action.backupNow"), short: "Back up", group: "history", place: "everywhere", defaults: none() },
  { id: "history.compare-last", label: t("shell.action.compareLast"), short: "Compare", group: "history", place: "everywhere", defaults: none() },
  { id: "history.restore", label: t("shell.command.restoreVersion"), short: "Restore", group: "history", place: "everywhere", defaults: none() },
  { id: "history.next-change", label: t("shell.command.nextChange"), short: "Next change", group: "history", place: "history", defaults: both(["j"]) },
  { id: "history.previous-change", label: t("shell.command.previousChange"), short: "Prev change", group: "history", place: "history", defaults: both(["k"]) },

  // ── Fixed: typing keys ─────────────────────────────────────────────────────
  { id: "key.enter", label: t("shell.command.newLine"), short: "New line", group: "general", place: "everywhere", defaults: both(["enter", "shift+enter"]), locked: true },
  { id: "key.tab", label: t("shell.command.tabKey"), short: "Tab", group: "general", place: "everywhere", defaults: both(["tab", "shift+tab"]), locked: true },
  { id: "key.escape", label: t("shell.command.escapeKey"), short: "Esc", group: "general", place: "everywhere", defaults: both(["escape"]), locked: true },
  { id: "key.backspace", label: t("shell.command.backspaceKey"), short: "Delete", group: "general", place: "everywhere", defaults: on(["backspace", "shift+backspace", "ctrl+h"], ["backspace", "shift+backspace"]), locked: true },
  { id: "key.delete", label: t("shell.command.deleteKey"), short: "Del →", group: "general", place: "everywhere", defaults: on(["delete", "ctrl+d"], ["delete"]), locked: true },
  { id: "key.space", label: t("shell.command.spaceKey"), short: "Space", group: "general", place: "everywhere", defaults: both(["space"]), locked: true },
  { id: "key.left", label: t("shell.command.moveLeft"), short: "Left", group: "general", place: "everywhere", defaults: on(["left", "ctrl+b"], ["left"]), locked: true },
  { id: "key.right", label: t("shell.command.moveRight"), short: "Right", group: "general", place: "everywhere", defaults: on(["right", "ctrl+f"], ["right"]), locked: true },
  { id: "key.up", label: t("shell.command.moveUp"), short: "Up", group: "general", place: "everywhere", defaults: on(["up", "ctrl+p"], ["up"]), locked: true },
  { id: "key.down", label: t("shell.command.moveDown"), short: "Down", group: "general", place: "everywhere", defaults: on(["down", "ctrl+n"], ["down"]), locked: true },
  { id: "key.home", label: t("shell.command.lineStart"), short: "Start", group: "general", place: "everywhere", defaults: on(["home", "ctrl+a"], ["home"]), locked: true },
  { id: "key.end", label: t("shell.command.lineEnd"), short: "End", group: "general", place: "everywhere", defaults: on(["end", "ctrl+e"], ["end"]), locked: true },
  { id: "key.pageup", label: t("shell.command.pageUp"), short: "Page up", group: "general", place: "everywhere", defaults: both(["pageup"]), locked: true },
  { id: "key.pagedown", label: t("shell.command.pageDown"), short: "Page down", group: "general", place: "everywhere", defaults: on(["pagedown", "ctrl+v"], ["pagedown"]), locked: true },
  { id: "editor.cite", label: t("shell.shortcuts.row.cite"), short: "Cite", group: "writing", place: "editor", defaults: both(["@"]), locked: true },
  { id: "reader.quick-look", label: t("shell.shortcuts.row.quickLook"), short: "Open", group: "research", place: "reader", defaults: on(["enter", "space"], ["enter"]), locked: true },

  // ── Fixed: standard editing ────────────────────────────────────────────────
  { id: "edit.undo", label: t("menu.edit.undo"), short: "Undo", group: "general", place: "everywhere", defaults: both(["mod+z"]), locked: true },
  { id: "edit.redo", label: t("menu.edit.redo"), short: "Redo", group: "general", place: "everywhere", defaults: on(["mod+shift+z"], ["mod+y", "mod+shift+z"]), locked: true },
  { id: "edit.cut", label: t("menu.edit.cut"), short: "Cut", group: "general", place: "everywhere", defaults: both(["mod+x"]), locked: true },
  { id: "edit.copy", label: t("menu.edit.copy"), short: "Copy", group: "general", place: "everywhere", defaults: both(["mod+c"]), locked: true },
  { id: "edit.paste", label: t("menu.edit.paste"), short: "Paste", group: "general", place: "everywhere", defaults: both(["mod+v"]), locked: true },
  { id: "edit.paste-plain", label: t("shell.command.pastePlain"), short: "Paste plain", group: "general", place: "everywhere", defaults: both(["mod+shift+v"]), locked: true },
  { id: "edit.select-all", label: t("menu.edit.select-all"), short: "All", group: "general", place: "everywhere", defaults: both(["mod+a"]), locked: true },

  // ── Fixed: system keys ─────────────────────────────────────────────────────
  { id: "app.quit", label: t("shell.command.quit"), short: "Quit", group: "general", place: "everywhere", defaults: on(["mod+q"], ["alt+f4"]), locked: true },
  { id: "app.hide", label: t("shell.command.hide"), short: "Hide", group: "general", place: "everywhere", defaults: macDefaults(["mod+h"]), locked: true },
  { id: "system.switch-app", label: t("shell.command.switchApp"), short: "Switch app", group: "general", place: "everywhere", defaults: on(["mod+tab"], ["alt+tab"]), locked: true },
  { id: "system.screenshot", label: t("shell.command.screenshot"), short: "Screenshot", group: "general", place: "everywhere", defaults: macDefaults(["mod+shift+3", "mod+shift+4", "mod+shift+5"]), locked: true },
  { id: "system.log-out", label: t("shell.command.logOut"), short: "Log out", group: "general", place: "everywhere", defaults: macDefaults(["mod+shift+q"]), locked: true },
  { id: "window.minimize", label: t("shell.command.minimize"), short: "Minimize", group: "general", place: "everywhere", defaults: macDefaults(["mod+m"]), locked: true },
  { id: "window.maximize", label: t("shell.command.maximize"), short: "Maximize", group: "general", place: "everywhere", defaults: none(), locked: true },

  // ── Fixed: editor library (CodeMirror keymaps, per system) ─────────────────
  { id: "cm.previous-token", label: t("shell.command.previousToken"), short: "Token ←", group: "writing", place: "editor", defaults: macDefaults(["ctrl+left", "ctrl+shift+left"]), locked: true },
  { id: "cm.next-token", label: t("shell.command.nextToken"), short: "Token →", group: "writing", place: "editor", defaults: macDefaults(["ctrl+right", "ctrl+shift+right"]), locked: true },
  { id: "cm.word-left", label: t("shell.command.wordLeft"), short: "Word left", group: "writing", place: "editor", defaults: on(["alt+left", "alt+shift+left"], ["mod+left", "mod+shift+left"]), locked: true },
  { id: "cm.word-right", label: t("shell.command.wordRight"), short: "Word right", group: "writing", place: "editor", defaults: on(["alt+right", "alt+shift+right"], ["mod+right", "mod+shift+right"]), locked: true },
  { id: "cm.move-line-up", label: t("shell.command.moveLineUp"), short: "Move up", group: "writing", place: "editor", defaults: both(["alt+up"]), locked: true },
  { id: "cm.move-line-down", label: t("shell.command.moveLineDown"), short: "Move down", group: "writing", place: "editor", defaults: both(["alt+down"]), locked: true },
  { id: "cm.copy-line-up", label: t("shell.command.copyLineUp"), short: "Copy up", group: "writing", place: "editor", defaults: both(["alt+shift+up"]), locked: true },
  { id: "cm.copy-line-down", label: t("shell.command.copyLineDown"), short: "Copy down", group: "writing", place: "editor", defaults: both(["alt+shift+down"]), locked: true },
  { id: "cm.add-cursor-above", label: t("shell.command.addCursorAbove"), short: "Cursor up", group: "writing", place: "editor", defaults: macDefaults(["mod+alt+up"]), locked: true },
  { id: "cm.add-cursor-below", label: t("shell.command.addCursorBelow"), short: "Cursor down", group: "writing", place: "editor", defaults: macDefaults(["mod+alt+down"]), locked: true },
  { id: "cm.indent-less", label: t("shell.command.indentLess"), short: "Outdent", group: "writing", place: "editor", defaults: pcDefaults(["mod+["]), locked: true },
  { id: "cm.indent-more", label: t("shell.command.indentMore"), short: "Indent", group: "writing", place: "editor", defaults: pcDefaults(["mod+]"]), locked: true },
  { id: "cm.select-line", label: t("shell.command.selectLine"), short: "Select line", group: "writing", place: "editor", defaults: on(["ctrl+l"], ["alt+l"]), locked: true },
  { id: "cm.indent-selection", label: t("shell.command.indentSelection"), short: "Indent", group: "writing", place: "editor", defaults: macDefaults(["mod+alt+\\"]), locked: true },
  { id: "cm.delete-line", label: t("shell.command.deleteLine"), short: "Delete line", group: "writing", place: "editor", defaults: both(["mod+shift+k"]), locked: true },
  { id: "cm.matching-bracket", label: t("shell.command.matchingBracket"), short: "Bracket", group: "writing", place: "editor", defaults: both(["mod+shift+\\"]), locked: true },
  { id: "cm.block-comment", label: t("shell.command.blockComment"), short: "Block", group: "writing", place: "editor", defaults: on(["ctrl+shift+a"], ["alt+shift+a"]), locked: true },
  { id: "cm.tab-focus-mode", label: t("shell.command.tabFocusMode"), short: "Tab focus", group: "writing", place: "editor", defaults: on(["alt+shift+m"], ["mod+m"]), locked: true },
  { id: "cm.insert-blank-line", label: t("shell.command.insertLineAbove"), short: "New line", group: "writing", place: "editor", defaults: both(["mod+enter"]), locked: true },
  { id: "cm.delete-word", label: t("shell.command.deleteWord"), short: "Delete word", group: "writing", place: "editor", defaults: on(["alt+backspace", "alt+delete", "ctrl+alt+h"], ["mod+backspace", "mod+delete"]), locked: true },
  { id: "cm.delete-to-start", label: t("shell.command.deleteToStart"), short: "Del start", group: "writing", place: "editor", defaults: macDefaults(["mod+backspace"]), locked: true },
  { id: "cm.delete-to-end", label: t("shell.command.deleteToEnd"), short: "Del end", group: "writing", place: "editor", defaults: macDefaults(["mod+delete", "ctrl+k"]), locked: true },
  { id: "cm.find-next", label: t("shell.command.findNext"), short: "Find next", group: "writing", place: "editor", defaults: both(["f3", "mod+g"]), locked: true },
  { id: "cm.find-previous", label: t("shell.command.findPrevious"), short: "Prev match", group: "writing", place: "editor", defaults: both(["shift+f3"]), locked: true },
  { id: "cm.all-matches", label: t("shell.command.allMatches"), short: "All matches", group: "writing", place: "editor", defaults: both(["mod+shift+l"]), locked: true },
  { id: "cm.go-to-line", label: t("shell.command.goToLine"), short: "Go to line", group: "writing", place: "editor", defaults: macDefaults(["mod+alt+g"]), locked: true },
  { id: "cm.next-match", label: t("shell.command.nextMatch"), short: "Next match", group: "writing", place: "editor", defaults: both(["mod+d"]), locked: true },
  { id: "cm.undo-select", label: t("shell.command.undoSelect"), short: "Undo select", group: "writing", place: "editor", defaults: both(["mod+u"]), locked: true },
  { id: "cm.redo-select", label: t("shell.command.redoSelect"), short: "Redo select", group: "writing", place: "editor", defaults: on(["mod+shift+u"], ["alt+u"]), locked: true },
  { id: "cm.line-start", label: t("shell.command.lineStart"), short: "Line start", group: "writing", place: "editor", defaults: macDefaults(["mod+left", "mod+shift+left"]), locked: true },
  { id: "cm.line-end", label: t("shell.command.lineEnd"), short: "Line end", group: "writing", place: "editor", defaults: macDefaults(["mod+right", "mod+shift+right"]), locked: true },
  { id: "cm.doc-start", label: t("shell.command.docStart"), short: "Doc start", group: "writing", place: "editor", defaults: on(["mod+up", "mod+shift+up", "mod+home", "mod+shift+home"], ["mod+home", "mod+shift+home"]), locked: true },
  { id: "cm.doc-end", label: t("shell.command.docEnd"), short: "Doc end", group: "writing", place: "editor", defaults: on(["mod+down", "mod+shift+down", "mod+end", "mod+shift+end"], ["mod+end", "mod+shift+end"]), locked: true },
  { id: "cm.scroll-up", label: t("shell.command.scrollUp"), short: "Scroll up", group: "writing", place: "editor", defaults: macDefaults(["ctrl+up"]), locked: true },
  { id: "cm.scroll-down", label: t("shell.command.scrollDown"), short: "Scroll down", group: "writing", place: "editor", defaults: macDefaults(["ctrl+down"]), locked: true },
  { id: "cm.select-left", label: t("shell.command.selectLeft"), short: "Sel left", group: "writing", place: "editor", defaults: on(["shift+left", "ctrl+shift+b"], ["shift+left"]), locked: true },
  { id: "cm.select-right", label: t("shell.command.selectRight"), short: "Sel right", group: "writing", place: "editor", defaults: on(["shift+right", "ctrl+shift+f"], ["shift+right"]), locked: true },
  { id: "cm.select-up", label: t("shell.command.selectUp"), short: "Sel up", group: "writing", place: "editor", defaults: on(["shift+up", "ctrl+shift+p"], ["shift+up"]), locked: true },
  { id: "cm.select-down", label: t("shell.command.selectDown"), short: "Sel down", group: "writing", place: "editor", defaults: on(["shift+down", "ctrl+shift+n"], ["shift+down"]), locked: true },
  { id: "cm.select-page-up", label: t("shell.command.selectPageUp"), short: "Sel page ↑", group: "writing", place: "editor", defaults: on(["shift+pageup", "ctrl+shift+up"], ["shift+pageup"]), locked: true },
  { id: "cm.select-page-down", label: t("shell.command.selectPageDown"), short: "Sel page ↓", group: "writing", place: "editor", defaults: on(["shift+pagedown", "ctrl+shift+down"], ["shift+pagedown"]), locked: true },
  { id: "cm.select-line-start", label: t("shell.command.selectLineStart"), short: "Sel line ←", group: "writing", place: "editor", defaults: both(["shift+home"]), locked: true },
  { id: "cm.select-line-end", label: t("shell.command.selectLineEnd"), short: "Sel line →", group: "writing", place: "editor", defaults: on(["shift+end", "ctrl+shift+e"], ["shift+end"]), locked: true },
  { id: "cm.split-line", label: t("shell.command.splitLine"), short: "Split", group: "writing", place: "editor", defaults: macDefaults(["ctrl+o"]), locked: true },
  { id: "cm.transpose", label: t("shell.command.transposeChars"), short: "Swap chars", group: "writing", place: "editor", defaults: macDefaults(["ctrl+t"]), locked: true },
  { id: "cm.start-completion", label: t("shell.command.startCompletion"), short: "Complete", group: "writing", place: "editor", defaults: on(["ctrl+space", "alt+`", "alt+i"], ["mod+space"]), locked: true },
  { id: "system.spotlight", label: t("shell.command.spotlight"), short: "Spotlight", group: "general", place: "everywhere", defaults: macDefaults(["mod+space"]), locked: true },
  { id: "cm.fold", label: t("shell.command.foldCode"), short: "Fold", group: "writing", place: "editor", defaults: on(["mod+alt+["], ["mod+shift+["]), locked: true },
  { id: "cm.unfold", label: t("shell.command.unfoldCode"), short: "Unfold", group: "writing", place: "editor", defaults: on(["mod+alt+]"], ["mod+shift+]"]), locked: true },
  { id: "cm.fold-all", label: t("shell.command.foldAll"), short: "Fold all", group: "writing", place: "editor", defaults: macDefaults(["ctrl+alt+["]), locked: true },
  { id: "cm.unfold-all", label: t("shell.command.unfoldAll"), short: "Unfold all", group: "writing", place: "editor", defaults: macDefaults(["ctrl+alt+]"]), locked: true },
];

export type CommandId = string;
export const COMMAND_BY_ID: ReadonlyMap<string, Command> = new Map<string, Command>(COMMANDS.map((c) => [c.id, c as Command] as const));

/** Focus is in something that edits text (inputs, CodeMirror, contenteditable). */
export function isTextTarget(target: EventTarget | null | undefined): boolean {
  const el = target as Element | null | undefined;
  if (!el || typeof el.closest !== "function") return false;
  return !!el.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"], .cm-editor');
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

/** Platform labels used by the reactive KEY_LABELS in shortcuts.ts. */
export const MOD_LABEL = isMac ? "⌘" : "Ctrl";
export const ALT_LABEL = isMac ? "⌥" : "Alt";
export const TRASH_LABEL = isMac ? "⌘⌫" : "Delete";

/** The primary modifier as `aria-keyshortcuts` spells it. */
export const ARIA_MOD = isMac ? "Meta" : "Control";

const ACTION_LABEL: Record<string, string> = {
  "settings.open": t("shell.action.settings"),
  "project.settings": t("menu.project.settings"),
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
