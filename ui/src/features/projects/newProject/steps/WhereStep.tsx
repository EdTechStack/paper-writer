/** 18K Where is it kept? — folder, GitHub backup, what it means, and what is still loading. */
import { createResource, For, Show } from "solid-js";
import { ProgressBar, Spinner, Toggle } from "~/components";
import { CheckCircleFilled, Cloud, FolderSmall, Lock, RestoreArrow } from "~/design/icons";
import { t } from "~/i18n";
import { call, commands } from "~/ipc/client";
import { joinNative } from "~/lib/paths";
import { computer } from "~/lib/platform";
import { bootstrap } from "~/shell/stores";
import { pickFolder } from "../../actions";
import { prettyPath, slugify } from "../../newProjectForm";
import { shortPath } from "../model";
import { flowInstalls, retryInstalled } from "../installs";
import {
  flowAnswers,
  flowCtx,
  flowTemplate,
  setFlowBackup,
  setFlowLocation,
} from "../store";
import s from "./steps.module.css";

const MB = 1_000_000;

type LoadingItem = { id: string; title: string; bytes: number; total: number };

function loadingItems(): LoadingItem[] {
  const a = flowAnswers();
  if (!a) return [];
  const tpl = flowTemplate();
  const rows: LoadingItem[] = [];
  if (a.engine === "latex" && !flowCtx()?.latexReady) {
    rows.push({ id: "tex", title: t("newProject.where.latexDownloading"), bytes: 0, total: 0 });
  }
  if (tpl && !tpl.installed) {
    rows.push({ id: `template:${tpl.id}`, title: t("newProject.where.templateDownloading", { name: tpl.name }), bytes: 0, total: 0 });
  }
  if (a.engine === "typst" && !(bootstrap()?.components.typst_ready ?? true)) {
    rows.push({ id: "typst-engine", title: t("newProject.where.engineDownloading"), bytes: 0, total: 0 });
  }
  return rows;
}

function stateOf(id: string) {
  return flowInstalls()[id];
}

/** Right side of the last step: green line when everything is installed. */
export function WhereStatus() {
  const allReady = () => {
    const a = flowAnswers();
    if (!a) return false;
    // Same list as the download cards: every needed item must have an installed state.
    if (!loadingItems().every((it) => stateOf(it.id)?.status === "installed")) return false;
    if (flowTemplate() && !flowTemplate()!.installed && stateOf(`template:${flowTemplate()!.id}`)?.status !== "installed") {
      return false;
    }
    return true;
  };
  return (
    <Show when={allReady()}>
      <div class={s.statusReady} data-where-ready>
        <CheckCircleFilled size={14} color="var(--c-success)" />
        <span>{t("newProject.where.allReady")}</span>
      </div>
    </Show>
  );
}

