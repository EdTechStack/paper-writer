import { describe, expect, it, vi } from "vitest";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  completionStatus,
  currentCompletions,
  moveCompletionSelection,
  selectedCompletion,
  startCompletion,
} from "@codemirror/autocomplete";
import type { BibEntryDto, DocumentInfoDto } from "~/ipc/client";
import type { CompletionProvider, CompletionRequest, CompletionResponse, EditorContext } from "../../seams";
import { fuzzyMatch, fuzzyScore, rankMatches } from "../completion/fuzzy";
import { mergeGrouped, resolveCompletion } from "../completion/registry";
import {
  authorLine,
  citeQuery,
  createRefsProvider,
  documentTargets,
  groupedResponse,
  headingLabels,
  type RefsDeps,
} from "../completion/refsProvider";
import { completionExtension, syncFooter, type TwCompletion } from "../completion/extension";

// ── Fixtures: the demo project (refs.bib + chapter 3) ────────────────────────

const bib = (key: string, authors: string[], year: string, title: string): BibEntryDto => ({
  key,
  authors,
  year,
  title,
  venue: null,
  entry_type: "inproceedings",
  file: "refs.bib",
});

const ENTRIES: BibEntryDto[] = [
  bib("abernathy2020selecting", ["Abernathy", "Ferraro", "Hargrove", "Jessup", "Marlow"], "2020", "Selecting Evidence before Writing Grounded Answers"),
  bib("bellweather2020hidden", ["Bellweather", "Zeller", "Delgado", "Ibrahim", "Mensah"], "2020", "Hidden Index Lookup during Language Model Pre-Training"),
  bib("corrigan2024segmentlevel", ["Corrigan", "Vogel", "Costa", "Horvat", "Novak"], "2024", "Segment-Level Checking for Grounded Answer Generation"),
  bib("hollister2023tutorial", ["Corrigan", "Okafor", "Duarte", "Wagner"], "2023", "Retrieval-Grounded Language Models: A Practical Tutorial"),
  bib("ballard2020twotower", ["Ballard", "Rothwell", "Underhill", "Whitlock"], "2020", "Two-Tower Models for Open-Domain Passage Search"),
  bib("hargrove2021evidence", ["Hargrove", "Yamada"], "2021", "Evidence sets for low-resource search under tight latency budgets"),
  bib("fairbanks2023stored", ["Fairbanks", "Wagner", "Dominguez", "Jovanovic", "Oduya", "Yamaguchi"], "2023", "When Not to Trust Language Models"),
  bib("ashcombe2017layered", ["Ashcombe", "Larkspur", "Netherby"], "2017", "Layered Query-Key Networks for Sequence Transduction"),
];

const h = (level: number, text: string, number: string, page: number, path: string) => ({
  level,
  text,
  number,
  page,
  path,
  offset: 0,
});

const INFO: DocumentInfoDto = {
  page_count: 30,
  headings: [
    h(1, "Introduction", "1", 5, "chapters/01-introduction.typ"),
    h(2, "Motivation", "1.1", 5, "chapters/01-introduction.typ"),
    h(2, "Contributions", "1.2", 6, "chapters/01-introduction.typ"),
    h(1, "Background", "2", 8, "chapters/02-background.typ"),
    h(2, "Language models", "2.1", 8, "chapters/02-background.typ"),
    h(2, "Dense retrieval", "2.2", 9, "chapters/02-background.typ"),
    h(1, "Retrieval Strategies", "3", 11, "chapters/03-retrieval.typ"),
    h(2, "Sequence- vs. token-level retrieval", "3.1", 11, "chapters/03-retrieval.typ"),
    h(2, "Critique and filtering", "3.2", 12, "chapters/03-retrieval.typ"),
    h(1, "Evaluation", "4", 14, "chapters/04-evaluation.typ"),
  ],
  labels: [
    { name: "ch:introduction", kind: "heading", page: 5 },
    { name: "sec:motivation", kind: "heading", page: 5 },
    { name: "sec:contributions", kind: "heading", page: 6 },
    { name: "ch:background", kind: "heading", page: 8 },
    { name: "sec:dense-retrieval", kind: "heading", page: 9 },
    { name: "fig:pipeline", kind: "figure", page: 9 },
    { name: "ch:retrieval", kind: "heading", page: 11 },
    { name: "sec:granularity", kind: "heading", page: 11 },
    { name: "tab:granularity", kind: "figure", page: 11 },
    { name: "eq:loss", kind: "equation", page: 12 },
    { name: "ch:evaluation", kind: "heading", page: 14 },
  ],
  figures: [
    { kind: "image", number: "2.1", caption: "Retrieve-then-generate pipeline.", label: "fig:pipeline", page: 9 },
    { kind: "table", number: "3.1", caption: "Retrieval granularity by model.", label: "tab:granularity", page: 11 },
    { kind: "raw", number: "1", caption: "Retriever loop", label: "lst:loop", page: 12 },
    { kind: "image", number: "3.2", caption: "Unlabelled", label: null, page: 12 },
  ],
  cited_keys: [],
  front_matter_pages: 4,
  body_words: 3412,
  markers: [],
  back_matter_page: null,
};

