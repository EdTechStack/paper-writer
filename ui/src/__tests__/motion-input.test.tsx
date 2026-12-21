/**
 * Issue 5b: no change waits for an animation. During A1 (area switch) and C3
 * (Write pane switch) the new view is in the DOM and clickable in the same
 * frame; only the leaving copy is inert.
 */
import { fireEvent, render, screen, within } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import type { WriteSession } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { motionIdle, setInstantMotion, setMotionTimeScale } from "~/design/motion";
import { registerView, router } from "~/shell/router";
import { RouteOutlet } from "~/shell/Window";
import { Toolbar } from "~/shell/Toolbar";
import ManuscriptView from "~/features/write/ManuscriptView";
import { registerRightPane } from "~/features/write/seams";
import { setWriteSessionForTests, type WriteSessionStore } from "~/features/write/session";

const PID = "p1";

// The wasm parser is tested by the syntax slice; jsdom cannot fetch it.
vi.mock("~/features/write/syntax", () => ({ typstSyntax: () => [] }));

beforeEach(() => {
  setInstantMotion(false);
  setMotionTimeScale(1);
  router.reset({ kind: "home", filter: "all" });
});

afterEach(() => {
  setInstantMotion(false);
  setMotionTimeScale(1);
  clearMocks();
  setWriteSessionForTests(PID, null);
});

describe("A1 area switch never blocks input", () => {
  it("clicks the new view in the same frame while the old one fades", () => {
    let clicked = false;
    registerView("project:library", () => <div>Old library</div>);
    registerView("project:notes", () => <button onClick={() => (clicked = true)}>New notes action</button>);
    router.reset({ kind: "project", projectId: PID, view: "library" });
    render(() => <RouteOutlet />);

    router.navigate({ kind: "project", projectId: PID, view: "notes" });
    // No await, no rAF: the first frame already has the live, interactive view.
    fireEvent.click(screen.getByText("New notes action"));
    expect(clicked).toBe(true);

    const ghost = document.querySelector<HTMLElement>('[aria-hidden="true"]');
    if (ghost) expect(ghost.style.pointerEvents).toBe("none");
  });
});

// ── C3: pane switch ─────────────────────────────────────────────────────────

const CH3 = "chapters/03-retrieval.typ";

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
  const [st] = createSignal<"idle">("idle");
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

function mountManuscript() {
  let notesClicks = 0;
  registerRightPane("preview", () => <button>Preview content</button>);
  registerRightPane("notes", () => <button onClick={() => (notesClicks += 1)}>Notes content</button>);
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
  render(() => (
    <>
      <Toolbar />
      <ManuscriptView route={{ kind: "project", projectId: PID, view: "manuscript" }} />
    </>
  ));
  return () => notesClicks;
}

describe("C3 pane switch never blocks input", () => {
  it("clicks inside the new pane in the same frame", async () => {
    const clicks = mountManuscript();
    const group = await screen.findByRole("group", { name: "Right pane" });
    expect(screen.getByText("Preview content")).toBeInTheDocument();

    fireEvent.click(within(group).getByRole("button", { name: "Notes" }));
    // The new pane is live immediately; no wait for the cross-fade.
    fireEvent.click(screen.getByText("Notes content"));
    expect(clicks()).toBe(1);

    await motionIdle();
    expect(screen.queryByText("Preview content")).not.toBeInTheDocument();
  });
});
