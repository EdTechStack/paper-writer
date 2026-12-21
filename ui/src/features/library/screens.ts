/**
 * Deep links of the Library artboards: 01A, 01B, 01C, 01E, 01F, 01H, 01I, 00G, 01K.
 * Lookup (01C) and Zotero scan (01F) use fixtures of the design state, so the
 * screens don't depend on the network or a local Zotero install.
 */
import { call, commands, type ImportScan, type LookupResult } from "~/ipc/client";
import { router } from "~/shell/router";
import { frame, registerScreen, type ScreenContext } from "~/shell/screens";
import { screenState } from "./LibraryView";
import { openAddPaper, openZoteroImport } from "./requests";
import { setDownloadingRows, setPendingForScreens, showAsNewForScreens } from "./store";

const project = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";
const library = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: project(ctx), view: "library" as const });

registerScreen("01A", {
  description: "Library: table sorted by year, RAG selected, inspector",
  route: (ctx) => {
    screenState.init = { select: "abernathy2020selecting", sort: { col: "year", dir: "desc" } };
    return library(ctx);
  },
});

registerScreen("01K", {
  description: "Library with the filter & sort menu open (board C8)",
  route: (ctx) => {
    screenState.init = { select: "abernathy2020selecting", sort: { col: "year", dir: "desc" } };
    screenState.filterMenu = true;
    return library(ctx);
  },
});

registerScreen("01J", {
  description: "Library: PDFs not on this Mac, one row downloading, toolbar “Download missing PDFs (12)”",
  route: (ctx) => {
    screenState.init = { select: "abernathy2020selecting", sort: { col: "year", dir: "desc" } };
    setDownloadingRows(project(ctx), ["bellweather2020hidden"], true);
    return library(ctx);
  },
});

registerScreen("01I", {
  description: "Library Select mode: two papers checked, batch bar",
  route: (ctx) => {
    screenState.init = { select: "abernathy2020selecting", check: ["corrigan2024segmentlevel"], sort: { col: "year", dir: "desc" } };
    return library(ctx);
  },
});

registerScreen("01B", {
  description: "Library while dropping 3 PDFs: overlay, a fetching row, a just-added row",
  route: (ctx) => {
    const id = project(ctx);
    screenState.dropCount = 3;
    // The seed already has Gadget: show it as the paper that was just added.
    showAsNewForScreens(id, ["dunsmore2023external"]);
    screenState.init = { select: "dunsmore2023external", sort: null };
    setPendingForScreens(id, [
      { id: "screen-1", batch_id: "screen", label: "9912.11644v2.pdf", state: "fetching", message: null, citekey: null },
    ]);
    return library(ctx);
  },
});

const TOOLWRIGHT_LOOKUP: LookupResult = {
  query: "https://arxiv.org/abs/9912.11370",
  status: "found",
  candidate: {
    source: "arxiv",
    title: "External Interfaces Learned from Self-Labelled Text",
    authors_short: "Dunsmore, Selwyn, Ulverston, Yardley, et al.",
    venue: "NeurIPS",
    year: 2023,
    citekey: "dunsmore2023external",
    pdf: { open_access: true, pages: 26 },
    thumb_url: null,
    bibtex_ready: true,
  },
};

registerScreen("01C", {
  description: "Add Paper sheet: arXiv link found, PDF open access, Retrieval, To Read",
  route: library,
  setup: async (ctx) => {
    await frame();
    openAddPaper({ projectId: project(ctx), query: TOOLWRIGHT_LOOKUP.query, collection: "retrieval", result: TOOLWRIGHT_LOOKUP });
  },
});

registerScreen("01E", {
  description: "Library search “retrieval” in Title + Highlights",
  route: (ctx) => {
    screenState.init = { search: "retrieval", scopes: ["title", "highlights"], select: "abernathy2020selecting", sort: null };
    screenState.focusSearch = true;
    return library(ctx);
  },
});

