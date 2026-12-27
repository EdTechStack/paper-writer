/**
 * Projects feature (Issue 1 §7.2–7.4): 00B home, 00C New Project sheet, 00E
 * project switcher. Imported once at startup (`main.tsx`); everything plugs
 * into the shell through its registries.
 */
import { lazy } from "solid-js";
import { call, commands } from "~/ipc/client";
import { toast } from "~/components";
import { t } from "~/i18n";
import { registerAction } from "~/shell/actions";
import { registerOverlay, switcher } from "~/shell/slots";
import { setProjectNav } from "~/shell/projectNav";
import { registerView } from "~/shell/router";
import { registerScreen, frame, type ScreenContext } from "~/shell/screens";
import "~/features/adopt";
import { importProjectFolder } from "./actions";
import { NewProjectSheet, openNewProjectSheet } from "./NewProjectSheet";
import { BackupProjectSheetHost, openBackupProjectSheet } from "./backupProjectSheet";
import { slugify } from "./newProjectForm";
import { ProjectContextMenu, ProjectsHome } from "./ProjectsHome";
import { ProjectSwitcher } from "./ProjectSwitcher";

registerView("home", ProjectsHome);
registerView(
  "new-project",
  lazy(() => import("./newProject/NewProjectView").then((m) => ({ default: m.NewProjectView }))),
);
registerOverlay("new-project", NewProjectSheet);
registerOverlay("backup-project", BackupProjectSheetHost);
registerOverlay("project-context-menu", ProjectContextMenu);
switcher.register(ProjectSwitcher);
registerAction("project.new", () => openNewProjectSheet());
registerAction("project.open", async () => {
  const r = await importProjectFolder();
  if (r.kind === "error") toast.show({ title: t("shell.projects.openFailed"), meta: r.message, tone: "error" });
});

registerScreen("00B", {
  description: "Projects home",
  route: { kind: "home", filter: "all" },
});

// 00M: the same home with a project whose folder is gone (seeded by `states_shell`).
registerScreen("00M", {
  description: "Projects home with a missing project folder",
  route: { kind: "home", filter: "all" },
});

async function openBackupSheetScreen(ctx: ScreenContext) {
  const full = ctx.mainProject?.title ?? "When to Retrieve";
  const title = full.split(":")[0]!.trim();
  setProjectNav({
    counts: { library: 128, reading: 3, notes: 46, manuscript: ".typ", citations: 64, history: "v24" },
  });
  await frame();
  const account = ctx.bootstrap?.github ?? null;
  const owner = account?.login ?? "you";
  const name = slugify(title);
  openBackupProjectSheet({
    projectId: ctx.mainProject?.id ?? "demo",
    title,
    repoName: name,
    account,
    setup: {
      status: "needs-browser",
      owner,
      name,
      new_repo_url: `https://github.com/new?owner=%40me&name=${name}&visibility=private`,
      access_url: "https://github.com/apps/paper-writer/installations/new",
      installed: false,
      repo_exists: true,
    },
  });
}

registerScreen("00K", {
  description: "Back up this project sheet (after create)",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
  setup: openBackupSheetScreen,
});

// 17B Linux — No keyring, backup sheet side frame (state from the backend demo seam).
registerScreen("17B-backup", {
  description: "Back up this project sheet (Linux, no keyring)",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
  setup: openBackupSheetScreen,
});

registerScreen("00C", {
  description: "New Project sheet (design state: “When to Retrieve”, Master’s Thesis)",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    // Overlays mount once the shell has booted; open on the next frame.
    await frame();
    openNewProjectSheet({ title: "When to Retrieve", kind: "masters-thesis", due: "2027-02-14" });
  },
});

registerScreen("00C-tex", {
  description: "New Project sheet (LaTeX picked, template filtered, inline install)",
  route: { kind: "home", filter: "all" },
  setup: async () => {
    await frame();
    const [plan, status] = await Promise.all([call(commands.componentsPlan(["tex"])), call(commands.latexStatus())]);
    const item = plan.ok ? plan.data.items.find((x) => x.id === "tex") : undefined;
    const total = item?.size ?? (status.ok ? (status.data.download_bytes ?? 0) : 0);
    // The artboard shows the "not installed yet" state even when the demo
    // world preinstalled TeX, so seed the progress row for the snapshot.
    const install = total > 0 ? { bytes: Math.round(total * 0.58), total } : undefined;
    openNewProjectSheet({
      title: "When to Retrieve",
      kind: "masters-thesis",
      due: "2027-02-14",
      engine: "latex",
      templateId: "latex-thesis",
      install,
    });
  },
});

registerScreen("00E", {
  description: "Project switcher over the Library",
  route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "library" }),
  setup: async () => {
    setProjectNav({
      counts: { library: 128, reading: 3, notes: 46, manuscript: ".typ", citations: 64, history: "v24" },
      collections: [
        { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
        { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
        { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
        { id: "to-read", label: "To Read", count: 17, color: null },
      ],
    });
    await frame();
    switcher.open();
  },
});
