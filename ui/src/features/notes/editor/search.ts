/**
 * 07B: the open note highlights the list search's words (accent 700) and the
 * toolbar pill cycles them ("1 of 2 matches ⌃ ⌄", Enter / ⇧Enter).
 */
import { StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, type DecorationSet } from "@codemirror/view";
import { findMatches } from "../model";

type SearchState = {
  query: string;
  current: number;
  matches: Array<[number, number]>;
  deco: DecorationSet;
  stepped: boolean;
};

/** `current` set = the user stepped to that match (it gets the tint); unset = plain highlights (07B). */
export const setNoteSearch = StateEffect.define<{ query: string; current?: number }>();

const matchMark = Decoration.mark({ class: "cm-md-match" });
const currentMark = Decoration.mark({ class: "cm-md-match cm-md-match-current" });

function compute(doc: string, query: string, current: number, stepped: boolean): SearchState {
  const matches = query.trim() ? findMatches(doc, query) : [];
  const cur = matches.length ? Math.min(Math.max(current, 0), matches.length - 1) : 0;
  const deco = Decoration.set(
    matches.map(([a, b], i) => (stepped && i === cur ? currentMark : matchMark).range(a, b)),
  );
  return { query, current: cur, matches, deco, stepped };
}

export const noteSearchField = StateField.define<SearchState>({
  create: () => ({ query: "", current: 0, matches: [], deco: Decoration.none, stepped: false }),
  update(v, tr) {
    let next = v;
    for (const e of tr.effects) {
      if (e.is(setNoteSearch))
        next = compute(
          tr.state.doc.toString(),
          e.value.query,
          e.value.current ?? 0,
          e.value.current !== undefined,
        );
    }
    if (next === v && tr.docChanged && v.query)
      next = compute(tr.state.doc.toString(), v.query, v.current, v.stepped);
    return next;
  },
  provide: (f) => EditorView.decorations.from(f, (s) => s.deco),
});

export function noteSearch(): Extension {
  return noteSearchField;
}

export function searchInfo(view: EditorView): { current: number; total: number } {
  const s = view.state.field(noteSearchField);
  return { current: s.current, total: s.matches.length };
}

/** Select match `i` (wrapping) and scroll it into view. */
export function gotoMatch(view: EditorView, i: number) {
  const s = view.state.field(noteSearchField);
  if (!s.matches.length) return;
  const n = ((i % s.matches.length) + s.matches.length) % s.matches.length;
  const [from] = s.matches[n]!;
  view.dispatch({
    effects: [
      setNoteSearch.of({ query: s.query, current: n }),
      EditorView.scrollIntoView(from, { y: "center" }),
    ],
  });
}
