/**
 * LaTeX citation completion (Issue 6 D5):
 * - typing `@` in prose opens the same grouped "From your Library" picker as
 *   Typst and inserts `\autocite{key}` / `\citep{key}` / `\cite{key}`;
 * - typing inside `\autocite{…}` completes keys without replacing the command.
 * Math, comments and verbatim bodies never trigger it (`latex/context.ts`).
 */
import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { BibPackage } from "~/features/research/format";
import type { CiteCandidate } from "~/ipc/client";
import type { CompletionProvider, CompletionRequest, CompletionResponse, CompletionRow } from "../../seams";
import { atCiteQuery, citationCommandAt, latexProseAt } from "../../latex/context";
import { bibliographyFor } from "../../latex/bibliography";
import { candidateMeta, LIBRARY_GROUP, type LibraryProvider } from "./libraryProvider";
import { rankMatches } from "./fuzzy";

export const LATEX_CITES_ID = "latex-cites";
export const LATEX_CITES_PRIORITY = 10;

const AT_OR_COMMAND = /(?:^|[^\w@])@[\w:.-]*$|\\(?:[A-Za-z]*cite[A-Za-z]*\*?)(?:\[[^\]]*\])*\{[^}]*$/u;

const LIMIT = 5;

/** The command D5 inserts for a package. */
export function latexCiteCommand(pkg: BibPackage): string {
  return pkg === "biblatex" ? "\\autocite" : pkg === "natbib" ? "\\citep" : "\\cite";
}

function row(c: CiteCandidate, pkg: BibPackage, inside: boolean): CompletionRow {
  const command = latexCiteCommand(pkg);
  if (inside) {
    return {
      title: c.title || c.citekey,
      meta: candidateMeta(c),
      subtitle: c.citekey,
      thumb: { kind: "paper", highlighted: c.highlight_count > 0 },
      apply: c.citekey,
      group: LIBRARY_GROUP,
    };
  }
  return {
    title: c.title || c.citekey,
    meta: candidateMeta(c),
    subtitle: `@${c.citekey}`,
    thumb: { kind: "paper", highlighted: c.highlight_count > 0 },
    apply: `${command}{${c.citekey}}`,
    alternatives: { alt: `${command}[p.~${"${}"}]{${c.citekey}}` },
    group: LIBRARY_GROUP,
  };
}

/** Pure response builder (exported for tests). */
export function latexCitationResponse(
  from: number,
  query: string,
  candidates: readonly CiteCandidate[],
  pkg: BibPackage,
  inside: boolean,
): CompletionResponse | null {
  const ranked = rankMatches(candidates, query, (c) => ({
    primary: [c.citekey, c.authors[0]],
    secondary: [c.authors.slice(1).join(", "), c.title],
  }));
  const rows = ranked.slice(0, query ? LIMIT : 3).map((c) => row(c, pkg, inside));
  if (!rows.length) return null;
  if (inside) return { from, rows, source: t("write.cite.library", { shown: rows.length, total: candidates.length }) };
  return {
    from,
    rows,
    groups: [{ label: LIBRARY_GROUP, total: candidates.length }],
  };
}

export type LatexCitesDeps = {
  bibliography: (projectId: string) => Promise<BibPackage>;
};

const defaultDeps: LatexCitesDeps = { bibliography: bibliographyFor };

export function createLatexCitesProvider(
  library: LibraryProvider,
  deps: LatexCitesDeps = defaultDeps,
): CompletionProvider {
  return {
    id: LATEX_CITES_ID,
    priority: LATEX_CITES_PRIORITY,
    trigger: AT_OR_COMMAND,
    hints: t("write.cite.hints", { enter: KEY_LABELS.enter, pageCite: KEY_LABELS.altEnter }),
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
      const pkg = await deps.bibliography(req.projectId);
      if (req.signal.aborted) return null;
      if (command) return latexCitationResponse(command.from, command.query, list, pkg, true);
      const from = req.offset - (at!.length + 1);
      return latexCitationResponse(from, at!, list, pkg, false);
    },
  };
}
