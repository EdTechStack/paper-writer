/**
 * Settings › Citations (Issue 3 §10): default style for new projects, cite key
 * pattern (live example), "Citation autocomplete", "Show cite key under paper
 * titles", "Keep refs.bib in sync" (always on, informational). Optimistic with
 * rollback + inline error (`updateSettings`).
 */
import { createSignal, onMount } from "solid-js";
import { Select, Toggle } from "~/components";
import type { CitationSettings, Settings } from "~/ipc/client";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import { CitationStyleRowButton } from "~/features/citations/styles/CitationStyleRow";
import { openCitationStyleSheet } from "~/features/citations/styles/request";
import { loadStyleTable, styleTable } from "~/features/citations/styles/table";
import s from "../SettingsPanel.module.css";
import e from "./Editor.module.css";

/** Mirrors `CitationSettings::default()` (crates/core/src/settings.rs). */
export const CITATION_DEFAULTS: Required<CitationSettings> = {
  default_style: null,
  default_style_user_set: false,
  citekey_pattern: "{author}{year}{shorttitle}",
  autocomplete: true,
  show_cite_keys: true,
};

/** Patterns offered (tokens `{author}`, `{year}`, `{shorttitle}`; Issue 3 §1.2). */
export const PATTERNS = ["{author}{year}{shorttitle}", "{author}{year}", "{author}_{year}", "{author}{shorttitle}{year}"];

/**
 * Live example for the demo paper "Retrieval-Grounded Generation for
 * Knowledge-Heavy Language Tasks" (Abernathy, 2020): `abernathy2020selecting`.
 */
export function citekeyExample(pattern: string): string {
  return pattern.replaceAll("{author}", "abernathy").replaceAll("{year}", "2020").replaceAll("{shorttitle}", "selecting");
}

export function patchCitations(patch: CitationSettings) {
  return (doc: Settings): Settings => ({ ...doc, citations: { ...doc.citations, ...patch } });
}

export function CitationsPane() {
  const c = (): Required<CitationSettings> => ({ ...CITATION_DEFAULTS, ...settingsDoc().citations });
  onMount(() => void loadStyleTable());
  const defaultName = () => {
    const id = c().default_style;
    if (!id) return t("citations.picker.templateDefault");
    return styleTable().find((x) => x.id === id)?.name ?? id;
  };
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const change = (key: string, patch: CitationSettings) => {
    setErrors((x) => ({ ...x, [key]: null }));
    return updateSettings(patchCitations(patch), (err) => setErrors((x) => ({ ...x, [key]: errorText(err) })));
  };
  const patternOptions = () =>
    [...new Set([...PATTERNS, c().citekey_pattern])].map((p) => ({ value: p, label: p, subtitle: citekeyExample(p) }));

  return (
    <>
      <SSection title={t("shell.settings.citations.styleSection")}>
        <SRow
          title={t("shell.settings.citations.style")}
          subtitle={t("shell.settings.citations.styleSubtitle")}
          keywords="csl ieee apa chicago bibliography"
          error={errors().style}
          control={
            <CitationStyleRowButton
              variant="settings"
              label={t("shell.settings.citations.style")}
              name={defaultName()}
              onClick={() =>
                openCitationStyleSheet({ kind: "default", current: c().default_style ?? null })
              }
            />
          }
        />
        <SRow
          title={t("shell.settings.citations.pattern")}
          subtitle={`For new papers — e.g. ${citekeyExample(c().citekey_pattern)}`}
          richSubtitle={
            <>
              {t("shell.settings.citations.patternRich")} <span class={s.codeAccent}>{citekeyExample(c().citekey_pattern)}</span>
            </>
          }
          keywords="bibtex key format citekey"
          error={errors().pattern}
          control={
            <Select
              label={t("shell.settings.citations.pattern")}
              mono
              menuWidth={300}
              value={c().citekey_pattern}
              options={patternOptions()}
              onChange={(v) => void change("pattern", { citekey_pattern: v })}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.citations.writingSection")}>
        <SRow
          title={t("shell.settings.citations.autocomplete")}
          subtitle="Trigger on @ — suggests papers from your library as you type."
          richSubtitle={
            <>
              {t("shell.settings.citations.autocompleteRichBefore")} <span class={s.codeAccent}>@</span> {t("shell.settings.citations.autocompleteRichAfter")}
            </>
          }
          keywords="cite suggest completion"
          error={errors().autocomplete}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.citations.autocomplete")}
              checked={c().autocomplete}
              onChange={(v) => void change("autocomplete", { autocomplete: v })}
            />
          }
        />
        <SRow
          title={t("shell.settings.citations.citeKeys")}
          subtitle="e.g. @abernathy2020selecting in the library, notes and reader."
          richSubtitle={
            <>
              {t("shell.settings.citations.citeKeysRichBefore")} <span class={s.codeAccent}>{t("shell.settings.citations.citeKeyExample")}</span> {t("shell.settings.citations.citeKeysRichAfter")}
            </>
          }
          error={errors().keys}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.citations.citeKeys")}
              checked={c().show_cite_keys}
              onChange={(v) => void change("keys", { show_cite_keys: v })}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.citations.bibliographySection")}>
        <SRow
          title={t("shell.settings.citations.sync")}
          subtitle="Always on: refs.bib is rewritten whenever a paper changes, and edits to it flow back."
          keywords="bibtex export"
          control={
            <Toggle size="sm" label={t("shell.settings.citations.sync")} checked disabled class={e.lockedOn} onChange={() => {}} />
          }
        />
      </SSection>
    </>
  );
}
