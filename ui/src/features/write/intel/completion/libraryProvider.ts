/**
 * Issue 3 library `@` provider (03I, priority 10): a **"From your Library"**
 * group above 2b's "References". Candidates come from `cite_candidates` (cached
 * per project, refreshed on `library://changed`, prefetched when an editor
 * mounts) and are fuzzy-matched here (key / first author primary; other authors
 * and title secondary). A key that is also in refs.bib shows once, here
 * (`mergeGrouped` drops the References row with the same `apply`).
 *
 * Row: mini page (yellow line when the paper has highlights) · title · "Corrigan et
 * al. · ICLR 2024 · 12 highlights" · `@key`. Keys: ↩ cite · ⌥↩ `@key[p. |]`
 * (cursor inside the brackets) · ⌘↩ highlight picker → quote.
 *
 * "Citation autocomplete" off (Settings › Citations) = only on ⌃Space.
 */
import { t, tn } from "~/i18n";
import { call, commands, events, inTauri, type CiteCandidate, type CiteContext } from "~/ipc/client";
import { citationText, fallbackCiteContext } from "~/features/research/format";
import { settingsDoc } from "~/features/settings/store";
import { bootstrap } from "~/shell/stores";
import { isMac } from "~/lib/platform";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { CompletionProvider, CompletionRequest, CompletionResponse, CompletionRow } from "../../seams";
import { rankMatches } from "./fuzzy";
import { citeQuery, REFS_TRIGGER } from "./refsProvider";

export const LIBRARY_PROVIDER_ID = "library";
export const LIBRARY_PRIORITY = 10;
export const LIBRARY_GROUP = "From your Library";
// Key names are longer than glyphs, so the PC line drops a word to fit the popup.
export const LIBRARY_HINTS = t("write.cite.hintsProse", {
  enter: KEY_LABELS.enter,
  pageCite: KEY_LABELS.altEnter,
  page: isMac ? "with page" : "page",
  quote: KEY_LABELS.modEnter,
  sentence: KEY_LABELS.shiftEnter,
});

const LIMIT_EMPTY = 3;
const LIMIT_TYPED = 5;

export type LibraryDeps = {
  candidates: (projectId: string) => Promise<CiteCandidate[] | null>;
  onChanged?: (cb: (projectId: string) => void) => void;
  context?: (projectId: string, path: string) => Promise<CiteContext | null>;
  /** Settings › Citations › "Citation autocomplete". */
  autocomplete?: () => boolean;
};

const DEFAULT_CONTEXT: CiteContext = fallbackCiteContext("main.typ");

const defaultDeps: LibraryDeps = {
  candidates: async (pid) => {
    const r = await call(commands.citeCandidates(pid));
    return r.ok ? r.data : null;
  },
  context: async (pid, path) => {
    const r = await call(commands.citationsContext(pid, path));
    return r.ok ? r.data : null;
  },
  onChanged: (cb) => {
    if (!inTauri) return;
    void events.libraryChanged.listen((e) => cb(e.payload.project_id));
  },
  autocomplete: () =>
    settingsDoc().citations?.autocomplete ?? bootstrap()?.settings.citations?.autocomplete ?? true,
};

/** "Corrigan et al. · ICLR 2024 · 12 highlights" / "… · Unread". */
export function candidateMeta(c: CiteCandidate): string {
  const venueYear = [c.venue, c.year].filter((x) => x != null && x !== "").join(" ");
  const tail =
    c.highlight_count > 0
      ? tn("write.group.highlights", c.highlight_count)
      : c.reading === "unread"
        ? t("write.group.unread")
        : "";
  return [c.authors_short, venueYear, tail].filter(Boolean).join(" · ");
}

export function libraryRow(c: CiteCandidate, context: CiteContext = DEFAULT_CONTEXT): CompletionRow {
  return {
    title: c.title || c.citekey,
    meta: candidateMeta(c),
    subtitle: `@${c.citekey}`,
    thumb: { kind: "paper", highlighted: c.highlight_count > 0 },
    apply: citationText({ context, keys: [c.citekey] }),
    alternatives: {
      alt: citationText({ context, keys: [c.citekey], pages: { from: "${}" } }),
      mod: `@${c.citekey}`,
      shift: citationText({ context, keys: [c.citekey], form: "prose" }),
    },
    group: LIBRARY_GROUP,
  };
}

/** Pure part (exported for tests and the perf check). */
export function libraryResponse(
  req: Pick<CompletionRequest, "offset">,
  query: string,
  candidates: readonly CiteCandidate[],
  context: CiteContext = DEFAULT_CONTEXT,
): CompletionResponse | null {
  if (!candidates.length) return null;
  const ranked = rankMatches(candidates, query, (c) => ({
    primary: [c.citekey, c.authors[0]],
    secondary: [c.authors.slice(1).join(", "), c.title],
  }));
  const rows = ranked.slice(0, query ? LIMIT_TYPED : LIMIT_EMPTY).map((c) => libraryRow(c, context));
  if (!rows.length) return null;
  return {
    from: req.offset - query.length - 1,
    rows,
    groups: [{ label: LIBRARY_GROUP, total: candidates.length }],
  };
}

export type LibraryProvider = CompletionProvider & {
  /** Warm the cache (editor mount) so the first `@` answers from memory. */
  prefetch: (projectId: string) => void;
  /** Cached candidates (sync; `null` until loaded). */
  peek: (projectId: string) => readonly CiteCandidate[] | null;
  /** Load (or reuse) the candidates for the LaTeX citation provider. */
  load: (projectId: string) => Promise<readonly CiteCandidate[]>;
};

export function createLibraryProvider(deps: LibraryDeps = defaultDeps): LibraryProvider {
  const cache = new Map<string, Promise<CiteCandidate[]>>();
  const loaded = new Map<string, CiteCandidate[]>();
  deps.onChanged?.((pid) => {
    cache.delete(pid);
    void load(pid);
  });

  const load = (pid: string) => {
    let p = cache.get(pid);
    if (!p) {
      const fail = () => {
        cache.delete(pid);
        return [] as CiteCandidate[];
      };
      p = deps.candidates(pid).then((c) => {
        if (!c) return fail();
        loaded.set(pid, c);
        return c;
      }, fail);
      cache.set(pid, p);
    }
    return p;
  };

  return {
    id: LIBRARY_PROVIDER_ID,
    priority: LIBRARY_PRIORITY,
    trigger: REFS_TRIGGER,
    hints: LIBRARY_HINTS,
    prefetch: (pid) => void load(pid),
    peek: (pid) => loaded.get(pid) ?? null,
    load: (pid) => load(pid),
    async complete(req) {
      // LaTeX has its own `@` provider: it inserts `\autocite{…}` (D5).
      if (req.path.endsWith(".tex")) return null;
      if (!req.explicit && deps.autocomplete && !deps.autocomplete()) return null;
      const query = citeQuery(req.lineBefore);
      if (query === null) return null;
      // Typst labels (`@ch:retrieval`, `@tab:…`) are the References provider's job.
      if (query.includes(":")) return null;
      const list = loaded.get(req.projectId) ?? (await load(req.projectId));
      if (req.signal.aborted) return null;
      let context: CiteContext | null;
      try {
        context = (await deps.context?.(req.projectId, req.path)) ?? null;
      } catch {
        context = null;
      }
      if (req.signal.aborted) return null;
      // A failed context command still leaves a plain citation of the file's syntax.
      return libraryResponse(req, query, list, context ?? fallbackCiteContext(req.path));
    },
  };
}
