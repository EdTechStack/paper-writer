/**
 * 6b deep links: 00N-tex (Set up sheet + several mains + no main), 00P-tex
 * (Overleaf zip, git, copying, error) and 00B-tex (Projects home with the live
 * Overleaf link). Demo detection comes from the backend (`adopt_detect` on the
 * seeded foreign LaTeX project), never from the sheet.
 */
import { call, commands, type ProjectSummary } from "~/ipc/client";
import { registerScreen, frame, type ScreenContext } from "~/shell/screens";
import { openAdoptSheet, openOverleafSheet } from "./request";

const MB = 1 << 20;

/** The demo's registered foreign LaTeX folder (read_only = still needs setup). */
function foreignLatex(ctx: ScreenContext): ProjectSummary | undefined {
  return ctx.projects.find((p) => p.engine === "latex" && p.read_only);
}

async function openSetup(ctx: ScreenContext, extra: { openMainSelect?: boolean; noMain?: boolean } = {}) {
  const p = foreignLatex(ctx);
  if (!p) {
    console.warn("[screens] 00N-tex needs the adopt demo project (fixtures/demo/foreign_latex.rs)");
    return;
  }
  const r = await call(commands.adoptDetect(p.path));
  if (!r.ok || !r.data) {
    console.warn(`[screens] adopt_detect on the demo folder returned nothing: ${r.ok ? "null" : r.error.message}`);
    return;
  }
  openAdoptSheet({ detection: r.data, discardPath: null, ...extra });
  await frame();
}

registerScreen("00N-tex", {
  description: "Set up LaTeX project sheet (demo foreign LaTeX folder)",
  route: { kind: "home", filter: "all" },
  setup: (ctx) => openSetup(ctx),
});

registerScreen("00N-tex-mains", {
  description: "Set up LaTeX project sheet: several main files, Main file pop-up open",
  route: { kind: "home", filter: "all" },
  setup: (ctx) => openSetup(ctx, { openMainSelect: true }),
});

registerScreen("00N-tex-nomain", {
  description: "Set up LaTeX project sheet: no file with \\documentclass found",
  route: { kind: "home", filter: "all" },
  setup: (ctx) => openSetup(ctx, { noMain: true }),
});

registerScreen("00P-tex", {
  description: "Import from Overleaf sheet: Zip tab",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    openOverleafSheet();
  },
});

registerScreen("00P-tex-git", {
  description: "Import from Overleaf sheet: Git link filled in",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    openOverleafSheet({
      tab: "git",
      url: "https://git.overleaf.com/6571c0ffee9a1b2c3d4e5f60",
      token: "tw-demo-token",
      remember: true,
    });
  },
});

registerScreen("00P-tex-copying", {
  description: "Import from Overleaf sheet: copying progress (zip or git)",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    openOverleafSheet({
      phase: { kind: "copying", title: "Masterarbeit RAG", bytes: 3.2 * MB, total: 8.4 * MB },
    });
  },
});

registerScreen("00P-tex-error", {
  description: "Import from Overleaf sheet: token refused",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    openOverleafSheet({
      tab: "git",
      url: "https://git.overleaf.com/6571c0ffee9a1b2c3d4e5f60",
      token: "tw-wrong-token",
      remember: true,
      error: {
        field: "token",
        message: "Overleaf didn’t accept this token. Check it in Overleaf › Account Settings › Git integration.",
      },
    });
  },
});

registerScreen("00B-tex", {
  description: "Projects home: live Overleaf link on the New Project tile",
  route: { kind: "home", filter: "all" },
});
