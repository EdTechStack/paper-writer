/**
 * Settings › All projects › Citations & library, library half (Issue 3 §10):
 * open-access PDFs, metadata sources, Unpaywall email, Import from Zotero…,
 * Rebuild search index, PDF cache size + limit + Clear. Settings rows persist
 * via `updateSettings`; the maintenance rows call `library_rebuild_index` /
 * `pdf_cache_info` / `pdf_cache_clear`.
 */
import { createResource, createSignal, Show, untrack } from "solid-js";
import { Button, Select, Spinner, toast, Toggle } from "~/components";
import { call, commands, type LibrarySettings, type MetadataSources, type Settings } from "~/ipc/client";
import { dispatch } from "~/shell/actions";
import { SRow, SSection } from "../SettingsSearch";
import { errorText, profileDoc, settingsDoc, updateSettings } from "../store";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import l from "./Library.module.css";

/** Mirrors `LibrarySettings::default()`. */
export const LIBRARY_DEFAULTS: Required<LibrarySettings> = {
  fetch_open_access: true,
  sources: { crossref: true, arxiv: true, semantic_scholar: true },
  unpaywall_email: null,
  pdf_cache_limit_mb: 1024,
};

export const CACHE_LIMITS = [256, 512, 1024, 2048, 5120] as const;

/** "312 MB" / "1.2 GB" / "0 KB". */
export function formatBytes(n: number): string {
  if (n >= 1 << 30) return `${(n / (1 << 30)).toFixed(1).replace(/\.0$/, "")} GB`;
  if (n >= 1 << 20) return `${Math.round(n / (1 << 20))} MB`;
  return `${Math.max(0, Math.round(n / 1024))} KB`;
}
export const limitLabel = (mb: number) => (mb >= 1024 ? `${mb / 1024} GB` : `${mb} MB`);

export function patchLibrary(patch: LibrarySettings) {
  return (doc: Settings): Settings => ({ ...doc, library: { ...doc.library, ...patch } });
}