/** 214 items, 6 collections; the first five select 202 items (the union of their item indices). */
function zoteroFixture(): ImportScan {
  const range = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
  const col = (id: string, name: string, ids: number[]) => ({ id, name, count: ids.length, items: ids });
  return {
    source: { kind: "zotero", path: null },
    display_path: "~/Zotero/zotero.sqlite",
    items: 214,
    pdfs: 197,
    better_bibtex: true,
    annotations: 1240,
    collections: [
      col("z1", "Thesis — RAG", range(1, 96)),
      col("z2", "Dense Retrieval", range(97, 144)),
      col("z3", "Evaluation", range(145, 181)),
      col("z4", "Long Context", [1, ...range(182, 202)]),
      col("z5", "Seminar: Information Retrieval", range(1, 41)),
      col("z6", "Teaching (TA 2023)", range(203, 214)),
    ],
  };
}

registerScreen("01F", {
  description: "Import from Zotero sheet (5 of 6 collections selected)",
  route: library,
  setup: async (ctx) => {
    await frame();
    const scan = zoteroFixture();
    // "Teaching (TA 2023)" unchecked like the design.
    openZoteroImport(project(ctx), scan, ["z6"]);
  },
});

registerScreen("01H", {
  description: "Empty library (first Typst project without papers)",
  route: library,
  setup: async (ctx) => {
    for (const p of ctx.projects.filter((x) => x.engine === "typst" && !x.archived)) {
      const r = await call(commands.libraryList(p.id, { filter: "all", collection: null, sort: "added", reverse: false, search: null, scopes: [] }));
      if (r.ok && r.data.total === 0) {
        router.reset({ kind: "project", projectId: p.id, view: "library" });
        return;
      }
    }
  },
});

registerScreen("00G", {
  description: "All Papers (home) sorted by year, RAG selected",
  route: () => {
    screenState.init = { select: "abernathy2020selecting", sort: { col: "year", dir: "desc" } };
    return { kind: "home", filter: "all-papers" } as const;
  },
});

/** 01S: the adding-papers inline row states (fetching, Crossref down, offline, no match, duplicate). */
registerScreen("01S-rows", {
  description: "States: adding-paper rows — fetching, couldn’t reach Crossref, offline, no match, already in Library",
  route: (ctx) => {
    const id = project(ctx);
    setPendingForScreens(id, [
      { id: "s1", batch_id: "s", label: "10.5555/2023.9250", state: "fetching", message: null, citekey: null },
      { id: "s2", batch_id: "s", label: "arXiv:2402.01817", state: "failed", message: "Couldn’t reach Crossref", citekey: null },
      { id: "s3", batch_id: "s", label: "10.1145/3580305.3599519", state: "offline", message: null, citekey: null },
      { id: "s4", batch_id: "s", label: "scan-seminar-notes.pdf", state: "failed", message: "No match", citekey: null },
      { id: "s5", batch_id: "s", label: "How Input Order Changes Evidence Use", state: "duplicate", message: null, citekey: "brattle2024input" },
    ]);
    screenState.init = { select: "brattle2024input", sort: null };
    return library(ctx);
  },
});

/** 01S: Library search with no results. */
registerScreen("01S", {
  description: "States: library — no search results",
  route: (ctx) => {
    screenState.init = { search: "sparse moe routing 2019", scopes: ["title", "highlights"], sort: null };
    return library(ctx);
  },
});

/** 01S: inspector for a paper without highlights (no PDF yet / nothing highlighted). */
registerScreen("01S-inspector", {
  description: "States: inspector — no PDF yet, no highlights",
  route: (ctx) => {
    screenState.init = { select: "elmsley2024grounded", sort: null };
    return library(ctx);
  },
});

/** 01S: Add Paper with a failed lookup (Crossref unreachable) and the offline variant. */
registerScreen("01S-add-paper", {
  description: "States: Add Paper — couldn’t reach Crossref · Retry, and offline",
  route: library,
  setup: async (ctx) => {
    await frame();
    const query = "10.5555/2024.1068";
    openAddPaper({
      projectId: project(ctx),
      query,
      result: { query, status: "offline", candidate: null },
    });
  },
});
