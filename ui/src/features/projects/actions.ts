/**
 * Project actions shared by 00B (cards, hero, context menu), 00C (import) and
 * 00E (switcher). Mutations are optimistic (overview §2 "Instant"): the store
 * changes first, Rust persists, errors roll back and surface as a toast.
 */
import { createSignal } from "solid-js";
import { toast } from "~/components";
import { flip } from "~/design/motion";
import { t } from "~/i18n";
import { call, commands, inTauri, type AppError, type ProjectSummary } from "~/ipc/client";
import { optimistic } from "~/lib/optimistic";
import { cloudService, defaultFolder } from "~/lib/paths";
import { router } from "~/shell/router";
import { settings as settingsSlot } from "~/shell/slots";
import { refetchProjects, setProjectStatus } from "~/shell/stores";
import { openAdoptSheet } from "~/features/adopt/request";

// Projects hidden from the current list while an archive/remove is in flight
// (the `projects://changed` refetch then makes it permanent).
const [hidden, setHidden] = createSignal<ReadonlySet<string>>(new Set());
export { hidden as hiddenProjects };

function hide(id: string, on: boolean) {
  setHidden((s) => {
    const next = new Set(s);
    if (on) next.add(id);
    else next.delete(id);
    return next;
  });
}

/** B3: a leaving card fades in place (ghost) while the grid closes the gap. */
function hideWithMotion(p: ProjectSummary) {
  const grid = document.querySelector<HTMLElement>("[data-project-grid]");
  if (!grid) {
    hide(p.id, true);
    return;
  }
  void flip(
    grid,
    () => {
      hide(p.id, true);
    },
    { ghost: true },
  );
}

const fail = (title: string) => (e: AppError) => toast.show({ title, meta: e.message, tone: "error" });

/**
 * Open a project at Manuscript: navigate immediately, register the open in the
 * background (marks it recent, starts the watcher). App-made LaTeX projects
 * are editable like Typst ones. A project that still needs LaTeX setup
 * (`read_only`, 6b) opens the Set up sheet instead of a read-only editor.
 */
export function openProject(p: Pick<ProjectSummary, "id" | "path" | "missing" | "read_only" | "engine">) {
  if (p.missing) return;
  if (p.read_only) {
    void openProjectSetup(p.id, p.path);
    return;
  }
  openProjectDirect(p.id);
}

/** Navigate to the manuscript and register the open (no read-only check). */
export function openProjectDirect(id: string) {
  router.navigate({ kind: "project", projectId: id, view: "manuscript" });
  void call(commands.projectsOpen(id)).then((r) => {
    if (!r.ok) fail("Couldn’t open the project")(r.error);
  });
}

/**
 * "Project Settings…" from All Projects: open that project first, then Settings › Project.
 * A project that still needs LaTeX setup (`read_only`) shows the Set up sheet instead.
 */
export function openProjectSettings(p: Pick<ProjectSummary, "id" | "path" | "missing" | "read_only">) {
  if (p.missing) return;
  if (p.read_only) {
    void openProjectSetup(p.id, p.path);
    return;
  }
  openProjectDirect(p.id);
  settingsSlot.open("project");
}

/** `read_only` project (old foreign LaTeX): detect and show the Set up sheet; fall back to opening. */
export async function openProjectSetup(id: string, path: string) {
  const r = await call(commands.adoptDetect(path));
  if (!r.ok) {
    fail("Couldn’t set up this LaTeX project")(r.error);
    return;
  }
  if (!r.data) {
    openProjectDirect(id);
    return;
  }
  openAdoptSheet({ detection: r.data, discardPath: null });
}

export function revealProject(id: string) {
  void call(commands.projectsRevealInFinder(id)).then((r) => {
    if (!r.ok) fail("Couldn’t reveal the folder")(r.error);
  });
}

export function toggleSubmitted(p: ProjectSummary) {
  return setProjectStatus(p.id, p.status === "submitted" ? "writing" : "submitted", (message) =>
    toast.show({ title: "Couldn’t change the status", meta: message, tone: "error" }),
  );
}

/** Archive / unarchive. The card leaves the current list right away. */
export function setArchived(p: ProjectSummary, archived: boolean, keepVisible = false) {
  return optimistic(
    () => {
      if (!keepVisible) hideWithMotion(p);
      return () => hide(p.id, false);
    },
    async () => {
      const r = await call(commands.projectsArchive(p.id, archived));
      if (r.ok) await refetchProjects();
      hide(p.id, false);
      return r;
    },
    fail(archived ? "Couldn’t archive the project" : "Couldn’t restore the project"),
  );
}

/** Remove from the list (files stay on disk). */
export function removeProject(p: ProjectSummary) {
  return optimistic(
    () => {
      hideWithMotion(p);
      return () => hide(p.id, false);
    },
    async () => {
      const r = await call(commands.projectsRemove(p.id));
      if (r.ok) {
        await refetchProjects();
        toast.show({ title: `Removed “${p.short_title ?? p.title}” from the list`, meta: "The folder stays on disk.", tone: "info" });
      }
      hide(p.id, false);
      return r;
    },
    fail("Couldn’t remove the project"),
  );
}

/** Native folder picker (`@tauri-apps/plugin-dialog`). `null` = cancelled or unavailable. */
export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, multiple: false, title });
  return typeof picked === "string" ? picked : null;
}

/** Outcome of "Import existing project…". `adopt` = the Set up sheet took over. */
export type FolderImport =
  | { kind: "cancelled" }
  | { kind: "adopt" }
  | { kind: "done"; project: ProjectSummary }
  | { kind: "error"; message: string };

/**
 * "Import existing project…": pick a folder, detect a LaTeX folder that still
 * needs setup → Set up sheet; otherwise `projects_import_folder` as before.
 */
export async function importProjectFolder(): Promise<FolderImport> {
  const path = await pickFolder("Import existing project");
  if (!path) return { kind: "cancelled" };
  return importFolderAt(path);
}

/** The detected picker path (exported for tests and the no-main "Choose Another Folder…" link). */
export async function importFolderAt(path: string): Promise<FolderImport> {
  const detection = await call(commands.adoptDetect(path));
  if (!detection.ok) {
    toast.show({ title: "Couldn’t read the folder", meta: detection.error.message, tone: "error" });
    return { kind: "error", message: detection.error.message };
  }
  if (detection.data) {
    openAdoptSheet({ detection: detection.data, discardPath: null });
    return { kind: "adopt" };
  }
  const r = await call(commands.projectsImportFolder(path));
  if (r.ok) {
    await refetchProjects();
    router.navigate({ kind: "project", projectId: r.data.id, view: "manuscript" });
    const service = cloudService(path);
    if (service) {
      toast.show({
        title: t("shell.projects.cloudTitle", { service }),
        meta: t("shell.projects.cloudMeta", { folder: defaultFolder() }),
        tone: "error",
        duration: 12_000,
      });
    }
    return { kind: "done", project: r.data };
  }
  return { kind: "error", message: r.error.message };
}

/** "Folder not found · Locate…": point the registry row at the moved folder. */
export async function locateProject(p: ProjectSummary) {
  const path = await pickFolder(t("shell.projects.locateTitle", { name: p.short_title ?? p.title }));
  if (!path) return;
  const r = await call(commands.projectsLocate(p.id, path));
  if (!r.ok) return fail(t("shell.projects.locateFailed"))(r.error);
  await refetchProjects();
}
