/**
 * Sidebar footer cloud (Issue 4 §4.1 / 10B): grey when idle, accent while
 * backing up, orange when it failed, crossed out for "Only on this Mac".
 * Tooltip has the details; click opens This project › Backup (or the conflict
 * review when changes from another device are waiting).
 */
import { createEffect, onCleanup, Show } from "solid-js";
import { Cloud, CloudOff } from "~/design/icons";
import { bindPress } from "~/design/motion";
import { Spinner } from "~/components/Spinner";
import { Tooltip } from "~/components/Tooltip";
import { t } from "~/i18n";
import { router } from "~/shell/router";
import { settings } from "~/shell/slots";
import { now } from "~/shell/stores";
import { backupRowSubtitle, backupSummary, cloudTone, retryHint } from "./model";
import { backupStatus, ensureBackupStatus, openConflictReview } from "./store";
import s from "./BackupIndicator.module.css";

export function BackupIndicator() {
  const projectId = () => {
    const r = router.current();
    return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
  };
  const status = () => {
    const id = projectId();
    const s = id ? backupStatus(id) : null;
    return s ?? null;
  };

  createEffect(() => {
    const id = projectId();
    if (id) void ensureBackupStatus(id);
  });

  const open = () => {
    const id = projectId();
    const st = status();
    if (!id) return;
    if (st && st.conflicts > 0) openConflictReview(id);
    else settings.open("project-backup");
  };

  return (
    <Show when={projectId()}>
      {(id) => (
        <Tooltip placement="top" content={<CloudTip projectId={id()} />}>
          <button
            ref={(el) => onCleanup(bindPress(el))}
            type="button"
            class={s.cloud}
            data-tone={status() ? cloudTone(status()!.state) : "off"}
            aria-label={status() ? t("sync.tip.backupLabel", { summary: backupSummary(status()!, now()) }) : t("sync.tip.backupStatus")}
            onClick={open}
          >
            <Show
              when={status()?.state === "pushing"}
              fallback={
                <Show when={status()?.state === "local-only"} fallback={<Cloud size={14} />}>
                  <CloudOff size={14} />
                </Show>
              }
            >
              {/* D4: a spinner only while a real backup request runs. */}
              <Spinner size={12} tone="accent" />
            </Show>
            <Show when={status() && status()!.conflicts > 0}>
              <span class={s.dot} aria-hidden="true" />
            </Show>
          </button>
        </Tooltip>
      )}
    </Show>
  );
}

function CloudTip(props: { projectId: string }) {
  const st = () => {
    const s = backupStatus(props.projectId);
    return s ?? null;
  };
  return (
    <Show when={st()} fallback={<span>{t("sync.tip.backupStatus")}</span>}>
      {(status) => (
        <span class={s.tip}>
          <span class={s.tipTitle}>{backupSummary(status(), now())}</span>
          <span class={s.tipMeta}>{backupRowSubtitle(status(), now())}</span>
          <Show when={status().conflicts > 0}>
            <span class={s.tipWarn}>
              {status().conflicts === 1
                ? t("sync.tip.oneFileReview")
                : t("sync.tip.filesReview", { count: status().conflicts })}
            </span>
          </Show>
          <Show when={retryHint(status(), now())}>
            {(hint) => <span class={s.tipMeta}>{hint()}</span>}
          </Show>
          <Show when={status().large_files.length > 0}>
            <span class={s.tipMeta}>
              {status().large_files.length === 1
                ? t("sync.tip.oneFileLarge")
                : t("sync.tip.filesLarge", { count: status().large_files.length })}
            </span>
          </Show>
        </span>
      )}
    </Show>
  );
}
