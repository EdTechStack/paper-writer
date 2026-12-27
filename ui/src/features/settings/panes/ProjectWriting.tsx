/**
 * Settings › This project › Writing (Issue 13 §4, board 20J): the two project
 * overrides (spell-check languages, default export) and the compiler. Before
 * an override the row shows the general value ("Same as all projects (…) ·
 * Change"); afterwards "Only here: … · Use general setting". Overrides write
 * `thesis.toml` only (`project_settings_update`), never `settings.toml`.
 */
import { createEffect, createResource, createSignal, on, Show } from "solid-js";
import { Button, Popover, Select } from "~/components";
import { call, commands, type LatexCompiler } from "~/ipc/client";
import { router } from "~/shell/router";
import { settings as settingsSlot } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { refetchProjects } from "~/shell/stores";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc } from "../store";
import {
  loadProjectSettings,
  openProjectId,
  projectSettingsEntry,
  projectSettingsOf,
  projectSummaryFor,
  updateProjectSetting,
} from "../projectSettings";
import { VersionPicker } from "./Editor";
import { BUILTIN_PRESETS } from "./Export";
import { InstallingDetail, SpellSelect, shortSpellLabel, type InstallingDictionary } from "./SpellLanguages";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import p from "./Project.module.css";

const COMPILER_LABEL: Record<LatexCompiler, string> = {
  pdflatex: "pdfLaTeX",
  xelatex: "XeLaTeX",
  lualatex: "LuaLaTeX",
};

function presetLabel(id: string): string {
  return BUILTIN_PRESETS.find((x) => x.value === id)?.label ?? id;
}

function presetOptions(current: string | null) {
  const base = BUILTIN_PRESETS.map((x) => ({ value: x.value as string, label: x.label }));
  return current && !base.some((x) => x.value === current) ? [...base, { value: current, label: current }] : base;
}

