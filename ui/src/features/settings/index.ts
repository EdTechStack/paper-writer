/**
 * Settings (10A): registers the panel content into the shell's settings slot,
 * the Issue 1 panes (General, Account) + placeholder panes, and deep links.
 * Imported once for its side effects (see `main.tsx`).
 */
import { settings } from "~/shell/slots";
import { setProjectNav } from "~/shell/projectNav";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { AccountPane } from "./panes/Account";
import { GeneralPane } from "./panes/General";
import { EditorPane, patchEditor } from "./panes/Editor";
import { ExportPane } from "./panes/Export";
import { LatexPane } from "./panes/Latex";
import { CitationsPane } from "./panes/Citations";
import { LibraryPane } from "./panes/Library";
import { registerSettingsPane, setPlaceholderNotes, type PaneId } from "./panes";
import { SettingsPanel } from "./SettingsPanel";
import type { SafeGraphicsAuto } from "~/ipc/client";
import {
  loadSettings,
  patchGeneral,
  requestGraphicsSection,
  requestSettingsScrollEnd,
  updateSettings,
} from "./store";

export { registerSettingsPane, type PaneId } from "./panes";
export { SPane, SRow, SSection } from "./SettingsSearch";

settings.register(SettingsPanel);
registerSettingsPane("general", GeneralPane);
registerSettingsPane("editor", EditorPane);
registerSettingsPane("latex", LatexPane);
registerSettingsPane("citations", CitationsPane);
registerSettingsPane("library", LibraryPane);
registerSettingsPane("export", ExportPane);
registerSettingsPane("account", AccountPane);

// 10A is drawn over the project Library (01A) with COLLECTIONS. The counts and
// collections are design copy for the screenshot only (Issue 3 makes them live).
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
  description: "Settings › Citations",
  route: behindSettings,
  setup: open("citations", false),
});
registerScreen("10A-library", {
  description: "Settings › Library & PDFs",
  route: behindSettings,
  setup: open("library", false),
});
registerScreen("10A-account", {
  description: "Settings › Account",
  route: behindSettings,
  setup: open("account"),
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
