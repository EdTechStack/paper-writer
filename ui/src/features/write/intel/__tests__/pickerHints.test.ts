import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { completionStatus, startCompletion } from "@codemirror/autocomplete";
import type { CiteCandidate, CiteContext } from "~/ipc/client";
import { isMac } from "~/lib/platform";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { registerCompletionProvider, type CompletionProvider, type EditorContext } from "../../seams";
import { applyAlternative, completionExtension } from "../completion/extension";
import { createLatexCitesProvider, latexCitationResponse } from "../completion/latexCites";
import { createLibraryProvider, LIBRARY_HINTS, libraryRow } from "../completion/libraryProvider";

const cand = (citekey: string): CiteCandidate => ({
  citekey,
  title: "On Office Letters",
  authors_short: "Khan",
  authors: ["Khan"],
  venue: null,
  year: 2018,
  highlight_count: 0,
  has_pdf: true,
  reading: "unread",
});

const ctx = (over: Partial<CiteContext> = {}): CiteContext => ({
  syntax: "typst",
  bib_package: null,
  csquotes: false,
  style: "apa",
  page_wording: "labelled",
  language: "en",
  ...over,
});

if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
}

const pageWord = isMac ? "with page" : "page";
const four = `${KEY_LABELS.enter} cite · ${KEY_LABELS.altEnter} ${pageWord} · ${KEY_LABELS.modEnter} quote · ${KEY_LABELS.shiftEnter} in the sentence`;
const three = `${KEY_LABELS.enter} cite · ${KEY_LABELS.altEnter} ${pageWord} · ${KEY_LABELS.modEnter} quote`;