export function WhereStep() {
  const a = () => flowAnswers()!;
  const ctx = () => flowCtx()!;
  const gh = () => bootstrap()?.github ?? null;
  const base = () => prettyPath(a().location ?? ctx().defaultLocation);
  // The app names the folder itself (no spaces, free name), so the step shows that name.
  const [folder] = createResource(
    () => ({ title: a().title.trim(), location: a().location, kind: a().kind }),
    async ({ title, location, kind }) => {
      if (!title) return null;
      const r = await call(commands.newProjectFolder(title, kind, location));
      return r.ok ? r.data : null;
    },
  );
  const fullPath = () => (folder.latest ? joinNative(base(), folder.latest) : base());
  const repo = () => slugify(a().title.trim());
  const backupOn = () => !!(gh() && a().backup);

  const chooseFolder = async () => {
    const path = await pickFolder(t("newProject.where.chooseTitle"));
    if (path) setFlowLocation(path);
  };

  const cards = () => {
    const list = loadingItems();
    return list
      .map((item) => ({ ...item, state: stateOf(item.id) }))
      .filter((x) => !!x.state && x.state.status !== "installed");
  };

  return (
    <>
      <div class={s.folderBlock}>
        <span class={s.label}>{t("newProject.where.folder")}</span>
        <div class={s.folderField}>
          <span class={s.folderIcon} aria-hidden="true">
            <FolderSmall size={16} color="var(--c-accent)" />
          </span>
          <span class={s.folderPath} title={fullPath()}>
            {shortPath(fullPath(), 42)}
          </span>
          <button
            type="button"
            class={s.chooseBtn}
            onClick={() => void chooseFolder()}
          >
            {t("newProject.where.choose")}
          </button>
        </div>
      </div>

      <div class={s.backupWrap}>
        <div class={s.backupCard}>
          <span class={s.backupText}>
            <span class={s.backupTitle}>{t("newProject.where.backup")}</span>
            <Show
              when={backupOn()}
              fallback={
                <span class={s.backupSub}>
                  {t("newProject.where.backupOff", { computer })}
                </span>
              }
            >
              <span class={s.backupSub}>
                {t("newProject.where.backupSub", { owner: gh()!.login, name: repo() })}
              </span>
            </Show>
            <Show when={gh()}>
              <span class={s.backupHint}>{t("newProject.where.backupHint")}</span>
            </Show>
          </span>
          <Show when={gh()}>
            <Toggle
              size="md"
              label={t("newProject.where.backup")}
              checked={a().backup}
              onChange={(on) => setFlowBackup(on)}
            />
          </Show>
        </div>
      </div>

      <div class={s.infoList}>
        <div class={s.infoRow}>
          <span class={s.infoIcon} aria-hidden="true">
            <Lock size={14} color="var(--c-accent)" />
          </span>
          <span class={s.infoText}>
            <span class={s.infoTitle}>{t("newProject.where.private")}</span>
            <span class={s.infoBody}>
              {backupOn()
                ? t("newProject.where.privateBody")
                : t("newProject.where.privateBodyLocal")}
            </span>
          </span>
        </div>
        <Show when={backupOn()}>
          <div class={s.infoRow}>
            <span class={s.infoIcon} aria-hidden="true">
              <Cloud size={14} color="var(--c-accent)" />
            </span>
            <span class={s.infoText}>
              <span class={s.infoTitle}>{t("newProject.where.backedUp")}</span>
              <span class={s.infoBody}>{t("newProject.where.backedUpBody")}</span>
            </span>
          </div>
        </Show>
        <div class={s.infoRow}>
          <span class={s.infoIcon} aria-hidden="true">
            <RestoreArrow size={14} color="var(--c-accent)" />
          </span>
          <span class={s.infoText}>
            <span class={s.infoTitle}>{t("newProject.where.history")}</span>
            <span class={s.infoBody}>{t("newProject.where.historyBody")}</span>
          </span>
        </div>
      </div>

      <For each={cards()}>
        {(item) => (
          <div class={s.downloadCard} data-download={item.id}>
            <Show when={item.state!.status === "downloading"}>
              <div class={s.downloadTop}>
                <Spinner size={14} label={item.title} />
                <span class={s.downloadTitle}>{item.title}</span>
                <Show when={item.state!.total > 0}>
                  <span class={s.downloadAmount}>
                    {t("newProject.where.progress", {
                      done: Math.round(item.state!.bytes / MB),
                      total: Math.round(item.state!.total / MB),
                    })}
                  </span>
                </Show>
              </div>
              <Show when={item.state!.total > 0}>
                <ProgressBar
                  value={Math.min(1, item.state!.bytes / item.state!.total)}
                  height={4}
                  track="row"
                  label={item.title}
                />
              </Show>
              <div class={s.downloadNote}>{t("newProject.where.canCreate")}</div>
            </Show>
            <Show when={item.state!.status === "offline"}>
              <div class={s.downloadTitle}>
                {item.id === "tex" ? t("newProject.where.offlineTitle") : item.title}
              </div>
              <div class={s.downloadBody}>{t("newProject.where.offlineBody")}</div>
              <div class={s.downloadMuted}>{t("newProject.where.offlineBackup")}</div>
            </Show>
            <Show when={item.state!.status === "failed"}>
              <div class={s.downloadTitle}>{item.title}</div>
              <div class={s.downloadBody}>{item.state!.reason ?? t("newProject.engine.failed")}</div>
              <button type="button" class={s.retryLink} onClick={() => retryInstalled(item.id)}>
                {t("newProject.retry")}
              </button>
            </Show>
          </div>
        )}
      </For>
    </>
  );
}
