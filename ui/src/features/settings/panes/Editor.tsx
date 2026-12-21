/**
 * Settings › Editor (exactly 10A, Issue 2 §8): appearance, live preview, spell
 * check languages (uninstalled dictionaries install via the components flow),
 * the citation rows (same settings as Settings › Citations), and the per-project pinned Typst version.
 * Every change is optimistic with rollback + inline error (`updateSettings`).
 */
import { Channel } from "@tauri-apps/api/core";
import { createResource, createSignal, For, Show } from "solid-js";
import { Button, Menu, Popover, SegmentedControl, Select, Spinner, Toggle } from "~/components";
import selectCss from "~/components/Select.module.css";
import { cx } from "~/components/lib/overlay";
import { ChevronUpDownSmall } from "~/design/icons";
import {
  call,
  commands,
  type EditorSettings,
  type EngineVersionDto,
  type InstallProgress,
  type LivePreview,
  type Settings,
  type SpellStatus,
} from "~/ipc/client";
import { router } from "~/shell/router";
import { bootstrap, projectById, refetchProjects } from "~/shell/stores";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import { CITATION_DEFAULTS, patchCitations } from "./Citations";
import e from "./Editor.module.css";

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

const LANGUAGE_LABEL: Record<string, string> = { en_US: "English (US)", de_DE: "German" };

export function patchEditor(patch: EditorSettings) {
  return (doc: Settings): Settings => ({ ...doc, editor: { ...doc.editor, ...patch } });
}

/** "English (US) + German" · "Off". */
export function spellLabel(active: readonly string[], status: SpellStatus | undefined): string {
  if (!active.length) return "Off";
  const label = (id: string) => status?.languages.find((l) => l.id === id)?.label ?? LANGUAGE_LABEL[id] ?? id;
  return active.map(label).join(" + ");
}

/** Project whose compiler is shown: the current project route, if any. */
function currentProjectId(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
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
          subtitle="Soft-wraps at the pane edge — the .typ source is never changed."
          keywords="soft wrap"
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
      <SSection title={t("shell.settings.editor.previewSection")}>
        <SRow
          title={t("shell.settings.editor.livePreview")}
          subtitle="When the PDF preview recompiles."
          keywords="compile refresh"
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
      </SSection>
      <SSection title={t("shell.settings.editor.citationsSection")}>
        <SRow
          title={t("shell.settings.editor.autocomplete")}
          subtitle="Trigger on @ — suggests papers from your library as you type."
          richSubtitle={
            <>
              {t("shell.settings.editor.autocompleteRichBefore")} <span class={s.codeAccent}>@</span> {t("shell.settings.editor.autocompleteRichAfter")}
            </>
          }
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
      <SSection title={t("shell.settings.editor.compilerSection")}>
        <TypstVersionRow />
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
  const [status, { refetch }] = createResource(async () => {
    const r = await call(commands.spellStatus());
    return r.ok ? r.data : undefined;
  });
  const [open, setOpen] = createSignal(false);
  const [installing, setInstalling] = createSignal<{ id: string; label: string; pct: number | null } | null>(null);
  const [installError, setInstallError] = createSignal<string | null>(null);
  let trigger!: HTMLButtonElement;

  const languages = () =>
    status()?.languages ?? Object.entries(LANGUAGE_LABEL).map(([id, label]) => ({ id, label, installed: true, size_bytes: null }));

  const install = async (id: string, label: string) => {
    setInstallError(null);
    setInstalling({ id, label, pct: null });
    const channel = new Channel<InstallProgress>();
    channel.onmessage = (p) => {
      const st = p.state;
      if (st.phase === "downloading" && st.total) setInstalling({ id, label, pct: Math.round((st.bytes / st.total) * 100) });
    };
    const r = await call(commands.componentsInstall([`dict:${id}`], channel));
    setInstalling(null);
    if (!r.ok) setInstallError(`Couldn’t download the ${label} dictionary: ${r.error.message}`);
    void refetch();
  };

  const toggle = (id: string) => {
    const on = props.active.includes(id);
    const order = languages().map((l) => l.id);
    const next = on ? props.active.filter((x) => x !== id) : [...props.active, id].sort((a, b) => order.indexOf(a) - order.indexOf(b));
    void props.change(next);
    const lang = languages().find((l) => l.id === id);
    if (!on && lang && !lang.installed) void install(id, lang.label);
  };

  return (
    <SRow
      title={t("shell.settings.editor.spellCheck")}
      subtitle="Skips math, code and cite keys."
      keywords="spelling dictionary language english german"
      error={props.error ?? installError()}
      detail={
        <Show when={installing()}>
          {(i) => (
            <span class={e.installing}>
              <Spinner size={11} tone="muted" />
              {t("shell.settings.editor.downloading")} {i().label} {t("shell.settings.editor.dictionary")}{i().pct != null ? ` · ${i().pct}%` : "…"}
            </span>
          )}
        </Show>
      }
      control={
        <>
          <button
            ref={trigger}
            type="button"
            class={cx(selectCss.trigger, selectCss.popup)}
            aria-haspopup="menu"
            aria-expanded={open()}
            aria-label={t("shell.settings.editor.languagesLabel", { value: spellLabel(props.active, status()) })}
            onClick={() => setOpen((v) => !v)}
          >
            <span class={selectCss.value}>{spellLabel(props.active, status())}</span>
            <ChevronUpDownSmall class={selectCss.chevron} />
          </button>
          <Popover
            open={open()}
            onClose={() => setOpen(false)}
            anchor={trigger}
            placement="bottom-end"
            offset={5}
            width={240}
            material="glass"
            role="menu"
            label={t("shell.settings.editor.languages")}
          >
            <Menu
              label={t("shell.settings.editor.languages")}
              onClose={() => setOpen(false)}
              onSelect={toggle}
              items={languages().map((l) => ({
                id: l.id,
                label: l.label,
                subtitle: l.installed ? undefined : `Downloads ${formatSize(l.size_bytes)}`,
                checked: props.active.includes(l.id),
              }))}
            />
          </Popover>
        </>
      }
    />
  );
}

