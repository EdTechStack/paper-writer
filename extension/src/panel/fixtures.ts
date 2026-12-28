/**
 * Every panel state of board 21B, built from `PanelState` alone.
 * `extension/dev/states.html` and the panel tests both read this file.
 */
import type { FoundPaper, PanelState } from "../model";
import type { ItemState, PanelProject, Part } from "../protocol";

export interface PanelFixture {
  id: string;
  caption: string;
  state: PanelState;
  /** Dev gallery only: show the dragged-file overlay. */
  dragOverlay?: boolean;
  /** Dev gallery only: open the project menu. */
  openMenu?: boolean;
  /** Dev gallery only: move the highlight to the second item, as in the board. */
  menuSecond?: boolean;
  /** Panel width in the gallery. */
  width?: number;
}

export const PROJECTS: PanelProject[] = [
  { id: "p-adaptive", title: "Adaptive Retrieval" },
  { id: "p-thesis", title: "Master’s Thesis: Retrieval-Augmented Language Models" },
];

export const MENU_PROJECTS: PanelProject[] = [
  "Adaptive Retrieval",
  "Master’s Thesis: Retrieval-Augmented Language Models",
  "Seminar paper · Information Retrieval",
  "Attention mechanisms, a short history",
  "Nachweisbarkeit von Halluzinationen in Sprachmodellen",
  "Research proposal 2027",
  "Workshop paper (ECIR) with Jonas and Priya",
  "Reading notes",
].map((title, index) => ({ id: `p${index + 1}`, title }));

export const TITLE = "Attention Is All You Need";
export const META = "Vaswani, Shazeer, Parmar, et al. · 2017";

const ARXIV_AUTHORS = [
  "Vaswani, Ashish",
  "Shazeer, Noam",
  "Parmar, Niki",
  "Uszkoreit, Jakob",
  "Jones, Llion",
  "Gomez, Aidan N.",
  "Kaiser, Łukasz",
  "Polosukhin, Illia",
];

export function foundPaper(overrides: Partial<FoundPaper> = {}): FoundPaper {
  return {
    title: TITLE,
    authors: ARXIV_AUTHORS,
    year: 2017,
    hasEntry: true,
    pdf: "linked",
    joined: false,
    ...overrides,
  };
}

export function item(overrides: Partial<ItemState> = {}): ItemState {
  return {
    item: "01J0PANELSTATE0000000000000",
    phase: "done",
    outcome: "added",
    project: PROJECTS[0] ?? null,
    citekey: "@vaswani2017attention",
    title: TITLE,
    authors_short: "Vaswani, Shazeer, Parmar, et al.",
    year: 2017,
    entry: "ok",
    pdf: "ok",
    message: null,
    ...overrides,
  };
}

export function state(overrides: Partial<PanelState> = {}): PanelState {
  return {
    app: "running",
    view: { kind: "found", paper: foundPaper() },
    projects: PROJECTS,
    project: "p-adaptive",
    fieldError: null,
    ...overrides,
  };
}

const LIU = {
  title: "Lost in the Middle: How Language Models Use Long Contexts",
  authors: ["Liu, Nelson F.", "Lin, Kevin", "Hewitt, John", "Bevilacqua, Michele"],
  year: 2024,
  hasEntry: true,
  pdf: "linked" as const,
  joined: false,
};

function liuItem(overrides: Partial<ItemState> = {}): ItemState {
  return item({
    citekey: "@liu2024lost",
    title: LIU.title,
    authors_short: "Liu, Lin, Hewitt, et al.",
    year: 2024,
    ...overrides,
  });
}

const savedFound = state({
  view: { kind: "saved", paper: foundPaper(), item: item() },
});

const longTitle =
  "Observation of a new particle in the search for the Standard Model Higgs boson with the ATLAS detector at the LHC, including a combined analysis of the 7 TeV and 8 TeV data";
const longItem = item({
  title: longTitle,
  authors_short: "Aad, Abajyan, Abbott, et al. (30 authors)",
  year: 2012,
  citekey: "@aad2012observationnewparticle",
  project: PROJECTS[1] ?? null,
});
const longFound = foundPaper({
  title: longTitle,
  authors: Array.from(
    { length: 30 },
    (_, index) => `Aad${index + 1}, Georges`,
  ),
  year: 2012,
});

