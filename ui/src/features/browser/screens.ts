/**
 * Deep links for Issue 14 boards 21C–21G and every side state (`--screen`).
 * Browser state is seeded by `tw-demo::states_browser` under the demo root; these
 * links only open the screens and set the UI-only bits (open menu, notice, sheet).
 */
import { call, commands, type LookupResult } from "~/ipc/client";
import { settings } from "~/shell/slots";
import { router } from "~/shell/router";
import { frame, registerScreen, type ScreenContext } from "~/shell/screens";
import { setProjectNav } from "~/shell/projectNav";
import { DEMO_ACCOUNT, DEMO_MATCH } from "~/features/onboarding/screens";
import { setFlowForTests } from "~/features/onboarding/deviceFlow";
import { resetInstallForTests } from "~/features/onboarding/install";
import { setWaitForTests } from "~/features/onboarding/repoAccess";
import { DEMO_ZOTERO, setFixtureZoteroScan } from "~/features/onboarding/steps/BringYourPapers";
import { initOnboarding, setFixture, setFixtureFocus, setOnboarding } from "~/features/onboarding/state";
import { openAddPaper } from "~/features/library/requests";
import { screenState } from "~/features/library/LibraryView";
import { openSheet, requestRowMenu, setDisconnectedNotice } from "./store";

const project = (ctx: ScreenContext) => ctx.mainProject?.id ?? "demo";
const library = (ctx: ScreenContext) => ({ kind: "project" as const, projectId: project(ctx), view: "library" as const });

function seedNav() {
  setProjectNav({
    counts: { library: 128, reading: 3, notes: 46, manuscript: ".typ", citations: 64, history: "v24" },
    collections: [
      { id: "retrieval", label: "Retrieval", count: 34, color: "var(--c-accent)" },
      { id: "evaluation", label: "Evaluation", count: 21, color: "var(--c-accent-tint-1)" },
      { id: "related", label: "Related Work", count: 52, color: "var(--c-accent-tint-2)" },
      { id: "to-read", label: "To Read", count: 17, color: null },
    ],
  });
}

/** 21C: open Settings › Citations & library at the browser section. */
function openBrowserSettings(extra?: () => void) {
  seedNav();
  extra?.();
  settings.open("library");
}

function screen21C(code: string, description: string, extra?: () => void) {
  registerScreen(code, {
    description,
    route: (ctx) => library(ctx),
    setup: () => openBrowserSettings(extra),
  });
}

screen21C("21C", "Settings › Citations & library: Save papers from your browser (none connected)");
screen21C("21C.waiting", "Browser row: setup started, waiting for Chrome", () => {});
screen21C("21C.connected", "Browser row: Chrome connected, last used today");
screen21C("21C.menu", "Browser row: menu open (Set up again…, Disconnect)", () => requestRowMenu("chrome"));
screen21C("21C.disconnected", "Browser row: after Disconnect (quiet removal line)", () =>
  setDisconnectedNotice("chrome"),
);
screen21C("21C.silent", "Browser row: no sign of life from Chrome", () => {});
screen21C("21C.none", "Browser section: no supported browser installed");
screen21C("21C.disk", "Browser section: app runs from the disk image, buttons off");

function sheetScreen(
  code: string,
  description: string,
  browser: "chrome" | "edge" | "search",
  opts: { waitHelp?: boolean } = {},
) {
  registerScreen(code, {
    description,
    route: (ctx) => library(ctx),
    setup: async () => {
      openBrowserSettings();
      await frame();
      openSheet(browser, null, opts);
      await frame();
    },
  });
}

sheetScreen("21D", "Set up Chrome: three steps, waiting (chrome://extensions)", "chrome");
sheetScreen("21D.connected", "Set up Chrome: Chrome is connected", "chrome");
sheetScreen("21D.edge", "Set up Edge: its own pictures (edge://extensions, Developer mode left)", "edge");
sheetScreen("21D.waiting", "Set up Chrome: still waiting after a minute (help list)", "chrome", { waitHelp: true });
sheetScreen("21E", "Set up Search: three steps (Load Unpacked, choose folder)", "search");

function seedOnboarding(ctx: ScreenContext) {
  setFixture(true);
  resetInstallForTests();
  setFlowForTests({ phase: "idle" });
  setWaitForTests({ phase: "idle" });
  setFixtureFocus(null);
  initOnboarding(ctx.bootstrap, true);
  setOnboarding({
    profile: {
      name: "Lena Hoffmann",
      university: "University of Münster",
      field: "Computer Science",
      degree: "master",
      writing_language: "english",
    },
    match: DEMO_MATCH,
    engine: "typst",
    backupChoice: "github",
    decidedLater: false,
    account: DEMO_ACCOUNT,
    pendingRepo: null,
    browser: null,
    browserOpened: { create: false, access: false },
    library: null,
  });
  setOnboarding("repo", { name: "masters-thesis", isPrivate: true, autoBackup: true });
  setFixtureZoteroScan(DEMO_ZOTERO);
}

registerScreen("21F", {
  description: "Onboarding — Bring your papers: browser card connected",
  route: (ctx) => {
    seedOnboarding(ctx);
    return { kind: "onboarding", step: "import-library" };
  },
});

registerScreen("21F.off", {
  description: "Onboarding — Bring your papers: browser card not connected",
  route: (ctx) => {
    seedOnboarding(ctx);
    return { kind: "onboarding", step: "import-library" };
  },
});

// 21G: the empty library link.
registerScreen("21G", {
  description: "Library — empty library with the “Save from your browser” link",
  route: library,
  setup: async (ctx) => {
    for (const p of ctx.projects.filter((x) => x.engine === "typst" && !x.archived)) {
      const r = await call(
        commands.libraryList(p.id, { filter: "all", collection: null, sort: "added", reverse: false, search: null, scopes: [] }),
      );
      if (r.ok && r.data.total === 0) {
        router.reset({ kind: "project", projectId: p.id, view: "library" });
        return;
      }
    }
  },
});

const TOOLFORMER_LOOKUP: LookupResult = {
  query: "https://arxiv.org/abs/2302.04761",
  status: "found",
  candidate: {
    source: "arxiv",
    title: "Toolformer: Language Models Can Teach Themselves to Use Tools",
    authors_short: "Schick, Dwivedi-Yu, Dessì, Raileanu, et al.",
    venue: "NeurIPS",
    year: 2023,
    citekey: "schick2023toolformer",
    pdf: { open_access: true, pages: 26 },
    thumb_url: null,
    bibtex_ready: true,
  },
};

// 21G: the Add Paper sheet's footer link.
registerScreen("21G.add", {
  description: "Library — Add Paper sheet with the “Save from your browser” footer link",
  route: library,
  setup: async (ctx) => {
    screenState.init = { select: "aswani2017attention", sort: { col: "year", dir: "desc" } };
    await frame();
    openAddPaper({
      projectId: project(ctx),
      query: TOOLFORMER_LOOKUP.query,
      collection: "retrieval",
      result: TOOLFORMER_LOOKUP,
    });
  },
});