function formatSize(n: number | null | undefined): string {
  if (n == null) return "the dictionary";
  return n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1000))} KB`;
}

// ── Compiler ─────────────────────────────────────────────────────────────────

function TypstVersionRow() {
  const projectId = currentProjectId;
  const [pinnedOverride, setPinnedOverride] = createSignal<string | null>(null);
  const pinned = () => {
    const id = projectId();
    if (!id) return bootstrap()?.components.latest_typst ?? "0.15.1";
    return pinnedOverride() ?? projectById(id)?.engine_version ?? bootstrap()?.components.latest_typst ?? "0.15.1";
  };
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;

  return (
    <SRow
      title={t("shell.settings.editor.typstVersion")}
      subtitle={
        projectId()
          ? "Pinned for this thesis so the PDF never shifts between machines."
          : "New projects pin this version. Open a project to change its compiler."
      }
      keywords="engine compiler pin typst version"
      control={
        <div class={s.controls}>
          <span class={s.valueGroup}>
            <span class={s.mono}>{pinned()}</span>
            <span class={s.muted}>{projectId() ? t("shell.settings.editor.pinned") : t("shell.settings.editor.default")}</span>
          </span>
          <Show when={projectId()}>
            <Button ref={(el) => (trigger = el)} variant="link" aria-haspopup="dialog" aria-expanded={open()} onClick={() => setOpen((v) => !v)}>
              {t("shell.settings.editor.change")}
            </Button>
            <Popover
              open={open()}
              onClose={() => setOpen(false)}
              anchor={trigger}
              placement="bottom-end"
              offset={6}
              width={300}
              material="glass"
              role="dialog"
              label={t("shell.settings.editor.typstVersion")}
              autoFocus
            >
              <VersionPicker
                projectId={projectId()!}
                onPinned={(v) => {
                  setPinnedOverride(v);
                  setOpen(false);
                  void refetchProjects();
                }}
              />
            </Popover>
          </Show>
        </div>
      }
    />
  );
}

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