const CH3 = "chapters/03-retrieval.typ";

const request = (lineBefore: string, over: Partial<CompletionRequest> = {}): CompletionRequest => ({
  projectId: "p",
  path: CH3,
  offset: 100,
  lineBefore,
  explicit: false,
  signal: new AbortController().signal,
  ...over,
});

const respond = (query: string) => groupedResponse({ offset: 100, path: CH3 }, query, ENTRIES, INFO)!;
const groupRows = (r: CompletionResponse, g: string) => r.rows.filter((x) => x.group === g).map((x) => x.apply);

// ── Fuzzy matcher ────────────────────────────────────────────────────────────

describe("fuzzy matcher", () => {
  it("matches subsequences, prefers word starts and runs", () => {
    expect(fuzzyScore("cor", "corrigan2024segmentlevel")).not.toBeNull();
    expect(fuzzyScore("xyz", "corrigan2024segmentlevel")).toBeNull();
    expect(fuzzyScore("cor", "corrigan2024segmentlevel")!).toBeGreaterThan(fuzzyScore("cor", "cold storage")!);
    expect(fuzzyScore("cr", "corrigan2024segmentlevel")!).toBeLessThan(fuzzyScore("cor", "corrigan2024segmentlevel")!);
    expect(fuzzyMatch("cor", "corrigan2024segmentlevel")?.cls).toBe(1);
    expect(fuzzyMatch("dp", "Dense Passage")?.cls).toBe(3);
    expect(fuzzyMatch("dnps", "Dense Passage")?.cls).toBe(3);
  });

  it("keeps only the best quality class, ranks by score, then tie-break", () => {
    const items = ["Dense Passage", "corrigan", "basalt", "corado"];
    expect(rankMatches(items, "cor", (s) => ({ primary: [s] }))).toEqual(["corrigan", "corado"]);
    expect(rankMatches(items, "", (s) => ({ primary: [s] }))).toEqual(items);
  });
});

// ── Provider ─────────────────────────────────────────────────────────────────

