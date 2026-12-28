/**
 * Toasts for background GitHub backups (`vcs://status`). A new project whose
 * repository needs the browser steps (GitHub App without access yet) stays
 * local and says so here, instead of failing the creation.
 */
import { toast, type ToastOptions } from "~/components/Toast";
import { t } from "~/i18n";
import { events, inTauri, type VcsStatus } from "~/ipc/client";
import { settings } from "./slots";

/** Toast for a `vcs://status` payload, or null when the state needs none. */
export function backupNotice(st: VcsStatus): ToastOptions | null {
  if (st.state === "needs-access")
    return {
      title: t("shell.backup.needsAccessTitle"),
      meta: t("shell.backup.needsAccessMeta"),
      tone: "info",
      actions: [{ label: t("shell.backup.openSettings"), onClick: () => settings.open("project-backup") }],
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
