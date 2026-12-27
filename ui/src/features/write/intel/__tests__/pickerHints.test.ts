import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { completionStatus, startCompletion } from "@codemirror/autocomplete";
import type { CiteCandidate, CiteContext } from "~/ipc/client";
import { isMac } from "~/lib/platform";
import { KEY_LABELS } from "~/shell/keyboardMap";
import type { CompletionProvider, EditorContext } from "../../seams";
import { applyAlternative, completionExtension } from "../completion/extension";
import { latexCitationResponse } from "../completion/latexCites";
import { LIBRARY_HINTS, libraryRow } from "../completion/libraryProvider";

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
