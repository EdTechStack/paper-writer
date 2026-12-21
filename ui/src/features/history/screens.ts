/**
 * Deep links for the History artboards:
 *   05A  Writing, v24 vs v23, rendered diff
 *   05I  Writing, v23 vs v24, Source
 *   05F  Notes, v23.2 vs v23.1 ("Edited 3 notes")
 *   05G  Papers, v22.3 vs v22.2 (Reader-style PDF, changed-paper switcher)
 *   05H  Papers, v22.2 vs v22 (added & removed papers, "Bring back")
 *   05B  Restore — Writing (v23, "Only Chapter 3")
 *   05J  Restore — Notes (v23.1, "Only this note")
 *   05L  Restore — Papers (v22.2, "Only this paper")
 *   05C  Save Milestone popover (⌘S)
 *   05K  History — States: one deep link per design frame (the artboard is a
 *        board of six small states; each frame has its own deterministic link)
 */
import { registerScreen, frame, type ScreenContext } from "~/shell/screens";
import { setProjectNav } from "~/shell/projectNav";
import { router } from "~/shell/router";
import { call, commands, type BackupStatusEvent } from "~/ipc/client";
import { writeSession } from "~/features/write/session";
import { api } from "./api";
import { openRestore, openSaveVersion } from "./dialogs";
import { defaultBase } from "./model";
import {
  focusUnmarkedForScreen,
  holdPreparingForScreen,
  listOf,
  loadHistory,
  selectRev,
  setArea,
  setBackup,
  setBase,
  setBaseEntry,
  setScreenPair,
  setWritingMode,
  skeletonForScreen,
  toggleRun,
} from "./store";

const project = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";

const route = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: project(ctx), view: "history" as const });
const texRoute = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: seminar(ctx) ?? project(ctx),
  view: "history" as const,
});

/** A base that the current filter does not list (Papers: v22 is a milestone outside the page). */
async function externalBase(projectId: string, rev: string) {
  const r = await api().entry(projectId, rev);
  if (r.ok) setBaseEntry(projectId, r.data);
}

const entries = (id: string) => listOf(id)?.entries ?? [];

/** Select a label when the seed has it, else the newest milestone (the artboard still shows a comparison). */
function selectOrLatest(id: string, label: string) {
  return selectRev(id, label) ?? selectRev(id, "latest");
}

/** Wait for the first page (loadHistory resolves with it). The lazy view mounts first so its snapshot gate exists. */
const ready = async (projectId: string) => {
  seedNav();
  await import("./HistoryView");
  await frame();
  return loadHistory(projectId, { force: true });
};

/** LaTeX seminar paper (the 6b deep links). */
const seminar = (ctx: ScreenContext) =>
  ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report" && p.title.includes("Sparse"))?.id ??
  ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report")?.id;

/** 05A-tex sidebar: the Seminar Paper counts from the design. */
function seedNavTex() {
  setProjectNav({
    counts: { library: 86, reading: 3, notes: 12, manuscript: ".tex", citations: 18, history: "v2" },
    collections: [
      { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
      { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
      { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
      { id: "to-read", label: "To Read", count: 17, color: null },
    ],
  });
}

const readyTex = async (projectId: string) => {
  seedNavTex();
  await import("./HistoryView");
  await frame();
  // No transient autosave pair: the compare pane mounts on v1 → v2 only.
  return loadHistory(projectId, { force: true, autoSelect: false });
};

/** v1 → v2: the two LaTeX milestones from `fixtures/demo/history_latex.rs`. */
function selectLatexPair(id: string) {
  const target = selectRev(id, "v2") ?? selectRev(id, "latest");
  if (!target) return null;
  const base = entries(id).find((e) => e.label === "v1") ?? defaultBase(entries(id), target.id);
  if (base) setBase(id, base.id);
  return target;
}

/** Sidebar counts/collections of the demo project (the design's 05A sidebar). */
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

registerScreen("05A", {
  description: "History — Writing: v24 vs v23 rendered diff, stats pill",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    selectRev(id, "v24");
  },
});

/** 6b Group B: the LaTeX seminar paper's rendered diff (v1 → v2). */
registerScreen("05A-tex", {
  description: "History — LaTeX rendered diff with latexdiff marks",
  route: texRoute,
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (!id) return;
    setArea(id, "writing");
    setScreenPair(id, "v2", "v1");
    await readyTex(id);
    selectLatexPair(id);
  },
});

registerScreen("05A-tex-preparing", {
  description: "History — LaTeX rendered diff, preparing marked pages",
  route: texRoute,
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (!id) return;
    setArea(id, "writing");
    holdPreparingForScreen(id);
    setScreenPair(id, "v2", "v1");
    // Open the shared session so the unmarked page (last successful build) is there.
    writeSession(id);
    await readyTex(id);
    selectLatexPair(id);
  },
});

