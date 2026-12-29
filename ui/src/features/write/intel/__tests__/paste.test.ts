import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { EditorSelection, EditorState } from "@codemirror/state";
import { history, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { toast } from "~/components/Toast";
import type { CiteContext, HighlightDto } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { loadSyntaxSync } from "~/features/write/syntax";
import {
  clearCopiedQuote,
  rememberCopiedQuote,
  resolveCopiedQuote,
  type CopiedQuoteInput,
} from "~/features/research/copiedQuote";
import { pasteAsPlainText, quotePasteExtension } from "../paste";

beforeAll(() => {
  loadSyntaxSync(readFileSync(resolve(import.meta.dirname, "../../../write/syntax/pkg/typst_syntax_bg.wasm")));
});

const CTX: CiteContext = {
  syntax: "typst",
  bib_package: null,
  csquotes: false,
  style: "apa",
  page_wording: "labelled",
  language: "en",
};

const SOURCE = "A letter from an office is never only a message.";
const CITED = `#quote[${SOURCE}] @khan2018[p. 4]`;

const base = (over: Partial<CopiedQuoteInput> = {}): CopiedQuoteInput => ({
  projectId: "p1",
  citekey: "khan2018",
  text: SOURCE,
  clipboard: SOURCE,
  page: 3,
  lastPage: 3,
  rects: [{ x0: 0, y0: 0, x1: 10, y1: 10 }],
  section: "§2 Methods",
  prefix: "Khan writes that ",
  suffix: "",
  color: "yellow",
  highlightId: null,
  area: false,
  paperTitle: "On Office Letters",
  paperShort: "Khan 2018",
  sourceProjectTitle: "Seminar Paper",
  ...over,
});

const views: EditorView[] = [];
const originalClipboard = navigator.clipboard;
const activeToasts = () => toast.list().filter((x) => !x.leaving);

// jsdom has no layout ranges; CodeMirror measures text with them.
if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
}

function editor(doc: string, cursor: number, path = "chapters/03-retrieval.typ", projectId = "p1") {
  const ctx = { projectId, path: () => path, view: () => undefined, rev: () => 1 };
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc,
      selection: EditorSelection.cursor(cursor),
      extensions: [history(), quotePasteExtension(ctx)],
    }),
  });
  views.push(view);
  return view;
}

function paste(view: EditorView, text: string, opts: { shift?: boolean } = {}) {
  const data = { getData: (type: string) => (type === "text/plain" ? text : "") };
  if (opts.shift) {
    view.contentDOM.dispatchEvent(
      new KeyboardEvent("keydown", { key: "v", code: "KeyV", metaKey: true, shiftKey: true, bubbles: true }),
    );
  }
  const ev = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(ev, "clipboardData", { value: data });
  view.contentDOM.dispatchEvent(ev);
  return ev;
}

async function until(ready: () => boolean, ms = 1500) {
  const start = performance.now();
  while (!ready() && performance.now() - start < ms) await new Promise((r) => setTimeout(r, 10));
  return ready();
}

const highlight = (id = "h1"): HighlightDto => ({
  id,
  citekey: "khan2018",
  page: 3,
  color: "yellow",
  kind: "text",
  text: SOURCE,
  rects: [{ x0: 0, y0: 0, x1: 10, y1: 10 }],
  section: "§2 Methods",
  note: null,
  note_cites: [],
  used_in: [],
  created: "2026-12-01T10:00:00Z",
  edited: null,
});

afterEach(() => {
  views.splice(0).forEach((v) => v.destroy());
  clearCopiedQuote();
  clearMocks();
  toast.clear();
  Object.defineProperty(navigator, "clipboard", { value: originalClipboard, configurable: true });
});

