/**
 * Settings › Editor (Issue 13, 20H notes): appearance, live preview, spell
 * check languages (uninstalled dictionaries install via the components flow),
 * and the two citation writing rows. Every change is optimistic with rollback
 * + inline error (`updateSettings`). The Typst version moved: the default is on
 * New projects, the pinned one on This project › Writing.
 */
import { createResource, createSignal, For, Show } from "solid-js";
import { Button, SegmentedControl, Select, Toggle } from "~/components";
import { cx } from "~/components/lib/overlay";
import {
  call,
  commands,
  type EditorSettings,
  type EngineVersionDto,
  type LivePreview,
  type Settings,
} from "~/ipc/client";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import { CITATION_DEFAULTS, patchCitations } from "./Citations";
import { InstallingDetail, SpellSelect, spellLabel, type InstallingDictionary } from "./SpellLanguages";
import e from "./Editor.module.css";

export { spellLabel };

export const EDITOR_FONTS = ["JetBrains Mono", "SF Mono", "Menlo"] as const;
export const FONT_SIZES = [11, 12, 13, 14, 15, 16, 18, 20] as const;

/** Defaults mirror `EditorSettings::default()` (crates/core/src/settings.rs). */
export const EDITOR_DEFAULTS: Required<EditorSettings> = {
  use_system_fonts: false,
  font_family: "JetBrains Mono",
  font_size: 13,
  line_numbers: true,
  wrap_lines: true,
  live_preview: "keystroke",
  live_preview_user_set: false,
  spell_languages: ["en_US"],
};

export function patchEditor(patch: EditorSettings) {
  return (doc: Settings): Settings => ({ ...doc, editor: { ...doc.editor, ...patch } });
}

export function EditorPane() {
  const ed = (): Required<EditorSettings> => ({ ...EDITOR_DEFAULTS, ...settingsDoc().editor });
  const cite = () => ({ ...CITATION_DEFAULTS, ...settingsDoc().citations });
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((x) => ({ ...x, [key]: msg }));
  const change = (key: string, patch: EditorSettings) => {
    setError(key, null);
    return updateSettings(patchEditor(patch), (err) => setError(key, errorText(err)));
  };

  return (
    <>
      <SSection title={t("shell.settings.editor.appearance")}>
        <SRow
          title={t("shell.settings.editor.font")}
          keywords="typeface size monospace"
          error={errors().font}
          control={
            <div class={s.controlsTight}>
              <Select
                label={t("shell.settings.editor.fontLabel")}
                mono
                value={ed().font_family}
                options={EDITOR_FONTS.map((f) => ({ value: f, label: f }))}
                onChange={(v) => void change("font", { font_family: v })}
              />
              <Select
                label={t("shell.settings.editor.fontSize")}
                value={String(ed().font_size)}
                options={FONT_SIZES.map((n) => ({ value: String(n), label: `${n} pt` }))}
                menuWidth={120}
                onChange={(v) => void change("font", { font_size: Number(v) })}
              />
            </div>
          }
        />
        <SRow
          title={t("shell.settings.editor.lineNumbers")}
          keywords="gutter"
          error={errors().lines}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.editor.lineNumbers")}
              checked={ed().line_numbers}
              onChange={(v) => void change("lines", { line_numbers: v })}
            />
          }
        />
        <SRow
          title={t("shell.settings.editor.wrap")}
          subtitle={t("shell.settings.editor.wrapHint")}
          keywords="soft wrap long lines"
          error={errors().wrap}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.editor.wrap")}
              checked={ed().wrap_lines}
              onChange={(v) => void change("wrap", { wrap_lines: v })}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.editor.writingSection")}>
        <SRow
          title={t("shell.settings.editor.livePreview")}
          subtitle={t("shell.settings.editor.livePreviewHint")}
          keywords="compile refresh recompile PDF preview"
          error={errors().preview}
          control={
            <SegmentedControl
              variant="settings"
              label={t("shell.settings.editor.livePreview")}
              value={ed().live_preview}
              // The user chose explicitly: `migrate()` must keep this value (Issue 2b §B2).
              onChange={(v: LivePreview) => void change("preview", { live_preview: v, live_preview_user_set: true })}
              options={[
                { value: "keystroke", label: "Every keystroke" },
                { value: "pause", label: "After 400 ms pause" },
              ]}
            />
          }
        />
        <SpellRow active={ed().spell_languages} change={(langs) => change("spell", { spell_languages: langs })} error={errors().spell} />
        <SRow
          title={t("shell.settings.editor.autocomplete")}
          subtitle={t("shell.settings.editor.autocompleteHint")}
          keywords="citation autocomplete cite suggest completion trigger at"
          error={errors().autocomplete}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.editor.autocomplete")}
              checked={cite().autocomplete}
              onChange={(v) => {
                setError("autocomplete", null);
                void updateSettings(patchCitations({ autocomplete: v }), (err) => setError("autocomplete", errorText(err)));
              }}
            />
          }
        />
        <SRow
          title={t("shell.settings.editor.citeKeys")}
          subtitle="e.g. @abernathy2020selecting in the library, notes and reader."
          richSubtitle={
            <>
              {t("shell.settings.editor.citeKeysRichBefore")} <span class={s.codeAccent}>{t("shell.settings.editor.citeKeyExample")}</span> {t("shell.settings.editor.citeKeysRichAfter")}
            </>
          }
          keywords="cite key show titles library notes reader"
          error={errors().keys}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.editor.citeKeys")}
              checked={cite().show_cite_keys}
              onChange={(v) => {
                setError("keys", null);
                void updateSettings(patchCitations({ show_cite_keys: v }), (err) => setError("keys", errorText(err)));
              }}
            />
          }
        />
      </SSection>
    </>
  );
}