export const PANEL_FIXTURES: PanelFixture[] = [
  {
    id: "found",
    caption: "Found, not saved yet",
    state: state(),
  },
  {
    id: "saving",
    caption: "Saving · PDF still loading",
    state: state({
      view: {
        kind: "saving",
        paper: foundPaper(),
        item: item({ phase: "working", pdf: "pending", outcome: null }),
        pdf_progress: { done: 1_200_000, total: 2_100_000 },
      },
    }),
  },
  {
    id: "pdf-missing",
    caption: "PDF missing",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(LIU),
        item: liuItem({ pdf: "missing" }),
      },
    }),
  },
  {
    id: "pdf-open-joined",
    caption: "PDF open in this tab, added",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper({ ...LIU, pdf: "open", joined: true }),
        item: liuItem({ outcome: "pdf-added" }),
      },
    }),
  },
  {
    id: "entry-missing",
    caption: "BibTeX missing",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper({
          title: "1-s2.0-S0306457324001238-main.pdf",
          authors: [],
          year: null,
          hasEntry: false,
          pdf: "open",
          joined: false,
        }),
        item: item({
          citekey: null,
          title: "1-s2.0-S0306457324001238-main.pdf",
          authors_short: null,
          year: null,
          entry: "missing",
          pdf: "ok",
        }),
      },
    }),
  },
  {
    id: "drag-over",
    caption: "File dragged over the panel",
    dragOverlay: true,
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper({ pdf: "none" }),
        item: item({ pdf: "missing" }),
      },
    }),
  },
  {
    id: "none",
    caption: "No paper on this page",
    state: state({ view: { kind: "none" } }),
  },
  {
    id: "already-pdf-added",
    caption: "Already in library · PDF added",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ outcome: "pdf-added" }),
      },
    }),
  },
  {
    id: "already",
    caption: "Already in library",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ outcome: "already-there" }),
      },
    }),
  },
  {
    id: "waiting",
    caption: "App closed",
    state: state({
      app: "closed",
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ phase: "waiting", pdf: "missing" }),
      },
    }),
  },
  {
    id: "app-not-found",
    caption: "App not found",
    state: state({
      app: "not-found",
      view: {
        kind: "failed",
        paper: foundPaper(),
        message: "Open Paper Writer once, then try again.",
      },
    }),
  },
  {
    id: "loading",
    caption: "Page still loading",
    state: state({ view: { kind: "loading" } }),
  },
  {
    id: "failed",
    caption: "Couldn’t save",
    state: state({
      view: {
        kind: "failed",
        paper: foundPaper(),
        message: "The connection stopped halfway. Nothing was added.",
      },
    }),
  },
  {
    id: "undone",
    caption: "Undone",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ outcome: "undone" }),
      },
    }),
  },
  {
    id: "no-project",
    caption: "No project yet",
    state: state({ projects: [], project: null }),
  },
  {
    id: "wrong-version",
    caption: "Browser restart needed",
    state: state({
      app: "wrong-version",
      view: { kind: "loading" },
    }),
  },
  {
    id: "menu-open",
    caption: "Project menu open",
    openMenu: true,
    menuSecond: true,
    state: state({
      projects: MENU_PROJECTS,
      project: "p1",
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ project: MENU_PROJECTS[0] ?? null }),
      },
    }),
  },
  {
    id: "long-title",
    caption: "Very long title, 30 authors",
    state: state({
      project: "p-thesis",
      view: {
        kind: "saved",
        paper: longFound,
        item: longItem,
      },
    }),
  },
  {
    id: "narrow-320",
    caption: "Narrowest · 320",
    width: 320,
    state: savedFound,
  },
  {
    id: "wide-480",
    caption: "Wide · 480",
    width: 480,
    state: savedFound,
  },
  {
    id: "saved-check-details",
    caption: "Saved · check details",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper({ pdf: "linked" }),
        item: item({ message: "Check details" }),
      },
    }),
  },
  {
    id: "already-message",
    caption: "Already in library · message",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({
          outcome: "already-there",
          message: "You already worked with this paper. Delete it in Paper Writer.",
        }),
      },
    }),
  },
  {
    id: "saved-both-projects",
    caption: "Saved · message",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ message: "This paper is in both projects now." }),
      },
    }),
  },
  {
    id: "pdf-different",
    caption: "PDF belongs to a different paper",
    state: state({
      view: {
        kind: "saved",
        paper: foundPaper({ pdf: "dropped" }),
        item: item({ message: "This PDF belongs to a different paper" }),
      },
    }),
  },
  {
    id: "field-error",
    caption: "Field error",
    state: state({ fieldError: "This is not a PDF." }),
  },
  {
    id: "saving-no-total",
    caption: "Saving · PDF size unknown",
    state: state({
      view: {
        kind: "saving",
        paper: foundPaper(),
        item: item({ phase: "working", pdf: "pending", outcome: null }),
        pdf_progress: { done: 1_200_000, total: null },
      },
    }),
  },
  {
    id: "saving-spinner",
    caption: "Saving · spinner only",
    state: state({
      view: {
        kind: "saving",
        paper: foundPaper(),
        item: item({ phase: "working", pdf: "pending", outcome: null }),
        pdf_progress: null,
      },
    }),
  },
  {
    id: "undone-waiting",
    caption: "Undone · app closed",
    state: state({
      app: "closed",
      view: {
        kind: "saved",
        paper: foundPaper(),
        item: item({ phase: "waiting", outcome: "undone" }),
      },
    }),
  },
];

export function fixture(id: string): PanelFixture {
  const found = PANEL_FIXTURES.find((entry) => entry.id === id);
  if (!found) throw new Error(`Unknown panel fixture: ${id}`);
  return found;
}

/** Helper for tests: a saved view with just the parts changed. */
export function savedState(
  parts: { entry?: Part; pdf?: Part; outcome?: ItemState["outcome"]; phase?: ItemState["phase"] },
  overrides: Partial<PanelState> = {},
): PanelState {
  return state({
    view: {
      kind: "saved",
      paper: foundPaper(),
      item: item({
        entry: parts.entry ?? "ok",
        pdf: parts.pdf ?? "ok",
        outcome: parts.outcome ?? "added",
        phase: parts.phase ?? "done",
      }),
    },
    ...overrides,
  });
}
