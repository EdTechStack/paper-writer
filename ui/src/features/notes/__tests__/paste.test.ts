import { EditorSelection, EditorState } from "@codemirror/state";
import { history, undo } from "@codemirror/commands";
import { EditorView } from "@codemirror/view";
import { emit } from "@tauri-apps/api/event";
import { afterEach, describe, expect, it } from "vitest";
import { toast } from "~/components/Toast";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { clearCopiedQuote, copiedQuote, rememberCopiedQuote, type CopiedQuoteInput } from "~/features/research/copiedQuote";
import { notePasteExtension } from "../editor/paste";
import { listenCopiedQuote } from "../NotesWindow";

const SOURCE = "A letter from an office is never only a message.";
const FORMATTED = `> “${SOURCE}”\n>\n> — @khan2018, p. 4`;

const base = (over: Partial<CopiedQuoteInput> = {}): CopiedQuoteInput => ({
  projectId: "p1",
  citekey: "khan2018",
  text: SOURCE,
  clipboard: SOURCE,
  page: 3,
  lastPage: 3,
  rects: [{ x0: 0, y0: 0, x1: 10, y1: 10 }],
  section: "§2 Methods",
  prefix: "",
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
const activeToasts = () => toast.list().filter((x) => !x.leaving);

if (typeof Range !== "undefined" && !Range.prototype.getClientRects) {
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
  Range.prototype.getBoundingClientRect = () => new DOMRect();
}

function editor(doc: string, cursor: number, projectId = "p1") {
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc,
      selection: EditorSelection.cursor(cursor),
      extensions: [history(), notePasteExtension(() => projectId)],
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

afterEach(() => {
  views.splice(0).forEach((v) => v.destroy());
  clearCopiedQuote();
  clearMocks();
  toast.clear();
});

describe("quote paste in notes (Issue 11 §4)", () => {
  it("pastes the note's own quote format with paper and page, one undo step, with a toast", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
    });
    rememberCopiedQuote(base());
    const view = editor("Compare with ", "Compare with ".length);
    const ev = paste(view, SOURCE);
    expect(ev.defaultPrevented).toBe(true);
    expect(await until(() => view.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    expect(view.state.doc.toString()).toBe(`Compare with \n${FORMATTED}\n\n`);
    expect(view.state.selection.main.head).toBe(`Compare with \n${FORMATTED}\n\n`.length);
    const t = activeToasts().find((x) => x.title === "Quoted from Khan 2018, p. 4");
    expect(t).toBeTruthy();
    expect(t?.actions?.[0]?.label).toBe("Paste as plain text");

    undo(view);
    expect(view.state.doc.toString()).toBe("Compare with ");
  });

  it("keeps the quote block on its own lines mid-line and leaves a blank line after", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
    });
    rememberCopiedQuote(base());
    const mid = editor("Intro more", 6);
    paste(mid, SOURCE);
    expect(await until(() => mid.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    expect(mid.state.doc.toString()).toBe(`Intro \n${FORMATTED}\n\nmore`);

    clearCopiedQuote();
    toast.clear();
    rememberCopiedQuote(base());
    const start = editor("Intro\n", 6);
    paste(start, SOURCE);
    expect(await until(() => start.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    expect(start.state.doc.toString()).toBe(`Intro\n${FORMATTED}\n\n`);
  });

  it("replaces the pasted quote with plain text from the toast action", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
    });
    rememberCopiedQuote(base());
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    expect(await until(() => view.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    // Type elsewhere after the quote.
    view.dispatch({ changes: { from: view.state.doc.length, insert: " And more." } });
    const action = activeToasts().find((x) => x.actions?.[0]?.label === "Paste as plain text")!;
    action.actions![0]!.onClick();
    expect(await until(() => view.state.doc.toString() === `Compare with ${SOURCE} And more.`)).toBe(true);
  });

  it("stays plain in code blocks and inline code; ⇧⌘V and no memory stay plain", async () => {
    let calls = 0;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => {
        calls++;
        return [{ citekey: "khan2018" }];
      },
    });
    rememberCopiedQuote(base());
    const inline = editor("Use `` and text", 5);
    paste(inline, SOURCE);
    expect(await until(() => inline.state.doc.toString().includes(SOURCE))).toBe(true);
    expect(inline.state.doc.toString()).not.toContain("Khan 2018, p. 4");

    const fenced = editor("```\n\n```", 4);
    paste(fenced, SOURCE);
    expect(await until(() => fenced.state.doc.toString().includes(SOURCE))).toBe(true);
    expect(fenced.state.doc.toString()).not.toContain("Khan 2018, p. 4");

    const shifted = editor("Compare with ", "Compare with ".length);
    paste(shifted, SOURCE, { shift: true });
    expect(await until(() => shifted.state.doc.toString() === `Compare with ${SOURCE}`)).toBe(true);

    const restarted = editor("Compare with ", "Compare with ".length);
    clearCopiedQuote();
    paste(restarted, SOURCE);
    expect(await until(() => restarted.state.doc.toString() === `Compare with ${SOURCE}`)).toBe(true);
    expect(calls).toBe(0);
  });

  it("maps the insertion through typing; a destroyed view (other note) inserts nothing", async () => {
    let release: (() => void) | null = null;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () =>
        new Promise((resolve) => {
          release = () => resolve([{ citekey: "khan2018" }]);
        }),
    });
    rememberCopiedQuote(base());
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    expect(await until(() => !!release)).toBe(true);
    view.dispatch({ changes: { from: 0, insert: "First. " } });
    release!();
    expect(await until(() => view.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    expect(view.state.doc.toString()).toBe(`First. Compare with \n${FORMATTED}\n\n`);

    // Switched note while waiting: old view destroyed, nothing inserted there.
    clearCopiedQuote();
    toast.clear();
    release = null;
    rememberCopiedQuote(base());
    const gone = editor("Old note ", "Old note ".length);
    paste(gone, SOURCE);
    expect(await until(() => !!release)).toBe(true);
    gone.destroy();
    release!();
    expect(await until(() => activeToasts().some((t) => t.title === "Nothing was pasted"))).toBe(true);
    expect(gone.state.doc.toString()).toBe("Old note ");
  });

  it("missing key in this project pastes plain text and says why", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [],
    });
    rememberCopiedQuote(base());
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    expect(await until(() => view.state.doc.toString() === `Compare with ${SOURCE}`)).toBe(true);
    expect(activeToasts().some((t) => t.title === "Pasted as plain text" && t.meta === "This paper is not in this project’s library.")).toBe(true);
  });

  it("same key in another project but another paper asks first", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [{ citekey: "khan2018" }],
      library_paper: (a) => ({
        row: { citekey: "khan2018", title: a.projectId === "p2" ? "On Office Letters" : "Another Paper" },
        doi: a.projectId === "p2" ? "10.1000/a" : "10.1000/b",
        arxiv: null,
        pdf_sha: null,
      }),
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 120));
    expect(document.body.textContent).toContain("This quote is from a paper in another project");
    expect(view.state.doc.toString()).toBe("Compare with ");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    await new Promise((r) => setTimeout(r, 120));
  });

  it("a paper from another project asks first and adds it to this project's library", async () => {
    let added = 0;
    let inTarget = false;
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => (inTarget ? [{ citekey: "khan2018" }] : []),
      library_add_to_project_key: (a) => {
        expect(a.fromProject).toBe("p2");
        expect(a.toProject).toBe("p1");
        expect(a.citekey).toBe("khan2018");
        inTarget = true;
        added++;
        return "khan2018";
      },
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    expect(document.body.textContent).toContain("This quote is from a paper in another project");
    expect(view.state.doc.toString()).toBe("Compare with ");
    [...document.querySelectorAll("button")]
      .filter((b) => b.textContent?.includes("Add to this project’s library"))
      .at(-1)!
      .click();
    expect(await until(() => view.state.doc.toString().includes("@khan2018, p. 4"))).toBe(true);
    expect(added).toBe(1);
  });

  it("uses the key returned by add when the paper exists under another key", async () => {
    mockCommands({
      library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }),
      cite_candidates: () => [],
      library_add_to_project_key: () => "khan2018book",
    });
    rememberCopiedQuote(base({ projectId: "p2" }));
    const view = editor("Compare with ", "Compare with ".length);
    paste(view, SOURCE);
    await new Promise((r) => setTimeout(r, 100));
    [...document.querySelectorAll("button")]
      .filter((b) => b.textContent?.includes("Add to this project’s library"))
      .at(-1)!
      .click();
    expect(await until(() => view.state.doc.toString().includes("@khan2018book, p. 4"))).toBe(true);
    expect(view.state.doc.toString()).toContain("> — @khan2018book, p. 4");
  });

  it("receives the source from the main window's event in the Notes window", async () => {
    mockCommands({ library_printed_pages: () => ({ labels: ["1", "2", "3", "4"], source: "label" }) });
    listenCopiedQuote();
    await new Promise((r) => setTimeout(r, 20));
    await emit("write://quote-copied", {
      project_id: "p1",
      citekey: "khan2018",
      text: SOURCE,
      clipboard: SOURCE,
      page: 3,
      last_page: 3,
      area: false,
      highlight_id: null,
      paper_title: "On Office Letters",
      paper_short: "Khan 2018",
      source_project_title: "Seminar Paper",
    });
    expect(await until(() => copiedQuote()?.text === SOURCE)).toBe(true);
    expect(copiedQuote()?.paperShort).toBe("Khan 2018");
  });
});
