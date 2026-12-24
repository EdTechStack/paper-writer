/**
 * Deep links owned by the shell (examples for screen agents):
 *   01A-shell    project mode, Library selected, COLLECTIONS (demo counts)
 *   03A-shell    project mode, Manuscript selected, OUTLINE
 *   gallery[-2|-3|-4], gallery-sheet   dev component gallery pages
 *   gallery-motion   Motion Lab (Issue 5b): every motion, slow-mo + reduced switches
 *
 * The project-mode counts/collections/outline below are design copy used only
 * for these shell screenshots; Issues 2–3 replace them with live data.
 */
import { setProjectNav } from "./projectNav";
import { registerScreen, frame } from "./screens";
import { openShortcuts } from "./KeyboardShortcutsSheet";
import { forceCaptionLayout, GNOME_LAYOUT, KDE_LAYOUT, LEFT_LAYOUT, SPLIT_LAYOUT } from "./captionLayout";
import { setSidebarCollapsed } from "./ui";

const DEMO_COUNTS = { library: 128, reading: 3, notes: 46, citations: 64, history: "v24" } as const;

/** The manuscript sidebar of 03A (outline with chapter 3 in progress). */
export const MANUSCRIPT_NAV = () => ({
  counts: { ...DEMO_COUNTS },
  outline: [
    { number: 1, title: "Introduction", done: true },
    { number: 2, title: "Background", done: true },
    {
      number: 3,
      title: "Retrieval Strategies",
      current: true,
      progress: 0.6,
      sections: ["3.1 Sequence vs. token", "3.2 Critique & filtering"],
    },
    { number: 4, title: "Evaluation" },
    { number: 5, title: "Discussion" },
    { number: 6, title: "Conclusion" },
  ],
});

export function registerShellScreens() {
  registerScreen("01A-shell", {
    description: "Project sidebar in research mode (COLLECTIONS)",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "library" }),
    setup: () =>
      setProjectNav({
        counts: { ...DEMO_COUNTS },
        collections: [
          { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
          { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
          { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
          { id: "to-read", label: "To Read", count: 17, color: null },
        ],
      }),
  });

  registerScreen("03A-shell", {
    description: "Project sidebar in writing mode (OUTLINE)",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
    setup: () => setProjectNav(MANUSCRIPT_NAV()),
  });

  registerScreen("12A", {
    description: "Keyboard Shortcuts sheet over the manuscript (⌥⌘K)",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
    setup: async () => {
      setProjectNav(MANUSCRIPT_NAV());
      await frame();
      openShortcuts();
    },
  });

  // Issue 9, board 17A: the same shell with each Linux button layout forced.
  const home = { kind: "home" as const, filter: "all" as const };
  registerScreen("17A", {
    description: "Linux window buttons — GNOME: close only, right",
    route: home,
    setup: () => {
      setSidebarCollapsed(false);
      forceCaptionLayout(GNOME_LAYOUT);
    },
  });
  registerScreen("17A-kde", {
    description: "Linux window buttons — KDE: minimize, maximize, close, right",
    route: home,
    setup: () => {
      setSidebarCollapsed(false);
      forceCaptionLayout(KDE_LAYOUT);
    },
  });
  registerScreen("17A-left", {
    description: "Linux window buttons — three on the left, sidebar open",
    route: home,
    setup: () => {
      setSidebarCollapsed(false);
      forceCaptionLayout(LEFT_LAYOUT);
    },
  });
  registerScreen("17A-left-collapsed", {
    description: "Linux window buttons — three on the left, sidebar collapsed",
    route: home,
    setup: () => {
      setSidebarCollapsed(true);
      forceCaptionLayout(LEFT_LAYOUT);
    },
  });
  registerScreen("17A-split", {
    description: "Linux window buttons — close left, maximize right (elementary OS)",
    route: home,
    setup: () => {
      setSidebarCollapsed(true);
      forceCaptionLayout(SPLIT_LAYOUT);
    },
  });

  if (import.meta.env.DEV) {
    registerScreen("gallery", { gallery: "basics", description: "Gallery: buttons, pills, type, icons" });
    registerScreen("gallery-2", { gallery: "controls", description: "Gallery: form controls" });
    registerScreen("gallery-3", { gallery: "feedback", description: "Gallery: progress, lists, thumbnails" });
    registerScreen("gallery-4", { gallery: "overlays", description: "Gallery: popover, menu, toast" });
    registerScreen("gallery-sheet", { gallery: "sheet", description: "Gallery: sheet" });
    registerScreen("gallery-motion", { gallery: "motion", description: "Motion Lab: every motion (Issue 5b)" });
    registerScreen("00S", { gallery: "states", description: "States — projects & shell (00S)" });
    registerScreen("A11Y", { gallery: "a11y", description: "Focus, zoom & contrast (A11Y)" });
  }
}
