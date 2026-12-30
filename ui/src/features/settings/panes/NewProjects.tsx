/**
 * Settings › New projects (Issue 13 §4, board 20H): the six starting answers
 * for a new project. "Existing projects don’t change." Values live where
 * settings-core says: folder, engine and backup in `settings.toml`, writing
 * language in `profile.toml`, citation style in `settings.toml [citations]`
 * (Issue 11: null = the template's own style). The engine follows the last
 * project or the onboarding answer until it is chosen here.
 * Typst version = the bundled default from the Rust bootstrap (read-only).
 */
import { createResource, createSignal, onMount, Show } from "solid-js";
import { Button, SegmentedControl, Select, Toggle } from "~/components";
import { call, commands, inTauri, type EngineKind, type Profile, type WritingLanguage } from "~/ipc/client";
import { cloudService, defaultFolder } from "~/lib/paths";
import { bootstrap } from "~/shell/stores";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, patchGeneral, profileDoc, settingsDoc, updateProfile, updateSettings } from "../store";
import { pickFolder, tildify } from "./General";
import { t } from "~/i18n";
import { CitationStyleRowButton } from "~/features/citations/styles/CitationStyleRow";
import { openCitationStyleSheet } from "~/features/citations/styles/request";
import { loadStyleTable, styleTable } from "~/features/citations/styles/table";
import s from "../SettingsPanel.module.css";

async function homeDir(): Promise<string | undefined> {
  if (!inTauri) return undefined;
  const { homeDir } = await import("@tauri-apps/api/path");
  return homeDir().catch(() => undefined);
}

export function NewProjectsPane() {
  const [home] = createResource(homeDir);
  const general = () => settingsDoc().general ?? {};
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((e) => ({ ...e, [key]: msg }));
  const changeGeneral = (key: string, patch: Parameters<typeof patchGeneral>[0]) => {
    setError(key, null);
    return updateSettings(patchGeneral(patch), (e) => setError(key, errorText(e)));
  };
  const changeProfile = (key: string, patch: Partial<Profile>) => {
    setError(key, null);
    return updateProfile((p) => ({ ...p, ...patch }), (e) => setError(key, errorText(e)));
  };

  // What New Project starts with while nothing is chosen here.
  const [startEngine] = createResource(async () => {
    const r = await call(commands.newProjectDefaultEngine());
    return r.ok ? r.data : undefined;
  });
  onMount(() => void loadStyleTable());
  const defaultStyle = () => settingsDoc().citations?.default_style ?? null;
  const styleName = () => {
    const id = defaultStyle();
    if (!id) return t("citations.picker.templateDefault");
    return styleTable().find((x) => x.id === id)?.name ?? id;
  };

  const location = () => {
    const l = general().default_project_location;
    return l ? tildify(l, home()) : defaultFolder();
  };
  const cloud = () => cloudService(general().default_project_location ?? "");
  const chooseLocation = async () => {
    const path = await pickFolder("Default location for new projects");
    if (path) void changeGeneral("location", { default_project_location: path });
  };

  return (
    <SSection title={t("shell.settings.newProjects.startingAnswers")}>
      <SRow
        title={t("shell.settings.newProjects.folder")}
        subtitle={cloud() ? `${location()} · ${t("shell.settings.general.cloudHint", { service: cloud()! })}` : location()}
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
            class={s.select150}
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
            value={general().new_project_engine ?? startEngine() ?? "typst"}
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
        subtitle={t("shell.settings.newProjects.typstHint")}
        keywords="typst version engine compiler default"
        control={<span class={s.muted}>{bootstrap()?.default_typst_version ?? ""}</span>}
      />
      <SRow
        title={t("shell.settings.newProjects.citationStyle")}
        subtitle={t("shell.settings.newProjects.citationStyleHint")}
        keywords="citation style csl ieee apa chicago bibliography"
        control={
          <CitationStyleRowButton
            variant="settings"
            label={t("shell.settings.newProjects.citationStyle")}
            name={styleName()}
            onClick={() => openCitationStyleSheet({ kind: "default", current: defaultStyle() })}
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
