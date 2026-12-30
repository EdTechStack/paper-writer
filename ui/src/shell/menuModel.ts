/**
 * What the app menu shows off the Mac (16C). Same action ids as the native Mac menu.
 * There is no menu bar: one button (`AppMenu.tsx`) opens these six submenus.
 */
import type { MenuEntry } from "~/components/Menu";
import { t } from "~/i18n";
import { hasHandler } from "./actions";
import type { ActionId } from "./keyboardMap";
import { router } from "./router";
import { KEY_LABELS, SHORTCUTS } from "./shortcuts";

type MenuId = "file" | "edit" | "view" | "go" | "window" | "help";
type Line = ActionId | "—";

export const APP_MENU: Readonly<Record<MenuId, readonly Line[]>> = {
  file: [
    "project.new", "project.open", "project.import-overleaf", "project.settings", "—",
    "library.add-paper", "note.new", "library.import-zotero", "—",
    "version.save", "history.compare-last", "history.restore", "backup.now", "export.pdf", "—",
    "settings.open", "—",
    "window.close", "app.quit",
  ],
  edit: [
    "edit.undo", "edit.redo", "—",
    "edit.cut", "edit.copy", "edit.paste", "edit.select-all", "—",
    "search.palette", "search.contextual", "—",
    "block.insert", "block.save",
  ],
  view: [
    "view.toggle-sidebar", "view.toggle-inspector", "—",
    "view.preview-window", "—",
    "view.zoom-in", "view.zoom-out", "view.zoom-reset", "—",
    "view.fullscreen",
  ],
  go: [
    "nav.back", "nav.forward", "—",
    "go.file-back", "go.file-forward", "go.quick-open", "—",
    "go.library", "go.reading", "go.notes", "go.manuscript", "go.frontmatter", "go.citations", "go.history", "go.export", "—",
    "go.all-projects",
  ],
  window: ["window.minimize", "window.maximize"],
  help: [
    "help.open", "—",
    "help.typst-basics", "help.latex-basics", "help.shortcuts", "—",
    "help.report-bug", "help.discussions", "—",
    "app.check-updates", "app.about",
  ],
};

/** Keys the system or the focused field handles, not `keyboardMap`. */
const SYSTEM_KEYS: Partial<Record<ActionId, string>> = {
  "edit.undo": KEY_LABELS.undo,
  "edit.redo": KEY_LABELS.redo,
  "edit.cut": KEY_LABELS.cut,
  "edit.copy": KEY_LABELS.copy,
  "edit.paste": KEY_LABELS.paste,
  "edit.select-all": KEY_LABELS.selectAll,
  "app.quit": "Alt+F4",
};

function projectOpen(): boolean {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader";
}

function entry(line: Line): MenuEntry {
  if (line === "—") return { kind: "separator" };
  return {
    id: line,
    label: t(`menu.${line}`),
    shortcut: SYSTEM_KEYS[line] ?? SHORTCUTS[line]?.split(" / ")[0],
    disabled: !hasHandler(line) || (line === "project.settings" && !projectOpen()),
  };
}

/** The menu as it is right now: actions nobody handles on this screen are greyed out. */
export function appMenuEntries(): MenuEntry[] {
  return (Object.keys(APP_MENU) as MenuId[]).map((id) => ({
    id,
    label: t(`menu.${id}`),
    submenu: APP_MENU[id].map(entry),
  }));
}
