/**
 * Settings › New projects (Issue 13 §4, board 20H): the six starting answers
 * for a new project. "Existing projects don’t change." Values live where
 * settings-core says: folder, engine and backup in `settings.toml`, writing
 * language in `profile.toml`, citation style in `settings.toml [citations]`,
 * Typst version = the bundled default (constant, read-only).
 */
import { createResource, createSignal, Show } from "solid-js";
import { Button, Popover, SegmentedControl, Select, Toggle } from "~/components";
import { inTauri, type EngineKind, type Profile, type WritingLanguage } from "~/ipc/client";
import { defaultFolder } from "~/lib/paths";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, patchGeneral, profileDoc, settingsDoc, updateProfile, updateSettings } from "../store";
import { patchCitations, STYLES } from "./Citations";
import { pickFolder, tildify } from "./General";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import p from "./Project.module.css";

/** Mirrors `tw_core::project::DEFAULT_TYPST_VERSION` (settings-core report). */
export const DEFAULT_TYPST_VERSION = "0.15.1";

async function homeDir(): Promise<string | undefined> {
  if (!inTauri) return undefined;
  const { homeDir } = await import("@tauri-apps/api/path");
  return homeDir().catch(() => undefined);
}

export function NewProjectsPane() {
  const [home] = createResource(homeDir);
  const [versionOpen, setVersionOpen] = createSignal(false);
  let versionTrigger!: HTMLButtonElement;
  const general = () => settingsDoc().general ?? {};
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((e) => ({ ...e, [key]: msg }));
  const changeGeneral = (key: string, patch: Parameters<typeof patchGeneral>[0]) => {
    setError(key, null);
    return updateSettings(patchGeneral(patch), (e) => setError(key, errorText(e)));
  };
  const changeCitations = (key: string, patch: Parameters<typeof patchCitations>[0]) => {
    setError(key, null);
    return updateSettings(patchCitations(patch), (e) => setError(key, errorText(e)));
  };
  const changeProfile = (key: string, patch: Partial<Profile>) => {
    setError(key, null);
    return updateProfile((p) => ({ ...p, ...patch }), (e) => setError(key, errorText(e)));
  };

  const location = () => {
    const l = general().default_project_location;
    return l ? tildify(l, home()) : defaultFolder();
  };
  const chooseLocation = async () => {
    const path = await pickFolder("Default location for new projects");
    if (path) void changeGeneral("location", { default_project_location: path });
  };

  return (
    <SSection title={t("shell.settings.newProjects.startingAnswers")}>
      <SRow
        title={t("shell.settings.newProjects.folder")}
        subtitle={location()}
        keywords="folder directory location path where save thesis"
        error={errors().location}
        control={
          <div class={s.controls}>
            <Show when={general().default_project_location}>
              <Button
                variant="link"
                tone="muted"
                onClick={() => void changeGeneral("location", { default_project_location: null })}
              >
                {t("shell.settings.general.useDefault", { folder: defaultFolder() })}
              </Button>
            </Show>
            <Button variant="link" onClick={() => void chooseLocation()}>
              {t("shell.settings.choose")}
            </Button>
          </div>
        }
      />
      <SRow
        title={t("shell.settings.newProjects.language")}
        searchSubtitle={t("shell.settings.newProjects.languageHint")}
        keywords="language german english deutsch writing"
        error={errors().language}
        control={
          <Select<WritingLanguage>
            label={t("shell.settings.newProjects.language")}
            value={profileDoc().writing_language ?? "english"}
            onChange={(v) => void changeProfile("language", { writing_language: v })}
            options={[
              { value: "english", label: t("shell.settings.writing.english") },
              { value: "german", label: t("shell.settings.writing.german") },
              { value: "both", label: t("shell.settings.writing.both") },
            ]}
          />
        }
      />
      <SRow
        title={t("shell.settings.newProjects.engine")}
        subtitle={t("shell.settings.newProjects.engineHint")}
        keywords="writing engine typst latex compiler"
        error={errors().engine}
        control={
          <SegmentedControl<EngineKind>
            variant="settings"
            label={t("shell.settings.newProjects.engine")}
            value={general().new_project_engine ?? "typst"}
            onChange={(v) => void changeGeneral("engine", { new_project_engine: v })}
            options={[
              { value: "typst", label: "Typst" },
              { value: "latex", label: "LaTeX" },
            ]}
          />
        }
      />
      <SRow
        title={t("shell.settings.newProjects.typstVersion")}
        keywords="typst version engine compiler default"
        control={
          <div class={s.controls}>
            <span class={s.muted}>{DEFAULT_TYPST_VERSION}</span>
            <Button
              ref={(el) => (versionTrigger = el)}
              variant="link"
              aria-haspopup="dialog"
              aria-expanded={versionOpen()}
              onClick={() => setVersionOpen((v) => !v)}
            >
              {t("shell.settings.editor.change")}
            </Button>
            <Popover
              open={versionOpen()}
              onClose={() => setVersionOpen(false)}
              anchor={versionTrigger}
              placement="bottom-end"
              offset={6}
              width={300}
              material="glass"
              role="dialog"
              label={t("shell.settings.newProjects.typstVersion")}
              autoFocus
            >
              <p class={p.note}>{t("shell.settings.newProjects.typstFixed")}</p>
            </Popover>
          </div>
        }
      />
      <SRow
        title={t("shell.settings.newProjects.citationStyle")}
        keywords="citation style csl ieee apa chicago bibliography"
        error={errors().style}
        control={
          <Select
            label={t("shell.settings.newProjects.citationStyle")}
            value={settingsDoc().citations?.default_style ?? "ieee"}
            options={STYLES.map((o) => ({ value: o.value as string, label: o.label }))}
            onChange={(v) => void changeCitations("style", { default_style: v })}
          />
        }
      />
      <SRow
        title={t("shell.settings.newProjects.backup")}
        subtitle={t("shell.settings.newProjects.backupHint")}
        keywords="backup github repository private"
        error={errors().backup}
        control={
          <Toggle
            size="sm"
            label={t("shell.settings.newProjects.backup")}
            checked={general().new_project_backup ?? true}
            onChange={(v) => void changeGeneral("backup", { new_project_backup: v })}
          />
        }
      />
    </SSection>
  );
}