describe("grouped @ provider", () => {
  it("formats author-first title lines", () => {
    expect(authorLine(ENTRIES[2]!)).toBe("Corrigan, Vogel, Costa, et al. · 2024");
    expect(authorLine(ENTRIES[3]!)).toBe("Corrigan, Okafor, Duarte, Wagner · 2023");
    expect(authorLine({ authors: [], year: null })).toBe("Unknown author");
  });

  it("only triggers on @ after a space, bracket or line start", () => {
    expect(citeQuery("Tessera @cor")).toBe("cor");
    expect(citeQuery("@")).toBe("");
    expect(citeQuery("see (@ch:ret")).toBe("ch:ret");
    expect(citeQuery("mail me@host")).toBeNull();
    expect(citeQuery("no at sign")).toBeNull();
  });

  it("pairs heading labels with headings per page", () => {
    const labels = headingLabels(INFO);
    expect(labels).toEqual([
      "ch:introduction",
      "sec:motivation",
      "sec:contributions",
      "ch:background",
      null, // Language models has no label
      "sec:dense-retrieval",
      "ch:retrieval",
      "sec:granularity",
      null,
      "ch:evaluation",
    ]);
    // Same page, fewer labels than headings: the label name decides.
    expect(
      headingLabels({
        headings: [h(2, "Alpha", "1.1", 3, "a.typ"), h(2, "Dense retrieval", "1.2", 3, "a.typ")],
        labels: [{ name: "sec:dense-retrieval", kind: "heading", page: 3 }],
      }),
    ).toEqual([null, "sec:dense-retrieval"]);
  });

  it("maps targets to groups; only labelled targets", () => {
    const t = documentTargets(INFO);
    expect([...t.keys()]).toEqual(["Chapters", "Sections", "Figures", "Tables", "Listings", "Equations"]);
    expect(t.get("Figures")!.map((x) => x.row.apply)).toEqual(["@fig:pipeline"]);
    expect(t.get("Tables")![0]!.row).toMatchObject({
      title: "Retrieval granularity by model",
      prefix: "Table 3.1",
      subtitle: "@tab:granularity",
      thumb: { kind: "icon", name: "ref-table" },
    });
    expect(t.get("Sections")![0]!.row).toMatchObject({ prefix: "1.1", title: "Motivation", apply: "@sec:motivation" });
    expect(t.get("Listings")![0]!.row.prefix).toBe("Listing 1");
  });

  it("orders groups References, Chapters, Sections, Figures, Tables, Equations, Listings", () => {
    const r = respond("e");
    expect(r.groups!.map((g) => g.label)).toEqual([
      "References",
      "Chapters",
      "Sections",
      "Figures",
      "Tables",
      "Equations",
      "Listings",
    ]);
    // Rows are contiguous per group, in group order.
    const order = r.rows.map((x) => x.group);
    expect(order).toEqual([...order].sort((a, b) => r.groups!.findIndex((g) => g.label === a) - r.groups!.findIndex((g) => g.label === b)));
    expect(r.from).toBe(98);
  });

  it("`@cor` narrows References to the two Corrigan references", () => {
    const r = respond("cor");
    expect(groupRows(r, "References")).toEqual(["@corrigan2024segmentlevel", "@hollister2023tutorial"]);
    const first = r.rows[0]!;
    expect(first).toMatchObject({
      title: "Corrigan, Vogel, Costa, et al. · 2024",
      detail: "Segment-Level Checking for Grounded Answer Generation",
      subtitle: "@corrigan2024segmentlevel",
      thumb: { kind: "paper" },
      apply: "@corrigan2024segmentlevel",
    });
    // Footer "References · 2 of 8": total counts every entry of the group.
    expect(r.groups![0]).toEqual({ label: "References", total: ENTRIES.length });
  });

  it("hides empty groups and ranks rows by quality", () => {
    const r = respond("tab:gran");
    expect(r.groups!.map((g) => g.label)).toEqual(["Tables"]);
    expect(groupRows(r, "Tables")).toEqual(["@tab:granularity"]);
    const sec = respond("granul");
    expect(groupRows(sec, "Sections")).toEqual(["@sec:granularity"]);
    const ab = respond("abern");
    expect(groupRows(ab, "References")).toEqual(["@abernathy2020selecting"]);
    expect(groupedResponse({ offset: 4, path: CH3 }, "zzz", ENTRIES, INFO)).toBeNull();
  });

  it("prefers targets near the open chapter on equal matches", () => {
    const r = respond("ch");
    // All chapter labels start with "ch"; chapter 3 (open) first, then by distance.
    expect(groupRows(r, "Chapters")[0]).toBe("@ch:retrieval");
  });

  it("`@` alone: the first five references and the chapters", () => {
    const r = respond("");
    expect(r.groups!.map((g) => g.label)).toEqual(["References", "Chapters"]);
    expect(groupRows(r, "References")).toEqual(ENTRIES.slice(0, 5).map((e) => `@${e.key}`));
    expect(groupRows(r, "Chapters")).toEqual(["@ch:introduction", "@ch:background", "@ch:retrieval", "@ch:evaluation"]);
  });

  it("works without a compiled document and caches per project / compile rev", async () => {
    let rev = 1;
    let bibChanged: (pid: string) => void = () => {};
    const deps: RefsDeps = {
      bibEntries: vi.fn(async () => ENTRIES),
      documentInfo: vi.fn(async () => INFO),
      compileRev: () => rev,
      onBibChanged: (cb) => (bibChanged = cb),
    };
    const p = createRefsProvider(deps);
    expect(p.priority).toBe(5);
    expect(p.trigger!.test("x @cor")).toBe(true);
    await p.complete(request("x @cor"));
    await p.complete(request("x @corrigan"));
    expect(deps.bibEntries).toHaveBeenCalledTimes(1);
    expect(deps.documentInfo).toHaveBeenCalledTimes(1);
    rev = 2;
    await p.complete(request("x @a"));
    expect(deps.documentInfo).toHaveBeenCalledTimes(2);
    bibChanged("p");
    await p.complete(request("x @a"));
    expect(deps.bibEntries).toHaveBeenCalledTimes(2);
    const noDoc = createRefsProvider({ ...deps, documentInfo: async () => null });
    const r = await noDoc.complete(request("x @"));
    expect(r?.groups?.map((g) => g.label)).toEqual(["References"]);
    expect(await p.complete(request("no cite"))).toBeNull();
  });
});