describe("quote paste in the manuscript (Issue 11 §4)", () => {
  it("pastes quote + citation through citationText, one undo step, cursor behind it, highlight saved, toast", async () => {
    const created: unknown[] = [];
    const updated: unknown[] = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => CTX,
      highlight_create: (a) => {
        created.push(a.highlight);
        return highlight();
      },
      highlight_update: (a) => {
        updated.push(a);
        return highlight();
      },
    });
    rememberCopiedQuote(base());
    const view = editor("Khan writes .", "Khan writes ".length);
    const ev = paste(view, SOURCE);
    expect(ev.defaultPrevented).toBe(true);
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(view.state.doc.toString()).toBe(`Khan writes ${CITED}.`);
    expect(view.state.selection.main.head).toBe(`Khan writes ${CITED}`.length);
    expect(created).toHaveLength(1);
    expect(created[0]).toMatchObject({ page: 3, kind: "text", text: SOURCE, prefix: "Khan writes that " });
    expect(updated[0]).toMatchObject({ citekey: "khan2018" });
    const action = activeToasts().find((t) => t.title === "Quoted from Khan 2018, p. 4");
    expect(action).toBeTruthy();
    expect(action?.meta).toBe("Highlight saved in the paper.");
    expect(action?.actions?.[0]?.label).toBe("Paste as plain text");

    // One undo step removes the whole insertion.
    undo(view);
    expect(view.state.doc.toString()).toBe("Khan writes .");
  });

  it("pastes only when the clipboard text matches (also with Windows line ends)", async () => {
    let contexts = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => {
        contexts++;
        return CTX;
      },
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base());
    const other = editor("Note: ", "Note: ".length);
    paste(other, "A different quotation.");
    expect(await until(() => other.state.doc.toString() === "Note: A different quotation.")).toBe(true);
    expect(contexts).toBe(0);

    const win = editor("Khan writes ", "Khan writes ".length);
    paste(win, "A letter from an office is never\r\nonly a message.");
    expect(await until(() => win.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(win.state.doc.toString()).toBe(`Khan writes ${CITED}`);
  });

  it("plain text after a restart (no remembered source) and with ⇧⌘V", async () => {
    let contexts = 0;
    mockCommands({
      citations_context: () => {
        contexts++;
        return CTX;
      },
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
    });
    // Restart: memory is gone.
    rememberCopiedQuote(base());
    clearCopiedQuote();
    const restarted = editor("Khan writes ", "Khan writes ".length);
    paste(restarted, SOURCE);
    expect(await until(() => restarted.state.doc.toString() === `Khan writes ${SOURCE}`)).toBe(true);
    expect(activeToasts()).toHaveLength(0);

    // ⇧⌘V always pastes plain.
    rememberCopiedQuote(base());
    const shifted = editor("Khan writes ", "Khan writes ".length);
    paste(shifted, SOURCE, { shift: true });
    expect(await until(() => shifted.state.doc.toString() === `Khan writes ${SOURCE}`)).toBe(true);
    expect(contexts).toBe(0);
    expect(activeToasts()).toHaveLength(0);
  });

  it("stays plain in code, math, comments, cite commands, preamble and title fields", async () => {
    let contexts = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      citations_context: () => {
        contexts++;
        return CTX;
      },
    });
    rememberCopiedQuote(base());
    const cases: Array<[string, string]> = [
      ["chapters/03-retrieval.typ", "```\n|code\n```"],
      ["chapters/03-retrieval.typ", "math $x |+ y$"],
      ["chapters/03-retrieval.typ", "// comment |here\ntext"],
      ["chapters/03-retrieval.typ", "See @khan|2018 here"],
      ["chapters/03-retrieval.typ", 'See #cite(<khan|2018>) here'],
      ["chapters/03-retrieval.typ", "= My |Heading"],
      ["chapters/03-dense-retrieval.tex", "\\usepackage{x}\n|preamble\n\\begin{document}\nbody"],
      ["chapters/03-dense-retrieval.tex", "\\begin{document}\n\\title{My |Title}\nbody"],
      ["chapters/03-dense-retrieval.tex", "\\begin{document}\n\\autocite[|p.~4]{khan2018}"],
    ];
    for (const [path, marked] of cases) {
      const at = marked.indexOf("|");
      const doc = marked.slice(0, at) + marked.slice(at + 1);
      const view = editor(doc, at, path);
      // Caret is inside the plain region; default paste inserts the clean text only.
      paste(view, SOURCE);
      expect(await until(() => view.state.doc.toString().includes(SOURCE))).toBe(true);
      expect(view.state.doc.toString(), `${path}: ${marked}`).not.toContain("@khan2018");
    }
    expect(contexts).toBe(0);
    expect(activeToasts()).toHaveLength(0);
  });

  it("toast action replaces exactly what was inserted, also after typing elsewhere; changed text does nothing", async () => {
    let docText = "";
    const replaced: Array<{ from: number; to: number; text: string }> = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
      doc_open: (a) => ({ path: a.path, text: docText, rev: 1, dirty: false, conflict: false }),
      doc_replace_text: (a) => {
        replaced.push({ from: a.from as number, to: a.to as number, text: a.text as string });
        return { path: a.path, from: a.from, to: a.to, line: 1, rev: 2 };
      },
    });
    const inserted = (await resolveCopiedQuote(rememberCopiedQuote(base())))!;
    const view = editor("Khan writes .", "Khan writes ".length);
    paste(view, SOURCE);
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    // More typing elsewhere (before the quote and at the end).
    docText = `${view.state.doc.toString().replace("Khan writes ", "First. Khan writes ")} more`;
    const action = activeToasts().find((t) => t.actions?.[0]?.label === "Paste as plain text")!;
    await pasteAsPlainText(inserted, "p1", "chapters/03-retrieval.typ", "Khan writes ".length, CITED);
    expect(replaced).toEqual([
      { from: "First. Khan writes ".length, to: "First. Khan writes ".length + CITED.length, text: SOURCE },
    ]);
    expect(action).toBeTruthy();

    // Changed inside the inserted text: nothing is replaced and a toast says so.
    toast.clear();
    replaced.length = 0;
    docText = `First. Khan writes ${CITED.replace("message", "letter")}.`;
    const ok = await pasteAsPlainText(inserted, "p1", "chapters/03-retrieval.typ", "Khan writes ".length, CITED);
    expect(ok).toBe(false);
    expect(replaced).toEqual([]);
    expect(activeToasts().some((t) => t.title === "Couldn’t paste as plain text")).toBe(true);
  });

  it("an area highlight pastes only its citation with its page", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => CTX,
      highlight_update: () => highlight("area1"),
    });
    rememberCopiedQuote(
      base({ text: "", clipboard: "@khan2018[p. 4]", area: true, highlightId: "area1" }),
    );
    const view = editor("Figure shows ", "Figure shows ".length);
    paste(view, "@khan2018[p. 4]");
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(view.state.doc.toString()).toBe("Figure shows @khan2018[p. 4]");
  });

  it("a paper from another project asks first; add to this project’s library, then insert", async () => {
    let inTarget = false;
    let added = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) =>
        a.projectId === "p2" && !inTarget ? [] : [{ citekey: "khan2018" }],
      library_add_to_project_key: (a) => {
        expect(a.fromProject).toBe("p1");
        expect(a.toProject).toBe("p2");
        expect(a.citekey).toBe("khan2018");
        inTarget = true;
        added++;
        return "khan2018";
      },
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base());
    const view = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p2");
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    expect(await until(() => document.body.textContent?.includes("This quote is from a paper in another project") ?? false)).toBe(true);
    // Nothing inserted yet.
    expect(view.state.doc.toString()).toBe("Khan writes .");
    const add = [...document.querySelectorAll("button")]
      .filter((b) => b.textContent?.includes("Add to this project’s library"))
      .at(-1)!;
    add.click();
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(added).toBe(1);
    expect(view.state.doc.toString()).toBe(`Khan writes ${CITED}.`);
  });

  it("cites the key returned by add: existing paper under another key, or disambiguated key", async () => {
    const createdKeys: string[] = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) => (a.projectId === "p1" ? [] : [{ citekey: "khan2018" }]),
      library_add_to_project_key: () => "khan2018book",
      citations_context: () => CTX,
      highlight_create: (a) => {
        createdKeys.push(a.citekey as string);
        return highlight("h1");
      },
      highlight_update: () => highlight("h1"),
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const view = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p1");
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    expect(document.body.textContent).toContain("This quote is from a paper in another project");
    [...document.querySelectorAll("button")]
      .filter((b) => b.textContent?.includes("Add to this project’s library"))
      .at(-1)!
      .click();
    expect(await until(() => view.state.doc.toString().includes("@khan2018book"))).toBe(true);
    expect(view.state.doc.toString()).toBe(`Khan writes #quote[A letter from an office is never only a message.] @khan2018book[p. 4].`);
    expect(createdKeys).toEqual(["khan2018book"]);

    // Same key but another paper in the target: the command disambiguates a new key.
    clearCopiedQuote();
    toast.clear();
    createdKeys.length = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) => (a.projectId === "p1" ? [{ citekey: "khan2018" }] : [{ citekey: "khan2018" }]),
      library_paper: (a) => ({
        row: { citekey: a.citekey, title: a.projectId === "p2" ? "On Office Letters" : "Another Paper" },
        doi: a.projectId === "p2" ? "10.1/a" : "10.1/b",
        arxiv: null,
        pdf_sha: null,
      }),
      library_add_to_project_key: () => "khan2018b",
      citations_context: () => CTX,
      highlight_create: (a) => {
        createdKeys.push(a.citekey as string);
        return highlight("h1");
      },
      highlight_update: () => highlight("h1"),
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const next = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p1");
    paste(next, SOURCE);
    await new Promise((r) => setTimeout(r, 120));
    [...document.querySelectorAll("button")]
      .filter((b) => b.textContent?.includes("Add to this project’s library"))
      .at(-1)!
      .click();
    expect(await until(() => next.state.doc.toString().includes("@khan2018b"))).toBe(true);
    expect(createdKeys).toEqual(["khan2018b"]);
  });

  it("card anchor follows typing while waiting; Esc inserts nothing; Paste text only inserts plain", async () => {
    let release: (() => void) | null = null;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) =>
        a.projectId === "p2"
          ? new Promise((resolve) => {
              release = () => resolve([]);
            })
          : [{ citekey: "khan2018" }],
      library_add_to_project_key: () => "khan2018",
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base());
    const view = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p2");
    const spy = vi.spyOn(view, "coordsAtPos");
    paste(view, SOURCE);
    expect(await until(() => !!release)).toBe(true);
    view.dispatch({ changes: { from: 0, insert: "First. " } });
    release!();
    expect(await until(() => spy.mock.calls.length > 0)).toBe(true);
    expect(spy).toHaveBeenCalledWith("First. Khan writes ".length);
    await new Promise((r) => setTimeout(r, 50));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await new Promise((r) => setTimeout(r, 150));
    expect(view.state.doc.toString()).toBe("First. Khan writes .");
    expect(activeToasts()).toHaveLength(0);

    // Paste text only inserts the clean text without any citation.
    clearCopiedQuote();
    toast.clear();
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) => (a.projectId === "p2" ? [] : [{ citekey: "khan2018" }]),
    });
    rememberCopiedQuote(base());
    const only = editor("Khan writes ", "Khan writes ".length, "chapters/03-retrieval.typ", "p2");
    paste(only, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    [...document.querySelectorAll("button")].filter((b) => b.textContent?.includes("Paste text only")).at(-1)!.click();
    expect(await until(() => only.state.doc.toString() === `Khan writes ${SOURCE}`)).toBe(true);
  });

  it("same key in another project but another paper asks first; same paper cites directly", async () => {
    let targetDoe = "10.1000/b";
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      library_paper: (a) => ({
        row: { citekey: a.citekey, title: a.projectId === "p2" ? "On Office Letters" : a.projectId === "p1" && targetDoe === "10.1000/b" ? "Another Paper" : "On Office Letters" },
        doi: a.projectId === "p2" ? "10.1000/a" : targetDoe,
        arxiv: null,
        pdf_sha: null,
      }),
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const view = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p1");
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 120));
    expect(document.body.textContent).toContain("This quote is from a paper in another project");
    expect(view.state.doc.toString()).toBe("Khan writes .");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await new Promise((r) => setTimeout(r, 120));

    // Same paper under the same key (same DOI): no question, cite directly.
    clearCopiedQuote();
    toast.clear();
    targetDoe = "10.1000/a";
    rememberCopiedQuote(base({ projectId: "p2" }));
    const same = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p1");
    paste(same, SOURCE);
    expect(await until(() => same.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(same.state.doc.toString()).toBe(`Khan writes ${CITED}.`);
  });

  it("never inserts a key that does not resolve: plain text and why", async () => {
    let contexts = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [],
      citations_context: () => {
        contexts++;
        return CTX;
      },
    });
    rememberCopiedQuote(base());
    const view = editor("Khan writes .", "Khan writes ".length);
    paste(view, SOURCE);
    expect(await until(() => activeToasts().some((t) => t.title === "Pasted as plain text"))).toBe(true);
    const t = activeToasts().find((x) => x.title === "Pasted as plain text")!;
    expect(t.meta).toBe("This paper is not in this project’s library.");
    expect(view.state.doc.toString()).toBe(`Khan writes ${SOURCE}.`);
    expect(contexts).toBe(0);
  });

  it("inserts plain text with the reason when adding the paper fails or context is missing", async () => {
    const addFails = true;
    let contextOk = true;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) => (a.projectId === "p2" ? (addFails ? [] : [{ citekey: "khan2018" }]) : [{ citekey: "khan2018" }]),
      library_add_to_project_key: () => "",
      citations_context: () => {
        if (!contextOk) throw new Error("no context");
        return CTX;
      },
    });
    // Adding the paper failed -> plain text + reason.
    rememberCopiedQuote(base());
    const target = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p2");
    paste(target, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    expect(await until(() => document.body.textContent?.includes("Add to this project’s library") ?? false)).toBe(true);
    [...document.querySelectorAll("button")].filter((b) => b.textContent?.includes("Add to this project’s library")).at(-1)!.click();
    expect(await until(() => target.state.doc.toString() === `Khan writes ${SOURCE}.`)).toBe(true);
    expect(activeToasts().some((t) => t.title === "Pasted as plain text" && t.meta === "Couldn’t add the paper to this project’s library.")).toBe(true);

    // No citation context -> plain text + reason.
    toast.clear();
    clearCopiedQuote();
    contextOk = false;
    rememberCopiedQuote(base());
    const noCtx = editor("Khan writes .", "Khan writes ".length);
    paste(noCtx, SOURCE);
    expect(await until(() => noCtx.state.doc.toString() === `Khan writes ${SOURCE}.`)).toBe(true);
    expect(activeToasts().some((t) => t.title === "Pasted as plain text" && t.meta === "Couldn’t read the citation setup.")).toBe(true);
  });

  it("maps the insertion range through typing while waiting; different file inserts nothing", async () => {
    let releaseKey: (() => void) | null = null;
    let path = "chapters/03-retrieval.typ";
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () =>
        new Promise((resolve) => {
          releaseKey = () => resolve([{ citekey: "khan2018" }]);
        }),
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    const ctx = { projectId: "p1", path: () => path, view: () => undefined, rev: () => 1 };
    const view = new EditorView({
      parent: document.body,
      state: EditorState.create({
        doc: "Khan writes .",
        selection: EditorSelection.cursor("Khan writes ".length),
        extensions: [history(), quotePasteExtension(ctx)],
      }),
    });
    views.push(view);
    rememberCopiedQuote(base());
    paste(view, SOURCE);
    // Typing before the paste target while pages / library / context load.
    expect(await until(() => !!releaseKey)).toBe(true);
    view.dispatch({ changes: { from: 0, insert: "First. " } });
    releaseKey!();
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(view.state.doc.toString()).toBe(`First. Khan writes ${CITED}.`);

    // Same view switched to another file while the card / library check waits.
    clearCopiedQuote();
    toast.clear();
    let inTarget = false;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: (a) =>
        a.projectId === "p2" && !inTarget
          ? [{ citekey: "other" }]
          : [{ citekey: "khan2018" }],
      library_add_to_project_key: () => {
        inTarget = true;
        return "khan2018";
      },
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base());
    const other = editor("Khan writes .", "Khan writes ".length, "chapters/03-retrieval.typ", "p2");
    paste(other, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    expect(await until(() => document.body.textContent?.includes("Add to this project’s library") ?? false)).toBe(true);
    // Switch file in the same editor while the card was open.
    path = "chapters/04-evaluation.typ";
    other.setState(
      EditorState.create({
        doc: "Other chapter text",
        selection: EditorSelection.cursor(0),
        extensions: [quotePasteExtension(ctx)],
      }),
    );
    [...document.querySelectorAll("button")].filter((b) => b.textContent?.includes("Add to this project’s library")).at(-1)!.click();
    expect(await until(() => activeToasts().some((t) => t.title === "Nothing was pasted"))).toBe(true);
    expect(other.state.doc.toString()).toBe("Other chapter text");
  });

  it("second paste of the same copy only adds the usage, no second highlight", async () => {
    let creates = 0;
    const updates: string[] = [];
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => CTX,
      highlight_create: () => {
        creates++;
        return highlight("new-hl");
      },
      highlight_update: (a) => {
        updates.push(a.id as string);
        return highlight("new-hl");
      },
    });
    rememberCopiedQuote(base());
    const one = editor("Khan writes ", "Khan writes ".length);
    paste(one, SOURCE);
    expect(await until(() => one.state.doc.toString().includes("@khan2018"))).toBe(true);
    const two = editor("Again ", "Again ".length);
    paste(two, SOURCE);
    expect(await until(() => two.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(creates).toBe(1);
    expect(updates).toEqual(["new-hl", "new-hl"]);
  });

  it("double quotes inside an inline quote become single ones; block quotes keep them", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      citations_context: () => CTX,
      highlight_create: () => highlight(),
      highlight_update: () => highlight(),
    });
    rememberCopiedQuote(base({ text: 'Khan writes "hello" here.', clipboard: 'Khan writes "hello" here.' }));
    const view = editor("", 0);
    paste(view, 'Khan writes "hello" here.');
    expect(await until(() => view.state.doc.toString().includes("@khan2018"))).toBe(true);
    expect(view.state.doc.toString()).toBe('#quote[Khan writes \'hello\' here.] @khan2018[p. 4]');

    // 40 words or more: block quote keeps the double quotes.
    clearCopiedQuote();
    toast.clear();
    const long = Array.from({ length: 40 }, (_, i) => (i === 1 ? '"quoted"' : `word${i}`)).join(" ");
    rememberCopiedQuote(base({ text: long, clipboard: long, page: 2, lastPage: 2 }));
    const block = editor("", 0);
    paste(block, long);
    expect(await until(() => block.state.doc.toString().includes("#quote("))).toBe(true);
    expect(block.state.doc.toString()).toContain('"quoted"');
    expect(block.state.doc.toString()).toContain("#quote(attribution: [@khan2018[p. 3]], block: true)");
  });
});
