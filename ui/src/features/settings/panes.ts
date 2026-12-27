/**
 * Settings panes (10A). Issue 1 builds General + Account; the others render
 * placeholder rows owned by later issues. A later issue replaces its pane by
 * calling `registerSettingsPane({ ...existing, component: RealPane })`.
 */
import { createSignal, type Component } from "solid-js";
import type { IconComponent } from "~/design/icons";
import { Books, ExportAlt, Focus, GearGeneral, PencilAlt, Person, QuoteAlt, Sync } from "~/design/icons";
import { computer } from "~/lib/platform";
import { LatexIcon } from "./panes/LatexIcon";

export type PaneId = "general" | "editor" | "latex" | "citations" | "library" | "export" | "sync" | "account" | "shortcuts";

export type PaneSpec = {
  id: PaneId;
  label: string;
  icon: IconComponent;
  group: "preferences" | "account";
  /** Content header: title 22/700 + subtitle. */
  title: string;
  subtitle: string;
  component?: Component;
};

export const PANE_ORDER: readonly PaneId[] = [
  "general",
  "editor",
  "latex",
  "citations",
  "library",
  "export",
  "shortcuts",
  "sync",
  "account",
];

const BASE: Record<PaneId, Omit<PaneSpec, "component">> = {
  general: {
    id: "general",
    label: "General",
    icon: GearGeneral,
    group: "preferences",
    title: "General",
    subtitle: "Where projects live, how the app looks and how Paper Writer stays up to date.",
  },
  editor: {
    id: "editor",
    label: "Editor",
    icon: PencilAlt,
    group: "preferences",
    title: "Editor",
    subtitle: "How the Typst manuscript looks, previews and completes as you write.",
  },
  latex: {
    id: "latex",
    label: "LaTeX",
    icon: LatexIcon,
    group: "preferences",
    title: "LaTeX",
    subtitle: "Where LaTeX comes from and how documents get the packages they need.",
  },
  citations: {
    id: "citations",
    label: "Citations",
    icon: QuoteAlt,
    group: "preferences",
    title: "Citations",
    subtitle: "Citation style, cite keys and how references stay in sync with refs.bib.",
  },
  library: {
    id: "library",
    label: "Library & PDFs",
    icon: Books,
    group: "preferences",
    title: "Library & PDFs",
    subtitle: "Where paper metadata and open-access PDFs come from.",
  },
  export: {
    id: "export",
    label: "Export",
    icon: ExportAlt,
    group: "preferences",
    title: "Export",
    subtitle: "Defaults for PDFs you hand in or send to your supervisor.",
  },
  shortcuts: {
    id: "shortcuts",
    label: "Keyboard shortcuts",
    icon: Focus,
    group: "preferences",
    title: "Keyboard shortcuts",
    subtitle: `Applies to all projects on this ${computer}`,
  },
  sync: {
    id: "sync",
    label: "Sync & Backup",
    icon: Sync,
    group: "account",
    title: "Sync & Backup",
    subtitle:
      `Everything you do is kept in history on this ${computer}. Backup keeps a copy in your private GitHub repository.`,
  },
  account: {
    id: "account",
    label: "Account",
    icon: Person,
    group: "account",
    title: "Account",
    subtitle: "Your profile, GitHub and the components Paper Writer has downloaded.",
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

/** Dev-only "Available in a later step" notes under placeholder panes (hidden for the 10A artboard deep link). */
const [placeholderNotes, setPlaceholderNotes] = createSignal(import.meta.env.DEV);
export { placeholderNotes, setPlaceholderNotes };