// ── Merging grouped answers ──────────────────────────────────────────────────

const refsAnswer = (): CompletionResponse => respond("cor");

const libraryProvider = (rows: { title: string; apply: string }[]): CompletionProvider => ({
  id: "library",
  priority: 10,
  trigger: /@[\w:-]*$/,
  hints: "↩ cite · ⌥↩ with page · ⌘↩ quote",
  complete: async () => ({
    from: 98,
    groups: [{ label: "From your Library", total: 128 }],
    rows: rows.map((r) => ({ ...r, group: "From your Library", thumb: { kind: "paper", highlighted: true } })),
  }),
});

const fixed = (id: string, priority: number, r: CompletionResponse | null, trigger?: RegExp): CompletionProvider => ({
  id,
  priority,
  trigger,
  complete: async () => r,
});

describe("multi-provider merge", () => {
  it("library groups land above References; duplicates by apply are dropped; typst-ide is hidden", async () => {
    const lib = libraryProvider([
      { title: "Tessera", apply: "@corrigan2024segmentlevel" },
      { title: "Compass", apply: "@dagnino2023fewshot" },
    ]);
    const refs = fixed("refs", 5, refsAnswer(), /@[\w:.-]*$/);
    const ide = fixed("typst-ide", 0, { from: 99, rows: [{ title: "corrigan2024segmentlevel", apply: "corrigan2024segmentlevel" }] });
    const r = await resolveCompletion([ide, refs, lib], request("x @cor"));
    expect(r!.provider.id).toBe("library");
    expect(r!.groups!.map((g) => g.label)).toEqual(["From your Library", "References", "Chapters", "Sections"]);
    expect(r!.rows.slice(0, 3).map((x) => x.apply)).toEqual(["@corrigan2024segmentlevel", "@dagnino2023fewshot", "@hollister2023tutorial"]);
    expect(r!.items.map((x) => x.provider.id)).not.toContain("typst-ide");
    expect(r!.items[2]!.provider.id).toBe("refs");
  });

  it("the grouped provider alone still hides typst-ide's @ labels", async () => {
    const refs = fixed("refs", 5, refsAnswer());
    const ide = fixed("typst-ide", 0, { from: 99, rows: [{ title: "ch:retrieval", apply: "ch:retrieval" }] });
    const r = await resolveCompletion([ide, refs], request("x @cor"));
    expect(r!.rows.every((x) => x.group)).toBe(true);
    // Without a grouped answer typst-ide answers as before.
    const r2 = await resolveCompletion([ide, fixed("refs", 5, null)], request("x @zzz"));
    expect(r2!.provider.id).toBe("typst-ide");
  });

  it("merges same-label groups and sums totals", () => {
    const a: CompletionResponse = {
      from: 0,
      groups: [{ label: "References", total: 2 }],
      rows: [{ title: "A", apply: "@a", group: "References" }],
    };
    const b: CompletionResponse = {
      from: 0,
      groups: [
        { label: "Chapters", total: 1 },
        { label: "References", total: 3 },
      ],
      rows: [
        { title: "C", apply: "@c", group: "Chapters" },
        { title: "A", apply: "@a", group: "References" },
        { title: "B", apply: "@b", group: "References" },
      ],
    };
    const r = mergeGrouped([
      { provider: fixed("x", 10, a), response: a },
      { provider: fixed("y", 5, b), response: b },
    ]);
    expect(r.groups).toEqual([
      { label: "References", total: 5 },
      { label: "Chapters", total: 1 },
    ]);
    expect(r.rows.map((x) => x.apply)).toEqual(["@a", "@b", "@c"]);
  });
});