export function ProjectWritingPane() {
  const id = () => openProjectId();
  const summary = () => projectSummaryFor(id());
  const entry = () => projectSettingsEntry(id());
  const data = () => projectSettingsOf(id());
  const readOnly = () => !!summary()?.read_only;
  const broken = () => !data() && !!entry()?.error;
  const isLatex = () => summary()?.engine === "latex";

  createEffect(on(id, (pid) => void loadProjectSettings(pid), { defer: false }));

  const [compiler] = createResource(
    () => (isLatex() ? id() : null),
    async (pid) => {
      if (!pid) return null;
      const r = await call(commands.frontmatterGet(pid));
      if (!r.ok || !r.data.latex) return null;
      return r.data.latex.spec.compiler;
    },
  );
  useScreenReady(
    () => !id() || readOnly() || !!data() || broken() || (isLatex() && compiler.loading),
  );

  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((x) => ({ ...x, [key]: msg }));
  const [installing, setInstalling] = createSignal<InstallingDictionary | null>(null);
  const [pinned, setPinned] = createSignal<string | null>(null);
  const [pinOpen, setPinOpen] = createSignal(false);
  let pinTrigger!: HTMLButtonElement;

  createEffect(
    on(id, () => {
      setErrors({});
      setInstalling(null);
      setPinned(null);
      setPinOpen(false);
    }),
  );

  const generalSpell = () => settingsDoc().editor?.spell_languages ?? ["en_US"];
  const generalPreset = () => settingsDoc().export?.default_preset ?? "submission";
  const typstVersion = () => pinned() ?? summary()?.engine_version ?? "0.15.1";

  const change = (key: string, change: Parameters<typeof updateProjectSetting>[1]) => {
    const pid = id();
    if (!pid) return Promise.resolve(null);
    setError(key, null);
    return updateProjectSetting(pid, change, (e) => {
      if (openProjectId() === pid) setError(key, errorText(e));
    });
  };

  const startSpellOverride = () => {
    setError("spell", null);
    void change("spell", { setting: "spell_languages", value: [...generalSpell()] });
  };
  const clearSpellOverride = () => void change("spell", { setting: "spell_languages", value: null });

  const startExportOverride = () => {
    setError("export", null);
    void change("export", { setting: "default_preset", value: generalPreset() });
  };
  const clearExportOverride = () => void change("export", { setting: "default_preset", value: null });

  const openDocumentSettings = () => {
    const pid = id();
    if (!pid) return;
    settingsSlot.close();
    router.navigate({ kind: "project", projectId: pid, view: "frontmatter" });
  };

  return (
    <Show when={id()} fallback={<div class={p.quietText}>{t("shell.settings.noProject")}</div>}>
      <Show
        when={!readOnly() && !broken()}
        fallback={
          <div class={p.quiet} role="status">
            <div class={p.quietTitle}>{t("shell.settings.project.settingsUnavailable")}</div>
            <div class={p.quietText}>
              {readOnly() ? t("shell.settings.project.readOnly") : t("shell.settings.project.broken")}
            </div>
          </div>
        }
      >
        <Show when={data()}>
          {(d) => (
            <>
              <SSection title={t("shell.settings.writing.spelling")}>
                <SRow
                  title={t("shell.settings.writing.spellLanguages")}
                  subtitle={
                    d().spell_languages
                      ? `${t("shell.settings.writing.onlyHere")} ${shortSpellLabel(d().spell_languages!)}`
                      : t("shell.settings.writing.sameAsAll", { value: shortSpellLabel(generalSpell()) })
                  }
                  richSubtitle={
                    d().spell_languages ? (
                      <>
                        <strong class={p.onlyHere}>{t("shell.settings.writing.onlyHere")}</strong>{" "}
                        {shortSpellLabel(d().spell_languages!)}
                      </>
                    ) : undefined
                  }
                  keywords="spell check spell-check languages spelling dictionary language german english same as all projects only here override project"
                  error={errors().spell}
                  detail={
                    <Show when={installing()}>
                      <span class={p.installing}>
                        <InstallingDetail info={installing()} />
                      </span>
                    </Show>
                  }
                  control={
                    <Show
                      when={d().spell_languages}
                      fallback={
                        <Button variant="link" onClick={startSpellOverride}>
                          {t("shell.settings.writing.change")}
                        </Button>
                      }
                    >
                      {(langs) => (
                        <div class={p.overrideControl}>
                          <Button variant="link" onClick={clearSpellOverride}>
                            {t("shell.settings.writing.useGeneral")}
                          </Button>
                          <SpellSelect
                            active={langs()}
                            width={190}
                            label={t("shell.settings.writing.spellLanguages")}
                            onChange={(next) => void change("spell", { setting: "spell_languages", value: next })}
                            onError={(msg) => setError("spell", msg)}
                            onInstalling={setInstalling}
                          />
                        </div>
                      )}
                    </Show>
                  }
                />
              </SSection>
              <SSection title={t("shell.settings.writing.exportSection")}>
                <SRow
                  title={t("shell.settings.writing.defaultExport")}
                  subtitle={
                    d().default_preset
                      ? `${t("shell.settings.writing.onlyHere")} ${presetLabel(d().default_preset!)}`
                      : t("shell.settings.writing.sameAsAll", { value: presetLabel(generalPreset()) })
                  }
                  richSubtitle={
                    d().default_preset ? (
                      <>
                        <strong class={p.onlyHere}>{t("shell.settings.writing.onlyHere")}</strong>{" "}
                        {presetLabel(d().default_preset!)}
                      </>
                    ) : undefined
                  }
                  keywords="default export preset submission review source university supervisor export same as all projects only here override project"
                  error={errors().export}
                  control={
                    <Show
                      when={d().default_preset}
                      fallback={
                        <Button variant="link" onClick={startExportOverride}>
                          {t("shell.settings.writing.change")}
                        </Button>
                      }
                    >
                      {(preset) => (
                        <div class={p.overrideControl}>
                          <Button variant="link" onClick={clearExportOverride}>
                            {t("shell.settings.writing.useGeneral")}
                          </Button>
                          <Select
                            class={p.select190}
                            label={t("shell.settings.writing.defaultExport")}
                            value={preset()}
                            options={presetOptions(preset())}
                            onChange={(v) => void change("export", { setting: "default_preset", value: v })}
                          />
                        </div>
                      )}
                    </Show>
                  }
                />
              </SSection>
              <SSection title={t("shell.settings.writing.compiler")}>
                <Show
                  when={isLatex()}
                  fallback={
                    <SRow
                      title={t("shell.settings.writing.typstVersion")}
                      subtitle={t("shell.settings.writing.typstHint")}
                      keywords="typst version compiler pin engine typst compiler"
                      control={
                        <div class={s.controls}>
                          <span class={s.muted}>{`${typstVersion()} ${t("shell.settings.editor.pinned")}`}</span>
                          <Button
                            ref={(el) => (pinTrigger = el)}
                            variant="link"
                            aria-haspopup="dialog"
                            aria-expanded={pinOpen()}
                            onClick={() => setPinOpen((v) => !v)}
                          >
                            {t("shell.settings.editor.change")}
                          </Button>
                          <Popover
                            open={pinOpen()}
                            onClose={() => setPinOpen(false)}
                            anchor={pinTrigger}
                            placement="bottom-end"
                            offset={6}
                            width={300}
                            material="glass"
                            role="dialog"
                            label={t("shell.settings.writing.typstVersion")}
                            autoFocus
                          >
                            <VersionPicker
                              projectId={id()!}
                              onPinned={(v) => {
                                setPinned(v);
                                setPinOpen(false);
                                void refetchProjects();
                              }}
                            />
                          </Popover>
                        </div>
                      }
                    />
                  }
                >
                  <SRow
                    title={t("shell.settings.writing.latexCompiler")}
                    subtitle={t("shell.settings.writing.latexHint", {
                      compiler: COMPILER_LABEL[(compiler() as LatexCompiler | null) ?? "xelatex"] ?? "LaTeX",
                    })}
                    keywords="latex compiler xelatex pdflatex lualatex document settings compiler"
                    control={
                      <Button variant="link" onClick={openDocumentSettings}>
                        {t("shell.settings.project.openDocumentSettings")}
                      </Button>
                    }
                  />
                </Show>
              </SSection>
            </>
          )}
        </Show>
      </Show>
    </Show>
  );
}