registerScreen("05A-tex-unmarked", {
  description: "History — LaTeX rendered diff, unmarked Appendix A note",
  route: texRoute,
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (!id) return;
    setArea(id, "writing");
    focusUnmarkedForScreen(id);
    setScreenPair(id, "v2", "v1");
    // The session gives the document's heading pages (where Appendix A starts).
    writeSession(id);
    await readyTex(id);
    selectLatexPair(id);
  },
});

registerScreen("05I", {
  description: "History — Writing · Source: v23 vs v24 source diff",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setWritingMode(id, "source");
    setArea(id, "writing");
    await ready(id);
    selectRev(id, "v24");
  },
});

registerScreen("05F", {
  description: "History — Notes: v23.2 vs v23.1 (three edited notes)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "notes");
    await ready(id);
    await loadHistory(id, { area: "notes" });
    const target = selectOrLatest(id, "v23.2");
    if (!target) return;
    const base = entries(id).find((e) => e.label === "v23.1") ?? defaultBase(entries(id), target.id);
    if (base) setBase(id, base.id);
  },
});

registerScreen("05G", {
  description: "History — Papers: v22.3 vs v22.2 (Reader-style PDF, changed-paper switcher)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "papers");
    await ready(id);
    await loadHistory(id, { area: "papers" });
    const target = selectOrLatest(id, "v22.3");
    if (!target) return;
    const base = entries(id).find((e) => e.label === "v22.2") ?? defaultBase(entries(id), target.id);
    if (base) setBase(id, base.id);
  },
});

registerScreen("05H", {
  description: "History — Papers: v22.2 vs v22 (added & removed papers, Bring back)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "papers");
    await ready(id);
    await loadHistory(id, { area: "papers" });
    const target = selectOrLatest(id, "v22.2");
    if (!target) return;
    await externalBase(id, "v22");
  },
});

registerScreen("05B", {
  description: "History — Restore Writing v23 (Only Chapter 3)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    const target = selectRev(id, "v24") ?? selectRev(id, "latest");
    if (!target) return;
    const base = defaultBase(entries(id), target.id);
    if (!base) return;
    let files: string[] | null = null;
    const r = await api().files(id, base.id, target.id);
    if (r.ok) files = r.data.map((f) => f.path);
    openRestore({ projectId: id, entry: base, files, area: "writing" });
  },
});

registerScreen("05J", {
  description: "History — Restore Notes v23.1 (Only this note)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "notes");
    await ready(id);
    await loadHistory(id, { area: "notes" });
    const target = selectOrLatest(id, "v23.2");
    if (!target) return;
    const base = entries(id).find((e) => e.label === "v23.1") ?? defaultBase(entries(id), target.id);
    if (!base) return;
    setBase(id, base.id);
    const cmp = await api().notesCompare(id, base.id, target.id);
    const note = cmp.ok
      ? (cmp.data.notes.find((n) => n.title === "Sequence vs. token retrieval") ?? cmp.data.notes[0])
      : undefined;
    openRestore({ projectId: id, entry: base, files: note ? [note.path] : null, area: "notes" });
  },
});