// ── CodeMirror popover ───────────────────────────────────────────────────────

describe("grouped popover", () => {
  const ctx: EditorContext = { projectId: "p", path: () => CH3, view: () => undefined, rev: () => 1 };

  async function open(doc: string) {
    const { registerCompletionProvider } = await import("../../seams");
    const off = registerCompletionProvider(fixed("refs-test", 5, { ...refsAnswer(), from: doc.length - 4 }, /@[\w]*$/));
    const view = new EditorView({
      state: EditorState.create({ doc, selection: { anchor: doc.length }, extensions: completionExtension(ctx) }),
      parent: document.body,
    });
    startCompletion(view);
    for (let i = 0; i < 50 && completionStatus(view.state) !== "active"; i++)
      await new Promise((r) => setTimeout(r, 20));
    // CM ignores selection commands during `interactionDelay` (75 ms) after opening.
    await new Promise((r) => setTimeout(r, 100));
    return {
      view,
      done: () => {
        view.destroy();
        off();
      },
    };
  }

  it("draws group headers that are not options and skipped by ↑↓", async () => {
    const { view, done } = await open("x @cor");
    const headers = [...view.dom.querySelectorAll(".tw-c-group")].map((e) => e.textContent);
    expect(headers).toEqual(["References", "Chapters", "Sections"]);
    expect(view.dom.querySelector(".tw-complete-grouped")).not.toBeNull();
    const options = view.dom.querySelectorAll("li[role=option]");
    expect(options.length).toBe(currentCompletions(view.state).length);
    expect(view.dom.querySelectorAll(".tw-c-group[role=option]").length).toBe(0);
    // ↓ from the last reference lands on the first chapter (the header is skipped).
    expect((selectedCompletion(view.state) as TwCompletion).row.apply).toBe("@corrigan2024segmentlevel");
    moveCompletionSelection(true)(view);
    moveCompletionSelection(true)(view);
    expect((selectedCompletion(view.state) as TwCompletion).row.group).toBe("Chapters");
    done();
  });

  it("footer shows the active row's group count and key hints", async () => {
    const { view, done } = await open("x @cor");
    syncFooter(view);
    const footer = () => view.dom.querySelector(".tw-c-footer")!;
    expect(footer().querySelector(".tw-c-source")!.textContent).toBe(`References · 2 of ${ENTRIES.length}`);
    moveCompletionSelection(true)(view);
    moveCompletionSelection(true)(view);
    syncFooter(view);
    expect(footer().querySelector(".tw-c-source")!.textContent).toBe("Chapters · 2 of 4");
    done();
  });

  it("renders reference cards and one-line label rows; ↩ inserts @key", async () => {
    const { view, done } = await open("x @cor");
    const first = view.dom.querySelector("li.tw-c-grouped")!;
    expect(first.querySelector(".tw-c-title")!.textContent).toBe("Corrigan, Vogel, Costa, et al. · 2024");
    expect(first.querySelector(".tw-c-detail")!.textContent).toMatch(/^Segment-Level/);
    expect(first.querySelector(".tw-c-subtitle")!.textContent).toBe("@corrigan2024segmentlevel");
    const line = view.dom.querySelector("li.tw-c-line")!;
    expect(line.querySelector(".tw-c-prefix")!.textContent).toBe("1");
    expect(line.querySelector(".tw-c-line-label")!.textContent).toBe("@ch:introduction");
    const { acceptCompletion } = await import("@codemirror/autocomplete");
    acceptCompletion(view);
    expect(view.state.doc.toString()).toBe("x @corrigan2024segmentlevel");
    done();
  });
});
