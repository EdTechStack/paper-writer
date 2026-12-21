/**
 * Issue 5b reduced-motion walk (A1, A3, B1, C2, C3): with *Reduce motion* on,
 * every one of these real component motions may animate opacity only — no
 * slide, scale, zoom or transform. Uses the real RouteOutlet, Library list,
 * inspector and Write pane switch.
 */
import { fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import type { LibraryPage, PaperDetail, PaperRow, WriteSession } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import {
  markZoomSource,
  motionIdle,
  setInstantMotion,
  setMotionTimeScale,
  setReducedMotionOverride,
  tapMotion,
  type Keyframes,
} from "~/design/motion";
import { registerView, router } from "~/shell/router";
import { RouteOutlet } from "~/shell/Window";
import { Toolbar } from "~/shell/Toolbar";
import { LibraryView } from "~/features/library/LibraryView";
import { resetLibraryStoreForTests } from "~/features/library/store";
import ManuscriptView from "~/features/write/ManuscriptView";
import { registerRightPane } from "~/features/write/seams";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";

// The wasm parser is tested by the syntax slice; jsdom cannot fetch it.
vi.mock("~/features/write/syntax", () => ({ typstSyntax: () => [] }));

const PID = "p1";
const CH3 = "chapters/03-retrieval.typ";
const tick = () => new Promise((r) => setTimeout(r, 0));

const seen: Keyframes[] = [];

function opacityOnly(calls: readonly Keyframes[]) {
  for (const to of calls) {
    const keys = Object.keys(to as Record<string, unknown>);
    expect(keys.filter((k) => k !== "opacity"), `animated ${keys.join(", ")} under reduced motion`).toEqual([]);
  }
}

beforeEach(() => {
  seen.length = 0;
  setInstantMotion(false);
  setMotionTimeScale(1);
  setReducedMotionOverride(true);
  tapMotion((_el, to) => seen.push(to));
  router.reset({ kind: "home", filter: "all" });
});

afterEach(() => {
  tapMotion(null);
  setReducedMotionOverride(null);
  setInstantMotion(false);
  setMotionTimeScale(1);
  clearMocks();
  resetLibraryStoreForTests();
  setWriteSessionForTests(PID, null);
});

// ── A1 / A3: route outlet ────────────────────────────────────────────────────

function LibraryButton(props: { onOpen?: () => void }) {
  return (
    <button
      onClick={(e) => {
        markZoomSource(e.currentTarget);
        props.onOpen?.();
      }}
    >
      Library view
    </button>
  );
}

describe("A1 area switch under reduced motion", () => {
  it("cross-fades the old view on top and animates opacity only", async () => {
    registerView("project:library", () => <LibraryButton />);
    registerView("project:notes", () => <button>Notes view</button>);
    router.reset({ kind: "project", projectId: PID, view: "library" });
    render(() => <RouteOutlet />);
    seen.length = 0;

    router.navigate({ kind: "project", projectId: PID, view: "notes" });
    await tick();
    await motionIdle();

    expect(screen.getByText("Notes view")).toBeInTheDocument();
    expect(seen.length).toBeGreaterThan(0);
    opacityOnly(seen);
  });
});

describe("A3 drill-in under reduced motion", () => {
  it("fades the reader in from the marked row without a zoom", async () => {
    registerView("project:library", () => (
      <LibraryButton
        onOpen={() => router.navigate({ kind: "reader", projectId: PID, citekey: "abernathy2020selecting", mode: "paper" })}
      />
    ));
    registerView("reader", () => <div>Reader view</div>);
    router.reset({ kind: "project", projectId: PID, view: "library" });
    render(() => <RouteOutlet />);
    seen.length = 0;

    fireEvent.click(screen.getByText("Library view"));
    await tick();
    await motionIdle();

    expect(screen.getByText("Reader view")).toBeInTheDocument();
    expect(seen.length).toBeGreaterThan(0);
    opacityOnly(seen);
  });
});

// ── B1: library re-sort ─────────────────────────────────────────────────────

function row(i: number): PaperRow {
  return {
    project_id: PID,
    citekey: `paper${i}`,
    title: `Paper ${i}`,
    authors_short: "Hoffmann",
    year: 2020,
    venue: "NeurIPS",
    reading: "unread",
    percent: 0,
    cited_in: [],
    highlight_count: 0,
    note_count: 0,
    added: "2026-11-14T08:00:00Z",
    thumb_url: null,
    has_pdf: true,
    attachment_status: "present",
    pdf_sha: null,
    is_new: false,
    needs_review: false,
    project_title: null,
    search_match: null,
  };
}

const PAGE: LibraryPage = {
  rows: Array.from({ length: 60 }, (_, i) => row(i)),
  total: 60,
  highlight_count: 12,
  counts: { all: 60, unread: 33, annotated: 5, cited: 2 },
  importing: 0,
  missing_pdfs: 0,
};

const DETAIL: PaperDetail = {
  row: row(0),
  authors: [],
  entry_type: "article",
  doi: null,
  arxiv: null,
  url: null,
  pages: null,
  abstract_text: null,
  collections: [],
  attachments: [],
  page_count: 19,
  highlights: [],
  reading: { state: "unread", page: 0, max_page: 0, percent: 0, last_opened: null, seconds_read: 0, queue_position: null },
  note: { headline: null, relevance: "supporting", summary: null, questions: [], edited: null },
  bibtex: "",
  fresh: false,
  pdf_sha: null,
  attachment_status: "present",
  version_changed: false,
  used_in: [],
};

function mockLibrary() {
  mockCommands({
    library_list: () => PAGE,
    library_collections: () => [],
    reading_queue: () => ({ in_progress: [], up_next: [], to_read_total: 0 }),
    citations_list: () => ({ rows: [], counts: { all: 0, cited: 0, uncited: 0, needs_fix: 0 }, library_total: 0 }),
    library_paper: () => DETAIL,
  });
}

describe("B1 re-sort under reduced motion", () => {
  it("jumps rows to their place and animates opacity only", async () => {
    mockLibrary();
    const route = { kind: "project" as const, projectId: PID, view: "library" as const };
    const { container } = render(() => <LibraryView route={route} />);
    await screen.findAllByText("Paper 0");
    seen.length = 0;

    const year = [...container.querySelectorAll<HTMLButtonElement>('[role="columnheader"] button')].find((b) =>
      b.textContent?.trim().startsWith("Year"),
    );
    expect(year).toBeTruthy();
    fireEvent.click(year!);
    await tick();
    await motionIdle();

    opacityOnly(seen);
    for (const el of container.querySelectorAll<HTMLElement>("[data-row-key]")) {
      expect(el.style.transform, `row ${el.getAttribute("data-row-key")} kept a transform`).toBe("");
    }
  });
});

// ── C2: inspector show/hide ─────────────────────────────────────────────────

type MediaListener = (e: MediaQueryListEvent) => void;

describe("C2 inspector toggle under reduced motion", () => {
  let listeners: Set<MediaListener>;
  let matches: boolean;

  beforeEach(() => {
    listeners = new Set();
    matches = false;
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query.includes("max-width") ? matches : false,
      media: query,
      onchange: null,
      addEventListener: (_type: string, fn: MediaListener) => listeners.add(fn),
      removeEventListener: (_type: string, fn: MediaListener) => listeners.delete(fn),
      addListener: (fn: MediaListener) => listeners.add(fn),
      removeListener: (fn: MediaListener) => listeners.delete(fn),
      dispatchEvent: () => false,
    }));
  });

  afterEach(() => vi.unstubAllGlobals());

  const setNarrow = (value: boolean) => {
    matches = value;
    for (const fn of listeners) fn({ matches: value } as MediaQueryListEvent);
  };

  it("fades the inspector out and back with opacity only", async () => {
    mockLibrary();
    const route = { kind: "project" as const, projectId: PID, view: "library" as const };
    render(() => <LibraryView route={route} />);
    await waitFor(() => expect(screen.getByLabelText("Paper details")).toBeInTheDocument());
    seen.length = 0;

    setNarrow(true);
    await tick();
    await motionIdle();
    opacityOnly(seen);
    expect(seen.length).toBeGreaterThan(0);

    setNarrow(false);
    await tick();
    await motionIdle();
    opacityOnly(seen);
    expect(screen.getByLabelText("Paper details")).toBeInTheDocument();
  });
});

