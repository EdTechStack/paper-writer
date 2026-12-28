/**
 * Settings › Citations & library (Issue 13 §4): one page for 0.9.0's
 * "Citations" and "Library & PDFs". The default citation style moved to New
 * projects; "Citation autocomplete" and "Show cite key under paper titles" live
 * once, on Editor. Cite key pattern, refs.bib sync and the library rows stay.
 */
import { createSignal } from "solid-js";
import { Select, Toggle } from "~/components";
import type { CitationSettings, Settings } from "~/ipc/client";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import e from "./Editor.module.css";
import { LibrarySections } from "./Library";

/** Mirrors `CitationSettings::default()` (crates/core/src/settings.rs). */
export const CITATION_DEFAULTS: Required<CitationSettings> = {
  default_style: "ieee",
  citekey_pattern: "{author}{year}{shorttitle}",
  autocomplete: true,
  show_cite_keys: true,
};

export const STYLES = [
  { value: "ieee", label: "IEEE" },
  { value: "apa", label: "APA 7th" },
  { value: "chicago-author-date", label: "Chicago (author-date)" },
] as const;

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
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const change = (key: string, patch: CitationSettings) => {
    setErrors((x) => ({ ...x, [key]: null }));
    return updateSettings(patchCitations(patch), (err) => setErrors((x) => ({ ...x, [key]: errorText(err) })));
  };
  const patternOptions = () =>
    [...new Set([...PATTERNS, c().citekey_pattern])].map((p) => ({ value: p, label: p, subtitle: citekeyExample(p) }));

  return (
    <>
      <SSection title={t("shell.settings.citations.citeKeysSection")}>
        <SRow
          title={t("shell.settings.citations.pattern")}
          subtitle={`For new papers — e.g. ${citekeyExample(c().citekey_pattern)}`}
          richSubtitle={
            <>
              {t("shell.settings.citations.patternRich")} <span class={s.codeAccent}>{citekeyExample(c().citekey_pattern)}</span>
            </>
          }
          keywords="bibtex key format citekey cite key pattern citation"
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
        <SRow
          title={t("shell.settings.citations.sync")}
          subtitle="Always on: refs.bib is rewritten whenever a paper changes, and edits to it flow back."
          keywords="bibtex export refs.bib bibliography sync"
          control={
            <Toggle size="sm" label={t("shell.settings.citations.sync")} checked disabled class={e.lockedOn} onChange={() => {}} />
          }
        />
      </SSection>
      <LibrarySections />
    </>
  );
}