// ── Spell check ──────────────────────────────────────────────────────────────

function SpellRow(props: {
  active: string[];
  change: (langs: string[]) => Promise<unknown>;
  error: string | null | undefined;
}) {
  const [installing, setInstalling] = createSignal<InstallingDictionary | null>(null);
  const [installError, setInstallError] = createSignal<string | null>(null);
  return (
    <SRow
      title={t("shell.settings.editor.spellCheckLanguages")}
      subtitle={t("shell.settings.editor.spellCheckProjectHint")}
      keywords="spell check spell-check languages spelling dictionary language english german"
      error={props.error ?? installError()}
      detail={
        <Show when={installing()}>
          <span class={e.installing}>
            <InstallingDetail info={installing()} />
          </span>
        </Show>
      }
      control={
        <SpellSelect
          active={props.active}
          label={t("shell.settings.editor.languages")}
          ariaLabel={t("shell.settings.editor.languagesLabel", { value: spellLabel(props.active, undefined) })}
          onChange={(langs) => void props.change(langs)}
          onError={setInstallError}
          onInstalling={setInstalling}
        />
      }
    />
  );
}

function formatSize(n: number | null | undefined): string {
  if (n == null) return "the dictionary";
  return n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1000))} KB`;
}

// ── Compiler picker (used on This project › Writing) ─────────────────────────

/** "Change…" popover: installed & available versions; picking one asks to confirm (layout may shift). */
export function VersionPicker(props: { projectId: string; onPinned: (version: string) => void }) {
  const [versions] = createResource(
    () => props.projectId,
    async (id) => {
      const r = await call(commands.engineVersions(id));
      if (!r.ok) throw new Error(r.error.message);
      return r.data;
    },
  );
  const [choice, setChoice] = createSignal<EngineVersionDto | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const pin = async () => {
    const v = choice();
    if (!v) return;
    setBusy(true);
    setError(null);
    const r = await call(commands.enginePinVersion(props.projectId, v.version));
    setBusy(false);
    if (r.ok) props.onPinned(v.version);
    else setError(r.error.detail ? `${r.error.message} · ${r.error.detail}` : r.error.message);
  };

  return (
    <div class={e.picker}>
      <Show
        when={choice()}
        fallback={
          <>
            <div class={e.pickerHead}>{t("shell.settings.editor.typstVersion")}</div>
            <Show when={!versions.loading} fallback={<div class={e.pickerNote}>{t("shell.settings.editor.looking")}</div>}>
              <Show when={!versions.error} fallback={<div class={e.pickerError}>{String(versions.error?.message ?? versions.error)}</div>}>
                <div role="listbox" aria-label={t("shell.settings.editor.versions")}>
                  <For each={versions() ?? []}>
                    {(v) => (
                      <button
                        type="button"
                        role="option"
                        aria-selected={v.pinned}
                        class={cx(e.version, v.pinned && e.versionPinned)}
                        onClick={() => !v.pinned && setChoice(v)}
                      >
                        <span class={e.versionNumber}>{v.version}</span>
                        <Show when={v.latest}>
                          <span class={e.latest}>{t("shell.settings.editor.latest")}</span>
                        </Show>
                        <span class={e.versionMeta}>
                          {v.pinned ? "Pinned" : v.installed ? "Installed" : formatSize(v.size_bytes)}
                        </span>
                      </button>
                    )}
                  </For>
                </div>
              </Show>
            </Show>
          </>
        }
      >
        {(v) => (
          <div class={e.confirm}>
            <div class={e.confirmTitle}>{t("shell.settings.editor.pinQuestion", { version: v().version })}</div>
            <p class={e.confirmText}>
              {t("shell.settings.editor.pinWarning")}
              {v().installed ? "" : ` ${t("shell.settings.editor.pinDownload", { size: formatSize(v().size_bytes) })}`}
            </p>
            <Show when={error()}>
              <p class={e.pickerError} role="alert">
                {error()}
              </p>
            </Show>
            <div class={e.confirmActions}>
              <Button variant="plain" onClick={() => setChoice(null)} disabled={busy()}>
                {t("shell.settings.editor.pinBack")}
              </Button>
              <Button loading={busy()} onClick={() => void pin()}>
                {v().installed ? `Pin ${v().version}` : t("shell.settings.editor.downloadPin")}
              </Button>
            </div>
          </div>
        )}
      </Show>
    </div>
  );
}
