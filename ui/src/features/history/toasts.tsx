/**
 * Toasts for version saves and restores (§1.3, §3): "Saved v25 · Backing up…"
 * updates in place to "Backed up" from the `vcs://backup` event; a restore toast
 * carries "Undo", which restores the "Before restoring" version.
 */
import { toast } from "~/components/Toast";
import { DrawnCheck } from "~/features/write/DrawnCheck";
import { t } from "~/i18n";
import { events, inTauri } from "~/ipc/client";
import { api, type RestoreResult } from "./api";
import { invalidate } from "./store";

type PendingSave = { toastId: string; projectId: string };

let pending: PendingSave | null = null;
let listening = false;

function backupMeta(state: string): string | null {
  switch (state) {
    case "pushing":
      return t("history.toast.backingUp");
    case "idle":
      return t("history.toast.backedUp");
    case "local-only":
      return t("history.toast.onlyThisMac");
    case "not-connected":
      return t("history.toast.notBackedUp");
    case "failed":
      return t("history.toast.backupFailed");
    default:
      return null;
  }
}

/** Subscribe once; updates the last save toast when the backup state changes. */
export function listenBackupToasts() {
  if (listening || !inTauri) return;
  listening = true;
  void events.vcsBackup.listen((e) => {
    if (!pending || pending.projectId !== e.payload.project_id) return;
    const meta = backupMeta(e.payload.state);
    if (meta) toast.update(pending.toastId, { meta });
    if (e.payload.state === "idle" || e.payload.state === "failed" || e.payload.state === "local-only") pending = null;
  });
}

/** "Saved v25 · Backing up…" → "Backed up" (when connected). */
export function toastSaved(projectId: string, label: string) {
  const id = toast.show({
    title: t("history.toast.saved", { label }),
    meta: t("history.toast.backingUp"),
    tone: "success",
    icon: <DrawnCheck />,
  });
  pending = { toastId: id, projectId };
}

export function toastSavedOffline(projectId: string, label: string) {
  toast.show({
    title: t("history.toast.saved", { label }),
    meta: t("history.toast.onlyThisMac"),
    tone: "success",
    icon: <DrawnCheck />,
  });
  void projectId;
}

export function toastError(title: string, message: string) {
  toast.show({ title, meta: message, tone: "error" });
}

/** "Restored v23" + Undo (the undo restores the kept "Before restoring" version). */
export function toastRestored(projectId: string, result: RestoreResult) {
  const id = toast.show({
    title: result.toast_title,
    meta: result.before_version != null ? t("history.toast.keptAs", { label: `v${result.before_version}` }) : undefined,
    tone: "success",
    icon: <DrawnCheck />,
    duration: 8000,
    actions: [
      {
        label: t("history.toast.undo"),
        onClick: () => {
          toast.dismiss(id);
          void undoRestore(projectId, result);
        },
      },
    ],
  });
}

export async function undoRestore(projectId: string, restored: RestoreResult) {
  const r = await api().undoRestore(projectId, restored.undo_token);
  if (!r.ok) {
    toastError(t("history.toast.undoFailed"), r.error.message);
    return;
  }
  invalidate(projectId);
  toast.show({
    title:
      restored.before_version != null
        ? t("history.toast.backTo", { label: `v${restored.before_version}` })
        : t("history.toast.restoreUndone"),
    tone: "success",
    icon: <DrawnCheck />,
  });
}

/** Tests only. */
export function resetToasts() {
  pending = null;
}
