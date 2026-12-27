/**
 * Settings › This project › Backup (Issue 13 §4, board 20K; 0.9.0's "Sync &
 * Backup", same function): back up to GitHub, last backup, repository, what's
 * backed up and the "Only on this Mac" panel when GitHub isn't set up. Rows are
 * searchable (`SRow` / `SBlock`), and the old page name finds the whole page.
 */
import { createEffect, createSignal, For, Show } from "solid-js";
import { Button, Toggle, toast } from "~/components";
import { CheckCircleFilled, ChevronDown, Laptop } from "~/design/icons";
import type { SyncSettings } from "~/ipc/client";
import { t } from "~/i18n";
import { useScreenReady } from "~/shell/screens";
import { router } from "~/shell/router";
import { now } from "~/shell/stores";
import { SBlock, SRow, SSection } from "~/features/settings/SettingsSearch";
import s from "~/features/settings/SettingsPanel.module.css";
import x from "./SyncPane.module.css";
import { backupDetail, backupSummary, largeFileNotice } from "./model";
import {
  backupNow,
  loadSyncSettings,
  openAccountSettings,
  openRepository,
  revealGitFolder,
  setBackup,
  syncSettingsEntry,
} from "./store";
import { ConnectSheet } from "./ConnectSheet";

function currentProjectId(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

export function SyncPane() {
  const projectId = () => currentProjectId();
  const entry = () => {
    const id = projectId();
    return id ? syncSettingsEntry(id) : undefined;
  };
  const data = (): SyncSettings | null => entry()?.data ?? null;
  const [busy, setBusy] = createSignal(false);
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, message: string | null) => setErrors((e) => ({ ...e, [key]: message }));

  createEffect(() => {
    const id = projectId();
    if (!id) return;
    void loadSyncSettings(id);
  });
  useScreenReady(() => !projectId() || !!(entry() && !entry()!.loading));

  return (
    <Show
      when={projectId()}
      fallback={
        <SSection title={t("sync.pane.backupSection")}>
          <SRow title={t("sync.pane.openProject")} subtitle={t("sync.pane.openProjectDetail")} />
        </SSection>
      }
    >
      {(id) => (
        <>
          <Show when={entry()?.error}>
            {(e) => (
              <SSection title={t("sync.pane.backupSection")}>
                <SRow
                  title={t("sync.pane.unavailable")}
                  subtitle={e().message}
                  keywords="backup sync unavailable error github"
                  control={
                    <Button variant="link" onClick={() => void loadSyncSettings(id(), true)}>
                      {t("sync.pane.tryAgain")}
                    </Button>
                  }
                />
              </SSection>
            )}
          </Show>
          <Show when={data()}>
            {(st) => (
              <SyncBody
                projectId={id()}
                settings={st()}
                busy={busy()}
                setBusy={setBusy}
                errors={errors()}
                setError={setError}
              />
            )}
          </Show>
        </>
      )}
    </Show>
  );
}

function SyncBody(props: {
  projectId: string;
  settings: SyncSettings;
  busy: boolean;
  setBusy: (v: boolean) => void;
  errors: Record<string, string | null>;
  setError: (key: string, message: string | null) => void;
}) {
  const st = () => props.settings;
  const repo = () => st().repository;
  const [connectOpen, setConnectOpen] = createSignal(false);

  const backup = async () => {
    props.setBusy(true);
    props.setError("backup", null);
    await backupNow(props.projectId);
    props.setBusy(false);
  };

  const openConnect = () => {
    props.setError("repository", null);
    setConnectOpen(true);
  };

  const setup = () => {
    if (st().github_connected) openConnect();
    else openAccountSettings();
  };

  return (
    <>
      <SSection title={t("sync.pane.backupSection")}>
        <Show when={repo()}>
          <SRow
            title={t("sync.pane.backupToGithub")}
            subtitle={t("sync.pane.backupToGithubDetail")}
            keywords="backup github sync automatic toggle repository"
            error={props.errors.auto ?? null}
            control={
              <Toggle
                size="sm"
                label={t("sync.pane.backupToGithub")}
                checked={st().backup}
                onChange={(on) => void changeBackup(props, on)}
              />
            }
          />
          <Show when={st().backup}>
            <StatusRow
              status={st().status}
              busy={props.busy}
              error={props.errors.backup ?? null}
              onBackup={backup}
            />
            <RepositoryRow settings={st()} error={props.errors.repository ?? null} onChange={openConnect} />
          </Show>
        </Show>
        <SRow
          title={t("sync.pane.whatsBackedUp")}
          subtitle={t("sync.pane.whatsBackedUpDetail")}
          keywords="backup what's backed up writing notes highlights papers pdfs"
        />
        <For each={st().status.large_files}>
          {(file) => (
            <SRow
              title={largeFileNotice(file)}
              subtitle={t("sync.pane.largeFileDetail")}
              keywords="large file too big backup upload pdf"
            />
          )}
        </For>
      </SSection>

      <Advanced projectId={props.projectId} />

      <Show when={!repo() || !st().backup}>
        <SSection title={t("sync.pane.localOnlySection")}>
          <SBlock
            title={t("sync.pane.localOnlyTitle")}
            subtitle={t("sync.pane.localOnlyBody")}
            keywords="only on this mac local only set up sync backup github"
          >
            <LocalOnlyPanel error={props.errors.repository ?? null} onSetup={setup} />
          </SBlock>
        </SSection>
      </Show>

      <ConnectSheet
        projectId={props.projectId}
        open={connectOpen()}
        onClose={() => setConnectOpen(false)}
        onConnected={() => {
          setConnectOpen(false);
          toast.show({ title: t("sync.pane.connectedToast"), meta: t("sync.pane.connectedToastMeta"), tone: "success" });
        }}
        onDisconnected={() => {
          setConnectOpen(false);
          toast.show({ title: t("sync.pane.disconnectedToast"), tone: "info" });
        }}
      />
    </>
  );
}