registerScreen("05L", {
  description: "History — Restore Papers v22.2 (Only this paper)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "papers");
    await ready(id);
    await loadHistory(id, { area: "papers" });
    const target = selectOrLatest(id, "v22.3");
    if (!target) return;
    const base = entries(id).find((e) => e.label === "v22.2") ?? defaultBase(entries(id), target.id);
    if (!base) return;
    setBase(id, base.id);
    const cmp = await api().papersCompare(id, base.id, target.id);
    const paper = cmp.ok
      ? (cmp.data.papers.find((p) => p.status === "modified" && p.citekey === "corrigan2024segmentlevel") ??
        cmp.data.papers.find((p) => p.status === "modified"))
      : undefined;
    openRestore({
      projectId: id,
      entry: base,
      files: paper ? [`library/papers/${paper.citekey}.toml`] : null,
      area: "papers",
    });
  },
});

registerScreen("05C", {
  description: "History — Save Milestone popover (⌘S)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    selectRev(id, "v24");
    const preview = await api().preview(id);
    // 05C's copy: the design's milestone title and summary (the working draft is
    // the shorter 26-line chapter 3, so the computed delta differs).
    const fixture = preview.ok
      ? {
          ...preview.data,
          has_changes: true,
          next_label: "v25",
          suggested_title: "Revised §3.2 Adaptive retrieval",
          summary: "v25 · Writing +412 −36 words · 2 notes · 3 highlights",
          previous_label: "v24",
          previous_title: "Drafted Table 3.1 and §3.1",
        }
      : undefined;
    openSaveVersion({ projectId: id, preview: fixture });
  },
});

// ── 05K History — States (a board of six frames; one deep link per frame) ────

const sleepFor = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/** A brand-new project: the only history row is "Create thesis" (05K empty). */
async function blankProject(): Promise<string | null> {
  const templates = await call(commands.templatesList());
  if (!templates.ok) return null;
  const template =
    templates.data.find((x) => x.id === "plain-report") ?? templates.data.find((x) => x.engine === "typst");
  if (!template) return null;
  const created = await call(
    commands.projectsCreate({
      title: "Untitled thesis",
      kind: "masters-thesis",
      engine: "typst",
      template_id: template.id,
      template_variant: template.variant,
      field: null,
      due: null,
      language: "en",
      location: null,
      github: null,
    }),
  );
  return created.ok ? created.data.id : null;
}

registerScreen("05K", {
  description: "History — States: new project (only “Create thesis”)",
  route,
  setup: async () => {
    const id = await blankProject();
    if (!id) return;
    router.reset({ kind: "project", projectId: id, view: "history" });
    setArea(id, "writing");
    await loadHistory(id, { force: true });
  },
});

registerScreen("05K-loading", {
  description: "History — States: timeline skeleton while the first page loads",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    skeletonForScreen(id);
    // The skeleton appears after 300 ms (05K: no flash on cached lists).
    await sleepFor(420);
  },
});

registerScreen("05K-subtitles", {
  description: "History — States: toolbar subtitle, backup failed (Retry)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    selectRev(id, "v24");
    // Let the view's own backup fetch settle, then show the design's failed state.
    await sleepFor(250);
    const failed: BackupStatusEvent = {
      project_id: id,
      state: "failed",
      last_push_at: null,
      ahead_by: 0,
      reason: "You’re offline. Backup will continue when you’re back online.",
      next_retry_at: null,
      queued: false,
      milestones_backed_up: 0,
      conflicts: 0,
      large_files: [],
    };
    setBackup(id, failed);
  },
});

registerScreen("05K-longtitles", {
  description: "History — States: expanded run of five autosaves (long titles)",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    const rows = listOf(id)?.entries ?? [];
    const start = rows.findIndex((e) => e.label === "v22.5");
    if (start < 0) return;
    let end = start;
    while (rows[end] && rows[end]!.kind === "autosave") end++;
    const run = rows.slice(start, end);
    if (run.length > 1 && run[0]) toggleRun(id, `auto:${run[0].id}`);
    selectRev(id, "v22.5");
  },
});

registerScreen("05K-picker", {
  description: "History — States: compare-chip picker open",
  route,
  setup: async (ctx) => {
    const id = project(ctx);
    setArea(id, "writing");
    await ready(id);
    selectRev(id, "v24");
    await frame();
    await frame();
    // The compare header's base chip (the sidebar switcher also has a menu).
    document
      .querySelector<HTMLButtonElement>('section[aria-label] header button[aria-haspopup="menu"]')
      ?.click();
  },
});
