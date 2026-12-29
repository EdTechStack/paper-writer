/**
 * Deep links for the export artboards: 06A (sheet over the Manuscript), 09A
 * (Export page) and 09B (a real export just finished: fresh row + toast).
 */
import { createRoot } from "solid-js";
import { settingsDoc } from "~/features/settings/store";
import { registerScreen, useScreenReady, type ScreenContext } from "~/shell/screens";
import { openExportSheet } from "./ExportSheet";
import { defaultStem, pickPreset, presetFileName, presetOptions, DEFAULT_PATTERN } from "./model";
import { holdFreshForScreens, loadOverview, runningCount, startExport } from "./store";
import { writeSession } from "~/features/write/session";
import { whenManuscript } from "~/features/write/manuscriptApi";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const until = async (cond: () => boolean, timeoutMs: number) => {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(16);
};

const project = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";
const seminar = (ctx: ScreenContext) =>
  ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report" && p.title.includes("Sparse"))?.id ??
  ctx.projects.find((p) => p.engine === "latex" && p.kind === "seminar-report")?.id;

registerScreen("06A", {
  description: "Export sheet over the Manuscript",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    await openExportSheet(project(ctx));
  },
});

registerScreen("06A-more", {
  description: "Export sheet with More options expanded",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    await openExportSheet(project(ctx), { moreOptions: true });
  },
});

/** 6b Group B: the LaTeX export sheet (PDF/A-2b), and the XeLaTeX variant. */
registerScreen("06A-tex", {
  description: "Export sheet — LaTeX, PDF/A-2b",
  route: (ctx) => ({ kind: "project", projectId: seminar(ctx) ?? project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (id) await openExportSheet(id);
  },
});

registerScreen("06A-tex-menu", {
  description: "Export sheet — LaTeX format menu",
  route: (ctx) => ({ kind: "project", projectId: seminar(ctx) ?? project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (!id) return;
    await openExportSheet(id, { formatMenu: true });
  },
});

registerScreen("06A-tex-xelatex", {
  description: "Export sheet — XeLaTeX: PDF/A disabled, change compiler hint",
  route: (ctx) => ({ kind: "project", projectId: seminar(ctx) ?? project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    const id = seminar(ctx);
    if (id) await openExportSheet(id);
  },
});

/** Issue 12 unfilled, 19E: Export pressed on the certificate with 2 empty fields. */
registerScreen("19E", {
  description: "Export sheet — fields are still empty",
  route: (ctx) => ({
    kind: "project",
    projectId: ctx.projects.find((p) => p.title === "Experience Certificate")?.id ?? project(ctx),
    view: "manuscript",
  }),
  setup: async (ctx) => {
    const id = ctx.projects.find((p) => p.title === "Experience Certificate")?.id;
    if (!id) return;
    const api = await whenManuscript(id);
    if (api) {
      const session = writeSession(id);
      api.setPane("preview");
      api.open(session.info()?.main ?? "start.typ");
      api.open("start.typ");
      await until(() => api.openFile() === "start.typ" && api.fileLoaded("start.typ"), 8000);
    }
    const start = performance.now();
    while (
      !writeSession(id).diagnostics().some((d) => d.title.startsWith("Fill in:")) &&
      performance.now() - start < 10000
    ) {
      await new Promise((r) => setTimeout(r, 30));
    }
    await openExportSheet(id, { pressExport: true });
  },
});

/** Issue 12 letters, 19E side frame: quiet missing-letter note inside the sheet. */
registerScreen("19E-letters", {
  description: "Export sheet with missing letters (run with --scenario missing-letters)",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "manuscript" }),
  setup: async (ctx) => {
    const id = project(ctx);
    const start = performance.now();
    while (
      !writeSession(id).diagnostics().some((d) => d.message.startsWith("Missing letters")) &&
      performance.now() - start < 15000
    ) {
      await new Promise((r) => setTimeout(r, 30));
    }
    await openExportSheet(id);
  },
});

registerScreen("09A", {
  description: "Export page",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "export" }),
});

registerScreen("09A-tex", {
  description: "Export page — LaTeX presets (Supervisor review)",
  route: (ctx) => ({ kind: "project", projectId: seminar(ctx) ?? project(ctx), view: "export" }),
});

registerScreen("09B", {
  description: "Export page right after an export (fresh row + toast)",
  route: (ctx) => ({ kind: "project", projectId: project(ctx), view: "export" }),
  setup: async (ctx) => {
    const id = project(ctx);
    holdFreshForScreens();
    const o = await loadOverview(id);
    const preset = o && pickPreset(o.presets, settingsDoc().export?.default_preset);
    if (!o || !preset) return;
    // Hold the snapshot until the export has finished (or failed: the toast shows why).
    let started = false;
    createRoot(() => useScreenReady(() => started && runningCount(id) === 0));
    const pattern = settingsDoc().export?.filename_pattern ?? DEFAULT_PATTERN;
    const run = startExport(id, presetOptions(preset), presetFileName(defaultStem(o, false), preset, pattern));
    started = true;
    await run;
  },
});
