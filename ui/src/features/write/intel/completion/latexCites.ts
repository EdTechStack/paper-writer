/**
 * LaTeX citation completion (Issue 6 D5, Issue 11 §1):
 * - typing `@` in prose opens the same grouped "From your Library" picker as
 *   Typst and inserts the citation the document's setup understands;
 * - typing inside `\autocite{…}` completes keys without replacing the command.
 * Math, comments and verbatim bodies never trigger it (`latex/context.ts`).
 */
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { call, commands, type CiteContext, type CiteCandidate } from "~/ipc/client";
import { citationText, fallbackCiteContext } from "~/features/research/format";
import type { CompletionProvider, CompletionRequest, CompletionResponse, CompletionRow } from "../../seams";
import { atCiteQuery, citationCommandAt, latexProseAt } from "../../latex/context";
import { candidateMeta, LIBRARY_GROUP, type LibraryProvider } from "./libraryProvider";
import { rankMatches } from "./fuzzy";

export const LATEX_CITES_ID = "latex-cites";
export const LATEX_CITES_PRIORITY = 10;

const AT_OR_COMMAND = /(?:^|[^\w@])@[\w:.-]*$|\\(?:[A-Za-z]*cite[A-Za-z]*\*?)(?:\[[^\]]*\])*\{[^}]*$/u;

const LIMIT = 5;

/** The whole `\autocite[..]{key}` around `offset`; `null` when it is unclosed or cites other papers too. */
export function singleCiteCommandAt(doc: string, offset: number): { from: number; to: number } | null {
  const re = /\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])*\{([^{}]*)\}/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(doc))) {
    const from = m.index;
    const to = from + m[0].length;
    if (offset > from && offset < to) return m[1]!.includes(",") ? null : { from, to };
  }
  return null;
}

/** Footnotes: plain BibTeX has no command for a name in the sentence (Issue 11 §6). */
const hasProseForm = (context: CiteContext) =>
  context.bib_package === "biblatex" || context.bib_package === "natbib";

/** Where the picker opened: in the text, or in a cite command (`single` = its only key, so a quote can replace it). */
export type CitePlace = "prose" | "command" | "single";

function row(c: CiteCandidate, context: CiteContext, place: CitePlace): CompletionRow {
  if (place !== "prose") {
    const single = place === "single";
    return {
      title: c.title || c.citekey,
      meta: candidateMeta(c),
      subtitle: c.citekey,
      thumb: { kind: "paper", highlighted: c.highlight_count > 0 },
      apply: c.citekey,
      ...(single ? { inCiteCommand: true, alternatives: { mod: c.citekey } } : {}),
      hints: t(single ? "write.cite.hintsCommandSingle" : "write.cite.hintsCommand", {
        enter: KEY_LABELS.enter,
        quote: KEY_LABELS.modEnter,
      }),
      group: LIBRARY_GROUP,
    };
  }
  const cite = citationText({ context, keys: [c.citekey] });
  const prose = hasProseForm(context);
  const page = t("write.cite.hintPage");
  const hints = prose
    ? t("write.cite.hintsProse", {
        enter: KEY_LABELS.enter,
        pageCite: KEY_LABELS.altEnter,
        page,
        quote: KEY_LABELS.modEnter,
        sentence: KEY_LABELS.shiftEnter,
      })
    : t("write.cite.hintsPlain", {
        enter: KEY_LABELS.enter,
        pageCite: KEY_LABELS.altEnter,
        page,
        quote: KEY_LABELS.modEnter,
      });
  const alternatives: NonNullable<CompletionRow["alternatives"]> = {
    alt: citationText({ context, keys: [c.citekey], pages: { from: "${}" } }),
    mod: cite,
  };
  if (prose) alternatives.shift = citationText({ context, keys: [c.citekey], form: "prose" });
  return {
    title: c.title || c.citekey,
    meta: candidateMeta(c),
    subtitle: `@${c.citekey}`,
    thumb: { kind: "paper", highlighted: c.highlight_count > 0 },
    apply: cite,
    alternatives,
    hints,
    group: LIBRARY_GROUP,
  };
}

/** Pure response builder (exported for tests). */
export function latexCitationResponse(
  from: number,
  query: string,
  candidates: readonly CiteCandidate[],
  context: CiteContext,
  place: CitePlace,
): CompletionResponse | null {
  const ranked = rankMatches(candidates, query, (c) => ({
    primary: [c.citekey, c.authors[0]],
    secondary: [c.authors.slice(1).join(", "), c.title],
  }));
  const rows = ranked.slice(0, query ? LIMIT : 3).map((c) => row(c, context, place));
  if (!rows.length) return null;
  if (place !== "prose") return { from, rows, source: t("write.cite.library", { shown: rows.length, total: candidates.length }) };
  return {
    from,
    rows,
    groups: [{ label: LIBRARY_GROUP, total: candidates.length }],
  };
}

export type LatexCitesDeps = {
  context: (projectId: string, path: string) => Promise<CiteContext | null>;
};

const defaultDeps: LatexCitesDeps = {
  context: async (projectId, path) => {
    const r = await call(commands.citationsContext(projectId, path));
    return r.ok ? r.data : null;
  },
};

export function createLatexCitesProvider(
  library: LibraryProvider,
  deps: LatexCitesDeps = defaultDeps,
): CompletionProvider {
  return {
    id: LATEX_CITES_ID,
    priority: LATEX_CITES_PRIORITY,
    trigger: AT_OR_COMMAND,
    hints: t("write.cite.hints", { enter: KEY_LABELS.enter, pageCite: KEY_LABELS.altEnter, quote: KEY_LABELS.modEnter }),
    // ⌘↩ opens the same highlight picker as Typst (Issue 11 §1).
    onAlternative: library.onAlternative,
    async complete(req: CompletionRequest): Promise<CompletionResponse | null> {
      if (!req.path.endsWith(".tex")) return null;
      const command = citationCommandAt(req.lineBefore);
      const at = command ? null : atCiteQuery(req.lineBefore);
      if (command === null && at === null) return null;
      if (at !== null && at.includes(":")) return null; // Typst-style labels do not exist in LaTeX.
      const doc = req.docText;
      if (doc && !latexProseAt(doc, req.offset)) return null;
      const list = await library.load(req.projectId);
      if (req.signal.aborted) return null;
      let context: CiteContext | null;
      try {
        context = await deps.context(req.projectId, req.path);
      } catch {
        context = null;
      }
      if (req.signal.aborted) return null;
      const live = context ?? fallbackCiteContext(req.path);
      if (command) {
        const place = doc && singleCiteCommandAt(doc, req.offset) ? "single" : "command";
        return latexCitationResponse(command.from, command.query, list, live, place);
      }
      const from = req.offset - (at!.length + 1);
      return latexCitationResponse(from, at!, list, live, "prose");
    },
  };
}
