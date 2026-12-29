import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { EditorSelection, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { afterEach, describe, expect, it } from "vitest";
import {
  continueList,
  toggleBold,
  toggleBullet,
  toggleHeading,
  toggleItalic,
  toggleTask,
} from "../editor/commands";
import { fuzzyScore } from "../editor/completion";
import { citeAt, livePreview, setFocused, wikiAt } from "../editor/livePreview";
import { gotoMatch, noteSearch, searchInfo, setNoteSearch } from "../editor/search";

const views: EditorView[] = [];
afterEach(() => views.splice(0).forEach((v) => v.destroy()));

function make(doc: string, cursor = 0, focused = false) {
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc,
      selection: EditorSelection.cursor(cursor),
      extensions: [markdown({ base: markdownLanguage }), livePreview(), noteSearch()],
    }),
  });
  if (focused) view.dispatch({ effects: setFocused.of(true) });
  views.push(view);
  return view;
}

const html = (v: EditorView) => v.contentDOM.innerHTML;
const text = (v: EditorView) => v.contentDOM.textContent ?? "";

describe("live preview", () => {
  const DOC = [
    "Intro with **bold** and *adaptive*.",
    "",
    "> The Lattice-Sequence model uses the same document.",
    "",
    "## Why it matters",
    "",
    "- Granularity decides when.",
    "- critique @corrigan2024segmentlevel and [[Tessera tokens]].",
    "",
    "- [x] Add Table 3.1",
    "- [ ] Ask Prof. Weber",
  ].join("\n");

  it("renders headings, marks, quotes, bullets, tasks, cites and links with syntax hidden", () => {
    const v = make(DOC);
    expect(html(v)).toContain("cm-md-h2");
    expect(html(v)).toContain("cm-md-strong");
    expect(html(v)).toContain("cm-md-em");
    expect(html(v)).toContain("cm-md-quote");
    expect(html(v)).toContain('data-cite="corrigan2024segmentlevel"');
    expect(html(v)).toContain('data-note="Tessera tokens"');
    expect(v.contentDOM.querySelectorAll(".cm-md-bullet")).toHaveLength(2);
    expect(v.contentDOM.querySelectorAll(".cm-md-check")).toHaveLength(2);
    expect(v.contentDOM.querySelectorAll(".cm-md-check-on")).toHaveLength(1);
    expect(html(v)).toContain("cm-md-done");
    const t = text(v);
    expect(t).not.toContain("**");
    expect(t).not.toContain("## ");
    expect(t).not.toContain("[[");
    expect(t).not.toContain("> ");
  });

  it("shows the syntax on the focused cursor line only", () => {
    const v = make(DOC, 3, true);
    expect(text(v)).toContain("**bold**");
    expect(text(v)).not.toContain("## ");
  });

  it("toggles a task by clicking its checkbox", () => {
    const v = make(DOC);
    const box = v.contentDOM.querySelectorAll<HTMLElement>(".cm-md-check")[1]!;
    box.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    expect(v.state.doc.toString()).toContain("- [x] Ask Prof. Weber");
  });

  it("finds cites and wiki links at a position", () => {
    const v = make(DOC);
    const pos = v.state.doc.toString().indexOf("@corrigan") + 3;
    expect(citeAt(v.state, pos)?.key).toBe("corrigan2024segmentlevel");
    const w = v.state.doc.toString().indexOf("Tessera tokens") + 2;
    expect(wikiAt(v.state, w)?.title).toBe("Tessera tokens");
    expect(citeAt(v.state, 0)).toBeNull();
  });

  it("does not treat e-mail addresses as cites", () => {
    const v = make("mail me at lena@uni-muenster.de");
    expect(html(v)).not.toContain("data-cite");
  });

  it("renders a pasted quote's source line as a blue key inside the quote bar", () => {
    const v = make("> “A letter from an office is never only a message.”\n>\n> — @khan2018, p. 4");
    expect(html(v)).toContain("cm-md-quote-attr");
    expect(html(v)).toContain('data-cite="khan2018"');
    expect(text(v)).toContain("@khan2018, p. 4");
    expect(text(v)).not.toContain("—");
  });
});

describe("format commands", () => {
  it("wraps and unwraps bold / italic", () => {
    const v = make("make adaptive work", 7);
    toggleItalic(v);
    expect(v.state.doc.toString()).toBe("make *adaptive* work");
    toggleItalic(v);
    expect(v.state.doc.toString()).toBe("make adaptive work");
    v.dispatch({ selection: EditorSelection.range(0, 4) });
    toggleBold(v);
    expect(v.state.doc.toString()).toBe("**make** adaptive work");
  });

  it("toggles line prefixes (heading, bullet, task) and swaps between them", () => {
    const v = make("Why it matters", 2);
    toggleHeading(v);
    expect(v.state.doc.toString()).toBe("## Why it matters");
    toggleBullet(v);
    expect(v.state.doc.toString()).toBe("- Why it matters");
    toggleTask(v);
    expect(v.state.doc.toString()).toBe("- [ ] Why it matters");
    toggleTask(v);
    expect(v.state.doc.toString()).toBe("Why it matters");
  });

  it("continues lists on Enter and ends them on an empty item", () => {
    const v = make("- [x] one", 9);
    expect(continueList(v)).toBe(true);
    expect(v.state.doc.toString()).toBe("- [x] one\n- [ ] ");
    expect(continueList(v)).toBe(true);
    expect(v.state.doc.toString()).toBe("- [x] one\n");
    const plain = make("not a list", 3);
    expect(continueList(plain)).toBe(false);
  });
});

describe("note search (07B)", () => {
  it("counts and cycles matches", () => {
    const v = make("Granularity decides.\n- [x] comparing granularity");
    v.dispatch({ effects: setNoteSearch.of({ query: "granularity" }) });
    expect(searchInfo(v)).toEqual({ current: 0, total: 2 });
    expect(v.contentDOM.querySelectorAll(".cm-md-match")).toHaveLength(2);
    gotoMatch(v, 1);
    expect(searchInfo(v).current).toBe(1);
    gotoMatch(v, 2);
    expect(searchInfo(v).current).toBe(0);
  });
});

describe("completion matching", () => {
  it("ranks prefixes over word starts over subsequences", () => {
    const p = fuzzyScore("Tessera reflection tokens", "tes")!;
    const w = fuzzyScore("Tessera reflection tokens", "refl")!;
    const sub = fuzzyScore("Tessera reflection tokens", "srt")!;
    expect(p).toBeGreaterThan(w);
    expect(w).toBeGreaterThan(sub);
    expect(fuzzyScore("abc", "xyz")).toBeNull();
  });
});
