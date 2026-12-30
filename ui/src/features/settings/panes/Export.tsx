/**
 * Settings › Export (Issue 2 §8): default folder, filename pattern (with a
 * live preview of the resulting names), default preset for ⌘⇧E, and "Open
 * PDF after export". Same row layout as 10A; optimistic with rollback.
 */
import { createResource, createSignal, Show } from "solid-js";
import { Button, Select, Toggle } from "~/components";
import { cx } from "~/components/lib/overlay";
import { inTauri, type ExportSettings, type Settings } from "~/ipc/client";
import { DEFAULT_PATTERN, expandPattern, shortName, unknownTokens } from "~/features/export/model";
import { router } from "~/shell/router";
import { now, projectById } from "~/shell/stores";
import { SHORTCUTS } from "~/shell/shortcuts";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc, updateSettings } from "../store";
import { tildify } from "./General";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";

const presetSubtitle = () => {
  const key = SHORTCUTS["export.pdf"];
  return key
    ? t("shell.settings.export.presetSubtitle", { shortcut: key })
    : t("shell.settings.export.presetSubtitlePlain");
};
import x from "./Export.module.css";

/** Built-in presets (`[[export.presets]]` defaults); this page is for all projects. */
export const BUILTIN_PRESETS = [
  { value: "submission", label: "University submission" },
  { value: "review", label: "Supervisor review" },
  { value: "source", label: "Source bundle" },
];

export function patchExport(patch: ExportSettings) {
  return (doc: Settings): Settings => ({ ...doc, export: { ...doc.export, ...patch } });
}

/** "Thesis.pdf · review: Thesis-review.pdf" (no version numbers before Issue 4). */
export function patternPreview(pattern: string, short: string, at: Date): string {
  const base = expandPattern(pattern, { short, version: null, preset: null, now: at });
  const review = expandPattern(pattern, { short, version: null, preset: "review", now: at });
  return review === base ? `${base}.pdf` : `${base}.pdf · Supervisor review: ${review}.pdf`;
}

function currentProjectId(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

export function ExportPane() {
  const ex = () => settingsDoc().export ?? {};
  const pattern = () => ex().filename_pattern ?? DEFAULT_PATTERN;
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((e) => ({ ...e, [key]: msg }));
  const change = (key: string, patch: ExportSettings) => {
    setError(key, null);
    return updateSettings(patchExport(patch), (err) => setError(key, errorText(err)));
  };

  const [home] = createResource(async () => {
    if (!inTauri) return undefined;
    const { homeDir } = await import("@tauri-apps/api/path");
    return homeDir().catch(() => undefined);
  });
  const folderText = () => {
    const f = ex().folder;
    return f ? `Exports go to ${tildify(f, home())}.` : "Exports go to the project’s exports/ folder.";
  };
  const chooseFolder = async () => {
    if (!inTauri) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false, title: "Default folder for exports" });
    if (typeof picked === "string") void change("folder", { folder: picked });
  };

  // Pattern field: edited locally, saved on blur / Return.
  const [draft, setDraft] = createSignal<string | null>(null);
  const shown = () => draft() ?? pattern();
  const short = () => shortName(projectById(currentProjectId() ?? "")?.kind);
  const bad = () => unknownTokens(shown());
  const commitPattern = () => {
    const v = draft();
    setDraft(null);
    if (v == null) return;
    const next = v.trim() || DEFAULT_PATTERN;
    if (next !== pattern() && unknownTokens(next).length === 0) void change("pattern", { filename_pattern: next });
  };

  const presets = () => {
    const known = BUILTIN_PRESETS.map((p) => ({ value: p.value, label: p.label }));
    const current = ex().default_preset;
    return current && !known.some((p) => p.value === current) ? [...known, { value: current, label: current }] : known;
  };
  const presetValue = () => ex().default_preset ?? presets()[0]?.value ?? "submission";

  return (
    <>
      <SSection title={t("shell.settings.export.pdf")}>
        <SRow
          title={t("shell.settings.export.folder")}
          subtitle={folderText()}
          keywords="location directory where save path"
          error={errors().folder}
          control={
            <div class={s.controls}>
              <Show when={ex().folder}>
                <Button variant="link" tone="muted" onClick={() => void change("folder", { folder: null })}>
                  {t("shell.settings.export.useProjectFolder")}
                </Button>
              </Show>
              <Button variant="link" onClick={() => void chooseFolder()}>
                {t("shell.settings.choose")}
              </Button>
            </div>
          }
        />
        <SRow
          title={t("shell.settings.export.fileName")}
          subtitle={`e.g. ${patternPreview(shown(), short(), now())}`}
          keywords="filename pattern name version date"
          error={bad().length ? `Unknown ${bad().length === 1 ? "token" : "tokens"} ${bad().join(", ")}. Use {short}, {version}, {-preset}, {date}.` : errors().pattern}
          control={
            <div class={s.controlsTight}>
              <Show when={pattern() !== DEFAULT_PATTERN && draft() == null}>
                <Button variant="link" tone="muted" onClick={() => void change("pattern", { filename_pattern: DEFAULT_PATTERN })}>
                  {t("shell.settings.export.reset")}
                </Button>
              </Show>
              <input
                class={cx(x.pattern, bad().length > 0 && x.invalid)}
                aria-label={t("shell.settings.export.patternLabel")}
                spellcheck={false}
                value={shown()}
                onInput={(e) => setDraft(e.currentTarget.value)}
                onBlur={commitPattern}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    commitPattern();
                  } else if (e.key === "Escape" && draft() != null) {
                    e.preventDefault();
                    e.stopPropagation();
                    setDraft(null);
                  }
                }}
              />
            </div>
          }
        />
        <SRow
          title={t("shell.settings.export.preset")}
          subtitle={presetSubtitle()}
          keywords="preset submission review shortcut"
          error={errors().preset}
          control={
            <Select
              label={t("shell.settings.export.preset")}
              value={presetValue()}
              options={presets()}
              onChange={(v) => void change("preset", { default_preset: v })}
            />
          }
        />
        <SRow
          title={t("shell.settings.export.openAfter")}
          subtitle="Opens the file in Preview when the export finishes."
          keywords="preview launch"
          error={errors().open}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.export.openAfter")}
              checked={ex().open_after_export ?? false}
              onChange={(v) => void change("open", { open_after_export: v })}
            />
          }
        />
      </SSection>
    </>
  );
}
