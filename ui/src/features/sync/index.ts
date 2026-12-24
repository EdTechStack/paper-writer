/**
 * Sync & backup UI (Issue 4): 10B Settings pane, sidebar footer cloud, 05D
 * conflict banner + review sheet, 00J Open from GitHub. Imported once for its
 * side effects (see `main.tsx`).
 */
import { registerOverlay } from "~/shell/slots";
import { registerAction } from "~/shell/actions";
import { router } from "~/shell/router";
import { toast } from "~/components";
import { t } from "~/i18n";
import { registerSettingsPane } from "~/features/settings";
import { ConflictSheetHost } from "./ConflictSheet";
import { KeychainSheetHost } from "./KeychainSheet";
import { OpenFromGithubHost } from "./OpenFromGithub";
import { SyncPane } from "./SyncPane";
import { backupNow, listenSyncEvents } from "./store";
import "./screens";

registerSettingsPane("sync", SyncPane);
registerOverlay("sync-conflict", ConflictSheetHost);
registerOverlay("open-from-github", OpenFromGithubHost);
registerOverlay("github-keychain", KeychainSheetHost);
listenSyncEvents();
registerAction("backup.now", () => {
  const r = router.current();
  const id = r.kind === "project" || r.kind === "reader" ? r.projectId : null;
  if (!id) {
    toast.show({ title: t("sync.store.openProjectToast"), tone: "info" });
    return;
  }
  void backupNow(id);
});

export { SyncBanners } from "./Banners";
export { BackupIndicator } from "./BackupIndicator";
export { closeConflictReview, openConflictReview } from "./store";
export { openKeychainSheet } from "./KeychainSheet";
export { openOpenFromGithub, closeOpenFromGithub } from "./openFromGithubRequest";
