/**
 * Toasts for background GitHub backups (`vcs://status`). A new project whose
 * repository needs the browser steps (GitHub App without access yet) stays
 * local and says so here, instead of failing the creation.
 */
import { toast, type ToastOptions } from "~/components/Toast";
import { t } from "~/i18n";
import { events, inTauri, type VcsStatus } from "~/ipc/client";
import { router } from "./router";
import { settings } from "./slots";
import { ensureProjectSummary, projectById } from "./stores";
import { openProject } from "~/features/projects/actions";

/**
 * Open Settings › This project › Backup for the project the notice belongs to,
 * opening that project first. A missing or not-yet-set-up project has no Backup
 * page yet: its account-level answer is Settings › Account.
 */
async function openBackupSettings(projectId: string): Promise<void> {
  const project = projectById(projectId) ?? (await ensureProjectSummary(projectId));
  if (!project || project.missing || project.read_only) {
    settings.open("account");
    return;
  }
  const route = router.current();
  const isOpen = (route.kind === "project" || route.kind === "reader") && route.projectId === projectId;
  if (!isOpen) openProject(project); // an open project keeps its view
  settings.open("project-backup");
}

/** Toast for a `vcs://status` payload, or null when the state needs none. */
export function backupNotice(st: VcsStatus): ToastOptions | null {
  if (st.state === "needs-access")
    return {
      title: t("shell.backup.needsAccessTitle"),
      meta: t("shell.backup.needsAccessMeta"),
      tone: "info",
      actions: [{ label: t("shell.backup.openSettings"), onClick: () => void openBackupSettings(st.project_id) }],
    };
  if (st.state === "failed")
    return {
      title: t("shell.backup.failedTitle"),
      meta: st.message ?? undefined,
      tone: "error",
      // An expired sign-in is fixed in Settings › Account ("Reconnect…").
      actions: st.message?.includes("reconnect")
        ? [{ label: t("shell.backup.openSettings"), onClick: () => settings.open("account") }]
        : undefined,
    };
  return null;
}

let listening = false;
export function listenBackupNotices() {
  if (listening || !inTauri) return;
  listening = true;
  void events.vcsStatus.listen((e) => {
    const t = backupNotice(e.payload);
    if (t) toast.show(t);
  });
}