/** The Library half of "Citations & library" (Issue 13: one page for both). */
export function LibrarySections() {
  const lib = (): Required<LibrarySettings> => ({ ...LIBRARY_DEFAULTS, ...settingsDoc().library });
  const sources = (): Required<MetadataSources> => ({ crossref: true, arxiv: true, semantic_scholar: true, ...lib().sources });
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const change = (key: string, patch: LibrarySettings) => {
    setErrors((x) => ({ ...x, [key]: null }));
    return updateSettings(patchLibrary(patch), (err) => setErrors((x) => ({ ...x, [key]: errorText(err) })));
  };
  const source = (k: keyof MetadataSources, v: boolean) => change(k, { sources: { ...sources(), [k]: v } });

  const [cache, { mutate: setCache, refetch: refetchCache }] = createResource(async () => {
    const r = await call(commands.pdfCacheInfo());
    return r.ok ? r.data : null;
  });
  const [clearing, setClearing] = createSignal(false);
  const clear = async () => {
    setClearing(true);
    const r = await call(commands.pdfCacheClear());
    setClearing(false);
    if (r.ok) {
      setCache(r.data);
      toast.show({ title: "PDF cache cleared", meta: "Pages render again the next time you open a paper." });
    } else toast.show({ title: "Couldn't clear the cache", meta: r.error.message, tone: "error" });
  };

  const [rebuilding, setRebuilding] = createSignal(false);
  const rebuild = async () => {
    setRebuilding(true);
    const r = await call(commands.libraryRebuildIndex(null));
    setRebuilding(false);
    if (r.ok) toast.show({ title: "Search index rebuilt", meta: `${r.data} project${r.data === 1 ? "" : "s"}` });
    else toast.show({ title: "Couldn't rebuild the index", meta: r.error.message, tone: "error" });
  };

  let email!: HTMLInputElement;
  const commitEmail = () => {
    const v = email.value.trim();
    if (v === (lib().unpaywall_email ?? "")) return;
    if (v && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v)) {
      setErrors((x) => ({ ...x, email: "That doesn't look like an email address." }));
      return;
    }
    void change("email", { unpaywall_email: v || null });
  };

  return (
    <>
      <SSection title={t("shell.settings.library.pdfsSection")}>
        <SRow
          title={t("shell.settings.library.openAccess")}
          subtitle="arXiv, Semantic Scholar and Unpaywall, when you add a paper by DOI or title."
          keywords="download open access"
          error={errors().oa}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.library.openAccess")}
              checked={lib().fetch_open_access}
              onChange={(v) => void change("oa", { fetch_open_access: v })}
            />
          }
        />
        <SRow
          title={t("shell.settings.library.unpaywall")}
          subtitle="Optional. Only sent to Unpaywall, which is skipped without it."
          keywords="open access email privacy"
          error={errors().email}
          control={
            <input
              ref={email}
              class={s.field}
              type="email"
              aria-label={t("shell.settings.library.unpaywall")}
              placeholder={untrack(() => profileDoc().email) || t("shell.settings.library.unpaywallPlaceholder")}
              value={lib().unpaywall_email ?? ""}
              spellcheck={false}
              autocomplete="off"
              onInput={() => errors().email && setErrors((x) => ({ ...x, email: null }))}
              onBlur={commitEmail}
              onKeyDown={(e) => {
                if (e.key === "Enter") email.blur();
              }}
            />
          }
        />
        <SRow
          title={t("shell.settings.library.cache")}
          subtitle={
            cache()
              ? `${formatBytes(cache()!.bytes)} of ${limitLabel(lib().pdf_cache_limit_mb)} · rendered pages, safe to clear`
              : "Rendered pages. Safe to clear at any time."
          }
          keywords="storage disk space clear tiles"
          error={errors().limit}
          control={
            <div class={l.inline}>
              <Select
                label={t("shell.settings.library.cacheLimit")}
                value={String(lib().pdf_cache_limit_mb)}
                options={CACHE_LIMITS.map((mb) => ({ value: String(mb), label: limitLabel(mb) }))}
                onChange={(v) => void change("limit", { pdf_cache_limit_mb: Number(v) }).then(() => refetchCache())}
              />
              <Button variant="link" loading={clearing()} disabled={!cache()?.bytes} onClick={() => void clear()}>
                {t("shell.settings.library.clear")}
              </Button>
            </div>
          }
        />
      </SSection>
      <SSection title={t("shell.settings.library.sourcesSection")}>
        <SRow
          title={t("shell.settings.library.crossref")}
          subtitle="DOIs, venues, pages and authors."
          error={errors().crossref}
          control={
            <Toggle size="sm" label={t("shell.settings.library.crossref")} checked={sources().crossref} onChange={(v) => void source("crossref", v)} />
          }
        />
        <SRow
          title={t("shell.settings.library.arxiv")}
          subtitle="Preprints, versions and their PDFs."
          error={errors().arxiv}
          control={<Toggle size="sm" label={t("shell.settings.library.arxiv")} checked={sources().arxiv} onChange={(v) => void source("arxiv", v)} />}
        />
        <SRow
          title={t("shell.settings.library.semanticScholar")}
          subtitle="Title lookups, abstracts and open-access links."
          error={errors().semantic_scholar}
          control={
            <Toggle
              size="sm"
              label={t("shell.settings.library.semanticScholar")}
              checked={sources().semantic_scholar}
              onChange={(v) => void source("semantic_scholar", v)}
            />
          }
        />
      </SSection>
      <SSection title={t("shell.settings.library.importSection")}>
        <SRow
          title={t("shell.settings.library.importZotero")}
          subtitle="Papers, collections, PDFs and Better BibTeX cite keys."
          keywords="zotero bibtex migrate"
          control={
            <Button variant="link" onClick={() => dispatch("library.import-zotero")}>
              {t("shell.settings.library.import")}
            </Button>
          }
        />
        <SRow
          title={t("shell.settings.library.rebuild")}
          subtitle="Use this if search results or counts look out of date."
          keywords="reindex fts repair"
          control={
            <Show when={!rebuilding()} fallback={<Spinner size={14} />}>
              <Button variant="link" onClick={() => void rebuild()}>
                {t("shell.settings.library.rebuildAction")}
              </Button>
            </Show>
          }
        />
      </SSection>
    </>
  );
}
