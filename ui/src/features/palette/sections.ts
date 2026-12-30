/**
 * ⌘K palette sections (00F). Each `PaletteItem.section` value maps to a spec:
 * its eyebrow, display order, optional custom row, and how Enter runs an item.
 * Issue 1 registers ACTIONS and PROJECTS; Issue 3 adds PAPERS, HIGHLIGHTS,
 * NOTES and MANUSCRIPT (with custom rows: serif quote, code line, …):
 *
 *   registerPaletteSection({ id: "papers", label: "Papers", order: 20, Row: PaperRow, run: (item) => openPaper(item) });
 */
import type { Component } from "solid-js";
import { call, commands, type PaletteItem } from "~/ipc/client";
import { dispatch } from "~/shell/actions";
import { router } from "~/shell/router";

export type RunOptions = {
  /** ⌘↩ "open in the editor" (Issue 2b: no tabs). */
  inEditor: boolean;
};

export type PaletteRowProps = {
  item: PaletteItem;
  selected: boolean;
};

export type PaletteSectionSpec = {
  /** Matches `PaletteItem.section` (Rust `PaletteSection`, kebab-case). */
  id: string;
  /** Eyebrow text (rendered uppercase). */
  label: string;
  /** Lower = higher in the list (00F: Papers 20, Highlights 30, Notes 40, Manuscript 50, Projects 60, Actions 90). */
  order: number;
  /** Custom row; default = icon + title (+ subtitle) + shortcut. */
  Row?: Component<PaletteRowProps>;
  /** Trailing hint on the selected row ("Open ↩"). */
  enterLabel?: string;
  run: (item: PaletteItem, opts: RunOptions) => void;
};

const sections = new Map<string, PaletteSectionSpec>();

export function registerPaletteSection(spec: PaletteSectionSpec) {
  sections.set(spec.id, spec);
}

export function paletteSection(id: string): PaletteSectionSpec | undefined {
  return sections.get(id);
}

export function sectionOrder(id: string): number {
  return sections.get(id)?.order ?? 1000;
}

export const ACTION_PREFIX = "action:";
export const PROJECT_PREFIX = "project:";
export const PROJECT_SETTINGS_ACTION = `${ACTION_PREFIX}project.settings`;

/** "Project Settings…" is absent from ⌘K while no project is open (review C12). */
export function paletteItemVisible(id: string, hasOpenProject: boolean): boolean {
  return hasOpenProject || id !== PROJECT_SETTINGS_ACTION;
}

/**
 * Palette actions that are not (yet) global UI actions in `~/shell/actions`.
 * `go.templates` exists in the Rust palette but has no menu/shortcut.
 */
const EXTRA_ACTIONS: Record<string, () => void> = {
  "go.templates": () => router.navigate({ kind: "templates" }),
};

/** `action:project.new` → `dispatch("project.new")` (same path as menu + shortcut). */
export function runAction(item: Pick<PaletteItem, "id">) {
  if (!item.id.startsWith(ACTION_PREFIX)) return;
  const id = item.id.slice(ACTION_PREFIX.length);
  const extra = EXTRA_ACTIONS[id];
  if (extra) extra();
  else dispatch(id, "ui");
}

/** Route helper for the palette filter: is a project open right now? */
export function paletteHasOpenProject(): boolean {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader";
}

/** `project:<ulid>` → open the project (Manuscript, as on launch). */
export function runProject(item: Pick<PaletteItem, "id">) {
  if (!item.id.startsWith(PROJECT_PREFIX)) return;
  const projectId = item.id.slice(PROJECT_PREFIX.length);
  // Touch last_opened in the background; navigation never waits on IPC.
  void call(commands.projectsOpen(projectId));
  router.navigate({ kind: "project", projectId, view: "manuscript" });
}

registerPaletteSection({ id: "projects", label: "Projects", order: 60, enterLabel: "Open", run: runProject });
registerPaletteSection({ id: "actions", label: "Actions", order: 90, enterLabel: "Run", run: runAction });

/** Run any item through its section (falls back to the id prefix). */
export function runPaletteItem(item: PaletteItem, opts: RunOptions = { inEditor: false }) {
  const spec = sections.get(item.section);
  if (spec) spec.run(item, opts);
  else if (item.id.startsWith(ACTION_PREFIX)) runAction(item);
  else if (item.id.startsWith(PROJECT_PREFIX)) runProject(item);
}

export type PaletteGroup = { section: string; label: string; items: PaletteItem[] };

/** Group ranked items by section (registry order), keeping rank order inside a group. */
export function groupItems(items: readonly PaletteItem[]): PaletteGroup[] {
  const groups = new Map<string, PaletteGroup>();
  for (const it of items) {
    let g = groups.get(it.section);
    if (!g) {
      g = { section: it.section, label: sections.get(it.section)?.label ?? it.section, items: [] };
      groups.set(it.section, g);
    }
    g.items.push(it);
  }
  return [...groups.values()].sort((a, b) => sectionOrder(a.section) - sectionOrder(b.section));
}
