/**
 * Autocomplete in notes: `[[` → note titles (`note_titles`), `@` → library
 * papers (`cite_candidates`). Matching: case-insensitive subsequence, prefix and
 * word starts ranked first.
 */
import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import type { Extension } from "@codemirror/state";
import { call, commands, type CiteCandidate } from "~/ipc/client";

export type CompletionDeps = {
  projectId: () => string;
  titles: (projectId: string) => Promise<{ id: string; title: string }[]>;
  /** Title of the note being edited (not offered as a link to itself). */
  selfTitle: () => string;
};

/** Score `text` against `q` (higher is better), `null` = no match. */
export function fuzzyScore(text: string, q: string): number | null {
  if (!q) return 0;
  const t = text.toLowerCase();
  const query = q.toLowerCase();
  const at = t.indexOf(query);
  if (at === 0) return 1000 - t.length;
  if (at > 0) return (/\W/.test(t[at - 1]!) ? 800 : 500) - at;
  let i = 0;
  let score = 0;
  for (let k = 0; k < t.length && i < query.length; k++) {
    if (t[k] === query[i]) {
      score += k === 0 || /\W/.test(t[k - 1]!) ? 10 : 1;
      i++;
    }
  }
  return i === query.length ? score : null;
}

function wikiSource(deps: CompletionDeps) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const m = ctx.matchBefore(/\[\[[^\]\n]*$/);
    if (!m) return null;
    const q = m.text.slice(2);
    const from = m.from + 2;
    const closing = ctx.state.sliceDoc(ctx.pos, ctx.pos + 2) === "]]";
    const titles = await deps.titles(deps.projectId());
    if (ctx.aborted) return null;
    const self = deps.selfTitle();
    const options: Completion[] = titles
      .filter((t) => t.title !== self)
      .map((t) => ({ t, s: fuzzyScore(t.title, q) }))
      .filter((x) => x.s !== null)
      .sort((a, b) => b.s! - a.s!)
      .slice(0, 50)
      .map(({ t }) => ({
        label: t.title,
        type: "note",
        apply: (view, _c, f, to) => {
          const end = closing ? to + 2 : to;
          const insert = `${t.title}]]`;
          view.dispatch({
            changes: { from: f, to: end, insert },
            selection: { anchor: f + insert.length },
            userEvent: "input.complete",
          });
        },
      }));
    return { from, options, filter: false };
  };
}

let candidates: { projectId: string; at: number; list: Promise<CiteCandidate[]> } | null = null;
function citeCandidates(projectId: string): Promise<CiteCandidate[]> {
  if (candidates && candidates.projectId === projectId && performance.now() - candidates.at < 10_000)
    return candidates.list;
  const list = call(commands.citeCandidates(projectId)).then((r) => (r.ok ? r.data : []));
  candidates = { projectId, at: performance.now(), list };
  return list;
}

function citeSource(deps: CompletionDeps) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const m = ctx.matchBefore(/(?:^|[^\w@\\])@[\w:.-]*$/);
    if (!m) return null;
    const at = m.text.lastIndexOf("@");
    const q = m.text.slice(at + 1);
    if (!q && !ctx.explicit && ctx.state.sliceDoc(m.from + at, m.from + at + 1) !== "@") return null;
    const list = await citeCandidates(deps.projectId());
    if (ctx.aborted) return null;
    const options: Completion[] = list
      .map((c) => {
        const s = Math.max(
          fuzzyScore(c.citekey, q) ?? -1,
          fuzzyScore(c.title, q) ?? -1,
          ...c.authors.map((a) => fuzzyScore(a, q) ?? -1),
        );
        return { c, s };
      })
      .filter((x) => x.s >= 0)
      .sort((a, b) => b.s - a.s)
      .slice(0, 40)
      .map(({ c }) => ({
        label: `@${c.citekey}`,
        displayLabel: c.title,
        detail: `@${c.citekey}`,
        info: [c.authors_short, c.venue, c.year].filter(Boolean).join(" · "),
        type: "cite",
        apply: `@${c.citekey}`,
      }));
    return { from: m.from + at, options, filter: false };
  };
}

export function noteCompletion(deps: CompletionDeps): Extension {
  return autocompletion({
    override: [wikiSource(deps), citeSource(deps)],
    icons: false,
    activateOnTyping: true,
    closeOnBlur: true,
    maxRenderedOptions: 30,
    optionClass: () => "cm-note-option",
    tooltipClass: () => "cm-note-complete",
  });
}
