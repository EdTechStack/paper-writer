/**
 * Settings (Issue 13 §4): registers the panel content into the shell's
 * settings slot, the panes, and the deep links. Imported once for its side
 * effects (see `main.tsx`).
 */
import { createEffect, createRoot } from "solid-js";
import { call, commands, type SafeGraphicsAuto } from "~/ipc/client";
import { settings } from "~/shell/slots";
import { registerAction } from "~/shell/actions";
import { setProjectNav } from "~/shell/projectNav";
import { router } from "~/shell/router";
import { projectById } from "~/shell/stores";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { openProjectSetup } from "~/features/projects/actions";
import { AccountPane } from "./panes/Account";
import { GeneralPane } from "./panes/General";
import { NewProjectsPane } from "./panes/NewProjects";
import { EditorPane, patchEditor } from "./panes/Editor";
import { ExportPane } from "./panes/Export";
import { LatexPane } from "./panes/Latex";
import { CitationsPane } from "./panes/Citations";
import { ProjectPane } from "./panes/Project";
import { ProjectWritingPane } from "./panes/ProjectWriting";
import { registerSettingsPane, setPlaceholderNotes, type PaneId } from "./panes";
import { SettingsPanel } from "./SettingsPanel";
import {
  loadProjectSettings,
  openProjectId,
  updateProjectSetting,
} from "./projectSettings";
import {
  loadSettings,
  patchGeneral,
  requestGraphicsSection,
  requestSettingsScrollEnd,
  requestSettingsSearch,
  updateSettings,
} from "./store";

export { registerSettingsPane, type PaneId } from "./panes";
export { resolvePaneId } from "./panes";
export { SPane, SRow, SSection, SBlock } from "./SettingsSearch";

settings.register(SettingsPanel);
// Issue 13: "Project Settings…" works only while a project is open; without one it does nothing.
registerAction("project.settings", () => {
  const pid = openProjectId();
  if (!pid) return;
  const p = projectById(pid);
  if (p?.read_only) void openProjectSetup(p.id, p.path);
  else settings.open("project");
});
// The Mac File menu greys the item out on All Projects (the PC menu and ⌘K do the same in UI).
createRoot(() => {
  let last: boolean | null = null;
  createEffect(() => {
    const r = router.current();
    const open = r.kind === "project" || r.kind === "reader";
    if (open === last) return;
    last = open;
    void call(commands.menuSetProjectOpen(open));
  });
});
registerSettingsPane("general", GeneralPane);
registerSettingsPane("new-projects", NewProjectsPane);
registerSettingsPane("editor", EditorPane);
registerSettingsPane("latex", LatexPane);
registerSettingsPane("citations", CitationsPane);
registerSettingsPane("export", ExportPane);
registerSettingsPane("account", AccountPane);
registerSettingsPane("project", ProjectPane);
registerSettingsPane("project-writing", ProjectWritingPane);

// 20H–20M are drawn over the project Library with COLLECTIONS. The counts and
// collections are design copy for the screenshot only.
const behindSettings = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: ctx.mainProject?.id ?? "demo",
  view: "library" as const,
});