describe("@ picker hints and ⇧↩ (03I, Issue 11 §6)", () => {
  it("library rows have four hints on one line and ⇧↩ cites inside the sentence", () => {
    expect(LIBRARY_HINTS).toBe(four);
    const row = libraryRow(cand("khan2018"), ctx());
    expect(row.alternatives?.shift).toBe('#cite(<khan2018>, form: "prose")');
  });

  it("LaTeX biblatex and natbib get four hints; plain BibTeX gets three and no ⇧↩ command", () => {
    const base = ctx({ syntax: "latex", page_wording: "bare" });
    const bib = latexCitationResponse(0, "khan", [cand("khan2018")], { ...base, bib_package: "biblatex" }, false)!;
    expect(bib.rows[0]!.hints).toBe(four);
    expect(bib.rows[0]!.alternatives?.shift).toBe("\\textcite{khan2018}");

    const nat = latexCitationResponse(0, "khan", [cand("khan2018")], { ...base, bib_package: "natbib" }, false)!;
    expect(nat.rows[0]!.hints).toBe(four);
    expect(nat.rows[0]!.alternatives?.shift).toBe("\\citet{khan2018}");

    const plain = latexCitationResponse(0, "khan", [cand("khan2018")], { ...base, bib_package: "none" }, false)!;
    expect(plain.rows[0]!.hints).toBe(three);
    expect(plain.rows[0]!.hints).not.toContain("in the sentence");
    expect(plain.rows[0]!.alternatives?.shift).toBeUndefined();
  });

  it("⇧↩ applies the prose form in the editor", async () => {
    const { registerCompletionProvider } = await import("../../seams");
    const provider: CompletionProvider = {
      id: "shift-test",
      priority: 99,
      trigger: /@[\w]*$/,
      complete: async () => ({
        from: 4,
        rows: [
          {
            title: "Khan",
            apply: "@khan2018",
            alternatives: { shift: '#cite(<khan2018>, form: "prose")' },
          },
        ],
      }),
    };
    const off = registerCompletionProvider(provider);
    const editorCtx: EditorContext = { projectId: "p", path: () => "chapters/03.typ", view: () => undefined, rev: () => 0 };
    const view = new EditorView({
      parent: document.body,
      state: EditorState.create({ doc: "see @kha", selection: { anchor: 8 }, extensions: [completionExtension(editorCtx)] }),
    });
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++) await new Promise((r) => setTimeout(r, 10));
    expect(completionStatus(view.state)).toBe("active");
    // Shift+Enter reaches ⇧↩.
    view.contentDOM.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter", shiftKey: true, bubbles: true }));
    expect(view.state.doc.toString()).toBe('see #cite(<khan2018>, form: "prose")');
    expect(applyAlternative(view, "shift")).toBe(false);
    off();
    view.destroy();
  });

  it("⌘↩ inside \\autocite{} quotes the whole cite command instead of doing nothing", async () => {
    let seen: { key: string; range?: { from: number; to: number } } | null = null;
    const provider: CompletionProvider = {
      id: "latex-inside-quote-test",
      priority: 99,
      trigger: /\\[A-Za-z]*cite[A-Za-z]*\*?(?:\[[^\]]*\])*\{[^}]*$/,
      complete: async () => ({
        from: 10,
        rows: [
          {
            title: "Khan",
            apply: "khan2018",
            quoteRange: { from: 0, to: 14 },
          },
        ],
      }),
      onAlternative: (key, row) => {
        seen = { key, range: row.quoteRange };
        return key === "mod";
      },
    };
    const off = registerCompletionProvider(provider);
    const editorCtx: EditorContext = { projectId: "p", path: () => "chapters/03.tex", view: () => undefined, rev: () => 0 };
    const view = new EditorView({
      parent: document.body,
      state: EditorState.create({ doc: "\\autocite{kha}", selection: { anchor: 13 }, extensions: [completionExtension(editorCtx)] }),
    });
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++) await new Promise((r) => setTimeout(r, 10));
    expect(completionStatus(view.state)).toBe("active");
    expect(applyAlternative(view, "mod")).toBe(true);
    expect(seen).toEqual({ key: "mod", range: { from: 0, to: 14 } });
    expect(view.state.doc.toString()).toBe("\\autocite{kha}");
    off();
    view.destroy();
  });

  it("LaTeX inside-command rows carry the whole cite command as quoteRange", async () => {
    const lib = createLibraryProvider({
      candidates: async () => [cand("khan2018")],
      context: async () => ctx({ syntax: "latex", bib_package: "biblatex", page_wording: "bare" }),
    });
    const provider = createLatexCitesProvider(lib, {
      context: async () => ctx({ syntax: "latex", bib_package: "biblatex", page_wording: "bare" }),
    });
    const doc = "See \\autocite{kha} here.";
    const r = await provider.complete({
      projectId: "p",
      path: "chapters/03.tex",
      offset: 17,
      lineBefore: "See \\autocite{kha",
      docText: doc,
      explicit: false,
      signal: new AbortController().signal,
    });
    expect(r?.rows[0]?.quoteRange).toEqual({ from: 4, to: 18 });
  });

  it("quoting inside \\autocite{} replaces the whole command", async () => {
    const { insertQuote } = await import("../library");
    const view = new EditorView({ state: EditorState.create({ doc: "\\autocite{kha}" }) });
    insertQuote(
      {
        view,
        projectId: "p",
        context: { ...ctx({ syntax: "latex", bib_package: "biblatex", page_wording: "bare" }), csquotes: true },
        citekey: "khan2018",
        from: 0,
        to: 14,
      },
      {
        id: "h1",
        citekey: "khan2018",
        page: 1,
        color: "yellow",
        kind: "text",
        text: "the whole output",
        rects: [],
        section: null,
        note: null,
        note_cites: [],
        used_in: [],
        created: "2026-11-10T10:00:00Z",
        edited: null,
        not_found: false,
      },
    );
    expect(view.state.doc.toString()).toBe("\\enquote{the whole output}~\\autocite[2]{khan2018}");
    view.destroy();
  });

  it("⇧↩ does nothing on a row without the prose command (plain BibTeX)", async () => {
    const { registerCompletionProvider } = await import("../../seams");
    const provider: CompletionProvider = {
      id: "shift-plain-test",
      priority: 99,
      trigger: /@[\w]*$/,
      complete: async () => ({ from: 4, rows: [{ title: "Khan", apply: "@khan2018" }] }),
    };
    const off = registerCompletionProvider(provider);
    const editorCtx: EditorContext = { projectId: "p", path: () => "chapters/03.tex", view: () => undefined, rev: () => 0 };
    const view = new EditorView({
      parent: document.body,
      state: EditorState.create({ doc: "see @kha", selection: { anchor: 8 }, extensions: [completionExtension(editorCtx)] }),
    });
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++) await new Promise((r) => setTimeout(r, 10));
    expect(completionStatus(view.state)).toBe("active");
    view.contentDOM.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter", shiftKey: true, bubbles: true }));
    expect(view.state.doc.toString()).toBe("see @kha");
    off();
    view.destroy();
  });
});
