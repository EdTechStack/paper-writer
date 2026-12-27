import { afterEach, describe, expect, it, vi } from "vitest";
import { ChangeSet, EditorState, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { DiagnosticDto, Misspelling, ProjectFile, TextRange } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { EditorContext } from "../../seams";
import { Coverage, lineAligned } from "../spell/coverage";
import {
  nextSpell,
  spellAt,
  spellExtension,
  spellField,
  spellLanguages,
  SpellChecker,
  type SpellCheckFetch,
} from "../spell/extension";
import { resetSettingsStoreForTests } from "~/features/settings/store";
import { candidateFiles, diagnosticItems, runSpellChoice, spellMenuItems } from "../overlays";

const ctx: EditorContext = {
  projectId: "p1",
  path: () => "chapters/01.typ",
  view: () => undefined,
  rev: () => 1,
};
let views: EditorView[] = [];
afterEach(() => {
  views.forEach((v) => v.destroy());
  views = [];
  clearMocks();
});

/** Fake checker: every "teh"/"wrod" inside the requested ranges. */
function fakeFetch(text: () => string) {
  const calls: TextRange[][] = [];
  const fetch: SpellCheckFetch = async (_p, _path, ranges) => {
    calls.push(ranges);
    const out: Misspelling[] = [];
    const t = text();
    for (const r of ranges)
      for (const m of t.slice(r.from, r.to).matchAll(/\b(teh|wrod)\b/g))
        out.push({ from: r.from + m.index!, to: r.from + m.index! + m[0].length, word: m[0] });
    return out;
  };
  return { fetch, calls };
}

function mk(doc: string, fetch: SpellCheckFetch) {
  const view = new EditorView({
    state: EditorState.create({ doc, extensions: spellExtension(ctx, fetch) }),
    parent: document.body,
  });
  views.push(view);
  const checker = (view as unknown as { plugins: { value: unknown }[] }).plugins
    .map((p) => p.value)
    .find((v): v is SpellChecker => v instanceof SpellChecker)!;
  return { view, checker };
}

const marks = (view: EditorView) => {
  const out: [number, number, string][] = [];
  view.state.field(spellField).between(0, view.state.doc.length, (a, b, d) => {
    out.push([a, b, (d.spec as { word: string }).word]);
  });
  return out;
};

describe("coverage", () => {
  it("adds, merges, subtracts and reports gaps", () => {
    const c = new Coverage();
    c.add(0, 10);
    c.add(20, 30);
    c.add(10, 12);
    expect(c.intervals).toEqual([
      [0, 12],
      [20, 30],
    ]);
    expect(c.missing(5, 25)).toEqual([[12, 20]]);
    c.remove(22, 24);
    expect(c.missing(20, 30)).toEqual([[22, 24]]);
  });

  it("forgets only the lines an edit touched", () => {
    const doc = Text.of(["aaa", "bbb", "ccc"]);
    const c = new Coverage();
    c.add(0, doc.length);
    const ch = ChangeSet.of([{ from: 5, insert: "X" }], doc.length);
    const next = ch.apply(doc);
    c.map(ch, next);
    expect(c.missing(0, next.length)).toEqual([lineAligned(next, 5, 5)]);
  });
});

describe("spell check decorations", () => {
  it("marks misspellings of visible lines with the dotted underline", async () => {
    const doc = "I wrote teh wrod.\n$teh$ is math.\nClean line.";
    const { fetch, calls } = fakeFetch(() => doc);
    const { view, checker } = mk(doc, fetch);
    await checker.run();
    expect(calls).toHaveLength(1);
    expect(calls[0]).toEqual([{ from: 0, to: doc.length }]);
    expect(marks(view)).toEqual([
      [8, 11, "teh"],
      [12, 16, "wrod"],
      [19, 22, "teh"],
    ]);
    expect(view.dom.querySelectorAll(".tw-spell")).toHaveLength(3);
    expect(spellAt(view, 9)).toEqual({ from: 8, to: 11, word: "teh" });
    expect(nextSpell(view, 12)?.word).toBe("teh");
    expect(nextSpell(view, 30)?.from).toBe(8);
  });

  it("re-checks only the changed line", async () => {
    const doc = "teh one\nclean two\nclean three";
    let text = doc;
    const { fetch, calls } = fakeFetch(() => text);
    const { view, checker } = mk(doc, fetch);
    await checker.run();
    view.dispatch({ changes: { from: 8, insert: "teh " } });
    text = view.state.doc.toString();
    await checker.run();
    expect(calls[1]).toEqual([{ from: 8, to: 22 }]);
    expect(marks(view).map((m) => m[0])).toEqual([0, 8]);
    // Nothing left to check: no request.
    await checker.run();
    expect(calls).toHaveLength(2);
  });

  it("maps results through edits made while the request was in flight", async () => {
    const doc = "teh start";
    let release!: () => void;
    const fetch: SpellCheckFetch = (_p, _path, ranges) =>
      new Promise((res) => {
        release = () => res(ranges.length ? [{ from: 0, to: 3, word: "teh" }] : []);
      });
    const { view, checker } = mk(doc, fetch);
    const running = checker.run();
    view.dispatch({ changes: { from: 9, insert: " more" } }); // same line, after the word
    view.dispatch({ changes: { from: 0, insert: ">> " } });
    release();
    await running;
    // The word moved by 3 and is still verified by its text.
    expect(marks(view)).toEqual([[3, 6, "teh"]]);
  });

  it("drops results whose text changed", async () => {
    let release!: () => void;
    const fetch: SpellCheckFetch = () =>
      new Promise((res) => (release = () => res([{ from: 0, to: 3, word: "teh" }])));
    const { view, checker } = mk("teh x", fetch);
    const running = checker.run();
    view.dispatch({ changes: { from: 1, to: 3, insert: "he" } });
    release();
    await running;
    expect(marks(view)).toEqual([]);
  });
});


describe("project spell languages", () => {
  afterEach(() => resetSettingsStoreForTests());

  it("prefers the project override from the backend and re-checks when it changes", async () => {
    resetSettingsStoreForTests({ editor: { spell_languages: ["en_US"] } });
    let projectLangs: string[] | null = [];
    mockCommands({ project_settings_get: () => ({ spell_languages: projectLangs }) });
    const doc = "teh wrod";
    const { fetch, calls } = fakeFetch(() => doc);
    const { checker } = mk(doc, fetch);
    await checker.reloadProjectSettings();
    await new Promise((r) => setTimeout(r, 0));
    await checker.run();
    expect(calls).toHaveLength(0); // empty override = spell check off only here

    projectLangs = ["de_DE"];
    await checker.reloadProjectSettings();
    await new Promise((r) => setTimeout(r, 0));
    await checker.run();
    expect(calls.length).toBeGreaterThan(0);
  });

  it("falls back to the general setting and follows general setting changes", async () => {
    resetSettingsStoreForTests({ editor: { spell_languages: ["en_US"] } });
    mockCommands({ project_settings_get: () => ({ spell_languages: null }) });
    const doc = "teh";
    const { fetch, calls } = fakeFetch(() => doc);
    const { checker } = mk(doc, fetch);
    await checker.reloadProjectSettings();
    await new Promise((r) => setTimeout(r, 0));
    await checker.run();
    expect(calls.length).toBeGreaterThan(0);

    resetSettingsStoreForTests({ editor: { spell_languages: [] } });
    await new Promise((r) => setTimeout(r, 0));
    const before = calls.length;
    await checker.run();
    expect(calls.length).toBe(before); // general setting off
  });

  it("active language helper: project override wins, missing uses general", () => {
    resetSettingsStoreForTests({ editor: { spell_languages: ["en_US"] } });
    expect(spellLanguages(undefined)).toEqual(["en_US"]);
    expect(spellLanguages(null)).toEqual(["en_US"]);
    expect(spellLanguages([])).toEqual([]);
    expect(spellLanguages(["de_DE"])).toEqual(["de_DE"]);
  });
});

describe("spell menu", () => {
  it("lists ≤ 5 suggestions, then dictionary actions", () => {
    const items = spellMenuItems(["the", "ten", "tea", "eh", "tech"]);
    expect(items.map((i) => ("label" in i ? i.label : i.kind))).toEqual([
      "the",
      "ten",
      "tea",
      "eh",
      "tech",
      "separator",
      "Add to Project Dictionary",
      "Ignore",
    ]);
    expect(spellMenuItems([])[0]).toMatchObject({ label: "No Guesses Found", disabled: true });
  });

  it("replacing, adding and ignoring", async () => {
    const doc = "teh and teh again, wrod";
    const { fetch } = fakeFetch(() => doc);
    const { view, checker } = mk(doc, fetch);
    await checker.run();
    const add = vi.fn(() => null);
    const ignore = vi.fn(() => null);
    mockCommands({ spell_add_word: add, spell_ignore_word: ignore });

    const hit = spellAt(view, 1)!;
    await runSpellChoice(
      { view, ctx, hit, anchor: { x: 0, y: 0, width: 0, height: 0 }, suggestions: ["the"] },
      "s:0",
    );
    expect(view.state.doc.toString()).toBe("the and teh again, wrod");

    const teh = spellAt(view, 9)!;
    await runSpellChoice(
      { view, ctx, hit: teh, anchor: { x: 0, y: 0, width: 0, height: 0 }, suggestions: [] },
      "add",
    );
    expect(add).toHaveBeenCalledWith({ projectId: "p1", word: "teh" });
    expect(marks(view).map((m) => m[2])).toEqual(["wrod"]);

    const wrod = spellAt(view, 20)!;
    await runSpellChoice(
      { view, ctx, hit: wrod, anchor: { x: 0, y: 0, width: 0, height: 0 }, suggestions: [] },
      "ignore",
    );
    expect(ignore).toHaveBeenCalledWith({ projectId: "p1", word: "wrod" });
    expect(marks(view)).toEqual([]);
  });
});

describe("diagnostics list & choose file", () => {
  const d = (over: Partial<DiagnosticDto>): DiagnosticDto => ({
    id: "x",
    severity: "warning",
    title: "t",
    body: null,
    suggestion: null,
    message: "m",
    hints: [],
    path: "main.typ",
    from: 0,
    to: 1,
    line: 1,
    col: 1,
    fixes: [],
    ...over,
  });

  it("errors first, then by file and line; no-location items are inert", () => {
    const items = diagnosticItems([
      d({ id: "w", path: "b.typ", line: 3 }),
      d({ id: "e", severity: "error", path: "c.typ", line: 9 }),
      d({ id: "p", path: null }),
      d({ id: "w2", path: "b.typ", line: 1 }),
    ]);
    expect(items.map((i) => ("id" in i ? i.id : ""))).toEqual(["e", "p", "w2", "w"]);
    expect(items[0]).toMatchObject({ subtitle: "c.typ · line 9" });
    expect(items[1]).toMatchObject({ disabled: true, subtitle: "Outside the project" });
    expect(diagnosticItems([])[0]).toMatchObject({ label: "No errors or warnings", disabled: true });
  });

  it("offers project files of the missing file's kind, nearest name first", () => {
    const files: ProjectFile[] = [
      { path: "figures/arch.png", kind: "image", chapter: false },
      { path: "figures/overview.png", kind: "image", chapter: false },
      { path: "main.typ", kind: "typ", chapter: false },
    ];
    expect(candidateFiles(files, "figures/over.png").map((f) => f.path)).toEqual([
      "figures/overview.png",
      "figures/arch.png",
    ]);
    expect(candidateFiles(files, "chapters/x.typ").map((f) => f.path)).toEqual(["main.typ"]);
  });
});
