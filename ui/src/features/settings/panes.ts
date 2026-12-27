/**
 * Settings panes (Issue 13 §4, boards 20H–20M): two groups, "All projects"
 * (settings.toml on this computer) and "This project" (thesis.toml, travels
 * with the project). Each page belongs to exactly one group; a project page is
 * only selectable while a project is open.
 */
import { createSignal, type Component } from "solid-js";
import type { IconComponent } from "~/design/icons";
import { ExportAlt, GearGeneral, PencilAlt, Person, QuoteAlt } from "~/design/icons";
import { computer } from "~/lib/platform";
import { LatexIcon } from "./panes/LatexIcon";
import { BackupIcon, NewProjectsIcon, ProjectIcon, ShortcutsIcon, WritingIcon } from "./navIcons";

export type PaneId =
  | "general"
  | "new-projects"
  | "editor"
  | "shortcuts"
  | "citations"
  | "latex"
  | "export"
  | "account"
  | "project"
  | "project-writing"
  | "project-backup";

export type PaneGroup = "all" | "project";

export type PaneSpec = {
  id: PaneId;
  label: string;
  icon: IconComponent;
  group: PaneGroup;
  /** Content header: title 22/700 + scope line. */
  title: string;
  /** Second line under the scope line (20H "Existing projects don’t change."). */
  hint?: string;
  component?: Component;
};

export const ALL_PANES: readonly PaneId[] = [
  "general",
  "new-projects",
  "editor",
  "shortcuts",
  "citations",
  "latex",
  "export",
  "account",
];
export const PROJECT_PANES: readonly PaneId[] = ["project", "project-writing", "project-backup"];
export const PANE_ORDER: readonly PaneId[] = [...ALL_PANES, ...PROJECT_PANES];

/** Pane names from 0.9.0 and earlier that still open the right page. */
export const OLD_PANE_IDS: Readonly<Record<string, PaneId>> = {
  library: "citations",
  sync: "project-backup",
};

export function isAllPane(id: PaneId): boolean {
  return ALL_PANES.includes(id);
}
export function isProjectPane(id: PaneId): boolean {
  return PROJECT_PANES.includes(id);
}

/** Headers from the boards. */
export const PANE_TITLES: Readonly<Record<PaneId, string>> = {
  general: "General",
  "new-projects": "New projects",
  editor: "Editor",
  shortcuts: "Keyboard shortcuts",
  citations: "Citations & library",
  latex: "LaTeX",
  export: "Export",
  account: "Account",
  project: "Project",
  "project-writing": "Writing",
  "project-backup": "Backup",
};

/** Short name of the computer in the scope line: Mac, PC or computer. */
export const SCOPE_COMPUTER = computer;

/**
 * Hidden search words of each page. Old names from 0.9.0 find the whole page
 * (20M notes); everyday words find the rows that mean them.
 */
export const PANE_KEYWORDS: Readonly<Record<PaneId, string>> = {
  general: "preferences",
  "new-projects": "starting answers defaults",
  editor: "",
  shortcuts: "",
  citations: "Library & PDFs library pdfs",
  latex: "",
  export: "",
  account: "",
  project: "",
  "project-writing": "",
  "project-backup": "Sync & Backup sync",
};

const BASE: Record<PaneId, Omit<PaneSpec, "component">> = {
  general: {
    id: "general",
    label: PANE_TITLES.general,
    icon: GearGeneral,
    group: "all",
    title: PANE_TITLES.general,
  },
  "new-projects": {
    id: "new-projects",
    label: PANE_TITLES["new-projects"],
    icon: NewProjectsIcon,
    group: "all",
    title: PANE_TITLES["new-projects"],
    hint: "Existing projects don’t change.",
  },
  editor: {
    id: "editor",
    label: PANE_TITLES.editor,
    icon: PencilAlt,
    group: "all",
    title: PANE_TITLES.editor,
  },
  shortcuts: {
    id: "shortcuts",
    label: PANE_TITLES.shortcuts,
    icon: ShortcutsIcon,
    group: "all",
    title: PANE_TITLES.shortcuts,
  },
  citations: {
    id: "citations",
    label: PANE_TITLES.citations,
    icon: QuoteAlt,
    group: "all",
    title: PANE_TITLES.citations,
  },
  latex: {
    id: "latex",
    label: PANE_TITLES.latex,
    icon: LatexIcon,
    group: "all",
    title: PANE_TITLES.latex,
  },
  export: {
    id: "export",
    label: PANE_TITLES.export,
    icon: ExportAlt,
    group: "all",
    title: PANE_TITLES.export,
  },
  account: {
    id: "account",
    label: PANE_TITLES.account,
    icon: Person,
    group: "all",
    title: PANE_TITLES.account,
  },
  project: {
    id: "project",
    label: PANE_TITLES.project,
    icon: ProjectIcon,
    group: "project",
    title: PANE_TITLES.project,
  },
  "project-writing": {
    id: "project-writing",
    label: PANE_TITLES["project-writing"],
    icon: WritingIcon,
    group: "project",
    title: PANE_TITLES["project-writing"],
  },
  "project-backup": {
    id: "project-backup",
    label: PANE_TITLES["project-backup"],
    icon: BackupIcon,
    group: "project",
    title: PANE_TITLES["project-backup"],
  },
};

const [components, setComponents] = createSignal<Partial<Record<PaneId, Component>>>({});

/** Register (or replace) the content component of a pane. */
export function registerSettingsPane(id: PaneId, component: Component) {
  setComponents((c) => ({ ...c, [id]: component }));
}

export function paneSpec(id: PaneId): PaneSpec {
  return { ...BASE[id], component: components()[id] };
}

export function isPaneId(v: unknown): v is PaneId {
  return typeof v === "string" && (PANE_ORDER as readonly string[]).includes(v);
}

/** A page is usable when its component exists; "shortcuts" waits for keyboard-ui. */
export function paneAvailable(id: PaneId): boolean {
  return id !== "shortcuts" || !!components().shortcuts;
}

/** Old id, new id, or null (unknown). */
export function canonicalPaneId(id: unknown): PaneId | null {
  if (isPaneId(id)) return id;
  if (typeof id === "string" && id in OLD_PANE_IDS) return OLD_PANE_IDS[id]!;
  return null;
}

/**
 * The page an id opens. Old ids map to their new page, unknown ids never show
 * an empty page, a project page needs an open project, and "shortcuts" needs
 * the pane keyboard-ui registers.
 */
export function resolvePaneId(
  id: unknown,
  opts: { hasProject: boolean; shortcutsRegistered?: boolean; last?: PaneId },
): PaneId {
  const known = canonicalPaneId(id);
  let pane: PaneId = known ?? (id == null || id === "" ? (opts.last ?? "general") : "general");
  if (pane === "shortcuts" && !opts.shortcutsRegistered) pane = "general";
  if (isProjectPane(pane) && !opts.hasProject) pane = "general";
  return pane;
}

/** Dev-only "Available in a later step" notes under placeholder panes (hidden for the 10A artboard deep link). */
const [placeholderNotes, setPlaceholderNotes] = createSignal(import.meta.env.DEV);
export { placeholderNotes, setPlaceholderNotes };