// ── C3: Write pane switch ───────────────────────────────────────────────────

function fakeSession(): WriteSessionStore {
  const info: WriteSession = {
    project_id: PID,
    root: "/tmp/p1",
    main: "main.typ",
    files: [
      { path: "main.typ", kind: "typ", chapter: false },
      { path: CH3, kind: "typ", chapter: true },
    ],
    typst_version: "0.14.1",
    engine_installed: true,
    read_only: false,
    last_compile: null,
    ui_state: JSON.stringify({ tabs: ["main.typ", CH3], active: CH3, pane: "preview" }),
  };
  const [st] = createSignal<"idle" | "compiling">("idle");
  return {
    projectId: PID,
    info: () => info,
    error: () => null,
    compile: () => null,
    status: st,
    packages: () => [],
    diagnostics: () => [],
    reload: async () => {},
  };
}

describe("C3 pane switch under reduced motion", () => {
  beforeEach(() => {
    registerRightPane("preview", () => <button>Preview content</button>);
    registerRightPane("notes", () => <button>Notes content</button>);
    mockCommands({
      doc_open: (a) => ({
        path: a.path,
        text: a.path === CH3 ? "# Retrieval\n" : '#include "chapters/03-retrieval.typ"\n',
        rev: 1,
        dirty: false,
        conflict: false,
      }),
      doc_edit: (a) => (a.baseRev as number) + 1,
      doc_save: () => null,
      doc_close: () => null,
      outline_get: () => ({
        total_words: 10,
        parts_before: [],
        parts_after: [],
        chapters: [
          { file: CH3, title: "Retrieval", number: 2, target_words: null, words: 10, done: false, sections: [], missing: false },
        ],
      }),
      engine_document_info: () => ({
        page_count: 1,
        headings: [],
        labels: [],
        figures: [],
        cited_keys: [],
        front_matter_pages: 0,
        body_words: 0,
      }),
      write_ui_state_set: () => null,
      preview_window_is_open: () => false,
      files_open_default: () => null,
    });
    setWriteSessionForTests(PID, fakeSession());
  });

  it("cross-fades Preview → Notes and animates opacity only", async () => {
    render(() => (
      <>
        <Toolbar />
        <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
      </>
    ));
    const group = await screen.findByRole("group", { name: "Right pane" });
    seen.length = 0;

    fireEvent.click(within(group).getByRole("button", { name: "Notes" }));
    await tick();
    await motionIdle();

    expect(screen.getByText("Notes content")).toBeInTheDocument();
    expect(seen.length).toBeGreaterThan(0);
    opacityOnly(seen);
  });
});