// ── Backup rows ─────────────────────────────────────────────────────────────

function RepositoryRow(props: { settings: SyncSettings; error: string | null; onChange: () => void }) {
  const repo = () => props.settings.repository!;
  const privateText = () =>
    repo().private === false ? t("sync.pane.repositoryPublic") : t("sync.pane.repositoryPrivate");
  return (
    <SRow
      title={t("sync.pane.repository")}
      subtitle={`${repo().display} · ${privateText()}`}
      richSubtitle={
        <>
          <button type="button" class={x.repoLink} onClick={() => openRepository(repo().html_url)}>
            {repo().display}
          </button>
          <span>
            {" · "}
            {privateText()}
          </span>
        </>
      }
      keywords={`repository github repo remote change ${repo().display}`}
      error={props.error}
      control={
        <Button variant="link" onClick={props.onChange}>
          {t("sync.pane.change")}
        </Button>
      }
    />
  );
}

function StatusRow(props: {
  status: SyncSettings["status"];
  busy: boolean;
  error: string | null;
  onBackup: () => Promise<void>;
}) {
  const icon = () => {
    switch (props.status.state) {
      case "failed":
      case "not-connected":
      case "needs-access":
        return <CheckCircleFilled size={14} color="var(--c-warning)" />;
      case "local-only":
        return <CheckCircleFilled size={14} color="var(--c-text-5)" />;
      default:
        return <CheckCircleFilled size={14} color="var(--c-success)" />;
    }
  };
  return (
    <SRow
      title={backupSummary(props.status, now())}
      badge={icon()}
      subtitle={backupDetail(props.status)}
      keywords="backup status backed up last backup waiting offline failed github"
      error={props.error}
      control={
        <Button variant="secondary" class={x.rowButton} loading={props.busy} onClick={() => void props.onBackup()}>
          {t("sync.pane.backUpNow")}
        </Button>
      }
    />
  );
}

// ── Only on this Mac (no repository yet) ────────────────────────────────────

function LocalOnlyPanel(props: { error: string | null; onSetup: () => void }) {
  return (
    <div class={x.localOnly}>
      <Laptop size={18} color="var(--c-text-3)" />
      <div class={x.localOnlyText}>
        <div class={x.localOnlyTitle}>{t("sync.pane.localOnlyTitle")}</div>
        <div class={x.localOnlyBody}>{t("sync.pane.localOnlyBody")}</div>
        <Show when={props.error}>
          <span class={s.rowError} role="alert">
            {props.error}
          </span>
        </Show>
      </div>
      <Button variant="secondary" class={x.rowButton} onClick={props.onSetup}>
        {t("sync.pane.setUp")}
      </Button>
    </div>
  );
}

// ── Advanced ────────────────────────────────────────────────────────────────

function Advanced(props: { projectId: string }) {
  return (
    <SBlock
      title={t("sync.pane.advanced")}
      subtitle={t("sync.pane.advancedText")}
      keywords="advanced project folder show in finder explorer file manager show folder"
    >
      <div class={x.advanced}>
        <div class={x.advancedHead}>
          <ChevronDown size={10} />
          <span>{t("sync.pane.advanced")}</span>
        </div>
        <div class={x.advancedRow}>
          <span class={x.advancedText}>{t("sync.pane.advancedText")}</span>
          <Button variant="link" class={x.link13} onClick={() => revealGitFolder(props.projectId)}>
            {t("sync.pane.showFolder")}
          </Button>
        </div>
      </div>
    </SBlock>
  );
}

async function changeBackup(
  props: { projectId: string; setError: (k: string, m: string | null) => void },
  enabled: boolean,
) {
  props.setError("auto", null);
  const r = await setBackup(props.projectId, enabled);
  if (!r.ok) props.setError("auto", r.message ?? t("sync.pane.changeFailed"));
}
