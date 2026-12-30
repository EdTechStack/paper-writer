/**
 * Deep links for the sync surfaces: 10B (Settings › This project › Backup),
 * 05D (sync conflict review) and 00J (Open from GitHub sheet).
 */
import { settings } from "~/shell/slots";
import { setProjectNav } from "~/shell/projectNav";
import { registerScreen, frame, type ScreenContext } from "~/shell/screens";
import { loadConflicts, openConflictReview } from "./store";
import { openOpenFromGithub } from "./openFromGithubRequest";

const project = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";

/** 10A/00B behind the settings window: the project Library with design counts. */
function seedNav() {
  setProjectNav({
    counts: { library: 128, reading: 3, notes: 46, citations: 64, history: "v24" },
    collections: [
      { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
      { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
      { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
      { id: "to-read", label: "To Read", count: 17, color: null },
    ],
  });
}

registerScreen("10B", {
  description: "Settings › This project › Backup",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "library" }),
  setup: async () => {
    seedNav();
    settings.open("project-backup");
  },
});

registerScreen("05D", {
  description: "Sync conflict banner + Review sheet",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    const id = project(ctx);
    const conflicts = await loadConflicts(id, true);
    if (conflicts && conflicts.files.length > 0) openConflictReview(id);
  },
});

registerScreen("00J", {
  description: "Open from GitHub sheet",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    openOpenFromGithub();
  },
});