function seedNav() {
  setProjectNav({
    counts: { library: 128, reading: 3, notes: 46, manuscript: ".typ", citations: 64, history: "v24" },
    collections: [
      { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
      { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
      { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
      { id: "to-read", label: "To Read", count: 17, color: null },
    ],
  });
}

const open =
  (pane: PaneId, notes = true) =>
  () => {
    seedNav();
    setPlaceholderNotes(notes && import.meta.env.DEV);
    settings.open(pane);
  };

registerScreen("10A", {
  description: "Settings › Editor (artboard: 14 pt, English (US) + German)",
  route: behindSettings,
  setup: async () => {
    // The artboard's values (demo world only): 14 pt and both dictionaries.
    await loadSettings();
    await updateSettings(patchEditor({ font_size: 14, spell_languages: ["en_US", "de_DE"] }));
    open("editor", false)();
  },
});
registerScreen("10A-editor", {
  description: "Settings › Editor (current settings)",
  route: behindSettings,
  setup: open("editor", false),
});
registerScreen("10A-latex", {
  description: "Settings › LaTeX (managed TeX Live, packages, remove)",
  route: behindSettings,
  setup: open("latex", false),
});
registerScreen("10A-export", {
  description: "Settings › Export",
  route: behindSettings,
  setup: open("export", false),
});
registerScreen("10A-general", {
  description: "Settings › General",
  route: behindSettings,
  setup: open("general"),
});
registerScreen("10A-citations", {
  description: "Settings › Citations & library",
  route: behindSettings,
  setup: open("citations", false),
});
registerScreen("10A-library", {
  description: "Settings › Citations & library (old id library)",
  route: behindSettings,
  setup: open("library" as PaneId, false),
});
registerScreen("10A-account", {
  description: "Settings › Account",
  route: behindSettings,
  setup: open("account"),
});

// ── Issue 13 §4: boards 20H–20M ─────────────────────────────────────────────
registerScreen("20H", {
  description: "Settings › New projects (20H)",
  route: behindSettings,
  setup: open("new-projects", false),
});
registerScreen("20I", {
  description: "Settings › This project › Project (20I)",
  route: behindSettings,
  setup: async (ctx) => {
    const id = ctx.mainProject?.id;
    if (id) {
      await loadProjectSettings(id);
      await updateProjectSetting(id, { setting: "field", value: "Computer Science" });
      await updateProjectSetting(id, { setting: "due", value: "2027-03-15" });
      await updateProjectSetting(id, { setting: "page_limit", value: 80 });
    }
    open("project", false)();
  },
});
registerScreen("20J", {
  description: "Settings › This project › Writing (20J)",
  route: behindSettings,
  setup: async (ctx) => {
    const id = ctx.mainProject?.id;
    if (id) {
      await loadProjectSettings(id);
      await updateProjectSetting(id, { setting: "spell_languages", value: ["de_DE"] });
    }
    open("project-writing", false)();
  },
});
registerScreen("20K", {
  description: "Settings › This project › Backup (20K)",
  route: behindSettings,
  setup: open("project-backup", false),
});
registerScreen("20L", {
  description: "Settings › General, no open project (20L)",
  route: { kind: "home", filter: "all" },
  setup: () => {
    setPlaceholderNotes(false);
    settings.open("general");
  },
});
registerScreen("20M", {
  description: "Settings › Search (20M)",
  route: behindSettings,
  setup: async (ctx) => {
    await loadSettings();
    await updateSettings(patchEditor({ font_size: 14, spell_languages: ["en_US", "de_DE"] }));
    const id = ctx.mainProject?.id;
    if (id) {
      await loadProjectSettings(id);
      await updateProjectSetting(id, { setting: "spell_languages", value: ["de_DE"] });
    }
    requestSettingsSearch("language");
    open("editor", false)();
  },
});

// 17B Linux — No keyring (approved board): the state comes from the backend demo seam.
registerScreen("17B", {
  description: "Settings › Account (Linux, no keyring)",
  route: behindSettings,
  setup: open("account"),
});

// Board 17C: Linux — Safe graphics (side frames are separate deep links).
const safeGraphics =
  (state: { mode: boolean; userSet: boolean; auto: SafeGraphicsAuto | null }) => async () => {
    await loadSettings();
    await updateSettings(
      patchGeneral({
        safe_graphics_mode: state.mode,
        safe_graphics_user_set: state.userSet,
        safe_graphics_auto: state.auto,
      }),
    );
    requestGraphicsSection();
    requestSettingsScrollEnd();
    open("general", false)();
  };

registerScreen("17C", {
  description: "Linux — Safe graphics (switch off)",
  route: behindSettings,
  setup: safeGraphics({ mode: false, userSet: true, auto: null }),
});
registerScreen("17C-changed", {
  description: "Linux — Safe graphics switched on, Restart visible",
  route: behindSettings,
  setup: safeGraphics({ mode: true, userSet: true, auto: null }),
});
registerScreen("17C-auto", {
  description: "Linux — Safe graphics turned on by the app (blank window)",
  route: behindSettings,
  setup: safeGraphics({ mode: true, userSet: false, auto: "blank-dmabuf" }),
});

// Issue 7: the update row (10A-update). The state comes from the backend demo
// seed for the code, never from UI constants.
for (const code of [
  "10A-update",
  "10A-update-ready",
  "10A-update-uptodate",
  "10A-update-checking",
  "10A-update-downloading",
  "10A-update-error",
]) {
  registerScreen(code, {
    description: "Settings › General › Updates",
    route: behindSettings,
    setup: open("general", false),
  });
}

// The gear dot is the only signal outside Settings (board side frame).
registerScreen("01A-update-dot", {
  description: "Project sidebar with the update-ready dot on the gear",
  route: behindSettings,
  setup: seedNav,
});
