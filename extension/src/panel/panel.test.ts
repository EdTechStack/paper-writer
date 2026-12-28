import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PanelActions, PanelState } from "../model";
import {
  PANEL_FIXTURES,
  TITLE,
  fixture,
  foundPaper,
  savedState,
  state,
} from "./fixtures";
import { createPanel, type PanelController } from "./panel";

const controllers: PanelController[] = [];
const containers: HTMLElement[] = [];

afterEach(() => {
  for (const controller of controllers.splice(0)) controller.destroy();
  for (const container of containers.splice(0)) container.remove();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

type VoidMock = ReturnType<typeof vi.fn<() => void>>;
type OneArgMock = ReturnType<typeof vi.fn<(value: string) => void>>;
type FileMock = ReturnType<typeof vi.fn<(file: File) => void>>;
interface MockActions extends PanelActions {
  save: VoidMock;
  retry: VoidMock;
  undo: VoidMock;
  chooseProject: OneArgMock;
  dropFile: FileMock;
  paste: OneArgMock;
  show: VoidMock;
}

function makeActions(): MockActions {
  return {
    save: vi.fn<() => void>(),
    retry: vi.fn<() => void>(),
    undo: vi.fn<() => void>(),
    chooseProject: vi.fn<(value: string) => void>(),
    dropFile: vi.fn<(file: File) => void>(),
    paste: vi.fn<(value: string) => void>(),
    show: vi.fn<() => void>(),
  };
}

function mount(input: PanelState) {
  const container = document.createElement("div");
  document.body.append(container);
  containers.push(container);
  const actions = makeActions();
  const controller = createPanel(container, actions);
  controllers.push(controller);
  controller.render(input);
  const $ = <T extends HTMLElement = HTMLElement>(selector: string): T => {
    const found = container.querySelector<T>(selector);
    if (!found) throw new Error(`Missing ${selector}`);
    return found;
  };
  const panel = $(".panel");
  return { container, actions, controller, $, panel };
}

function isVisible(element: Element | null): boolean {
  if (!(element instanceof HTMLElement)) return false;
  let current: HTMLElement | null = element;
  while (current) {
    if (current.hidden) return false;
    current = current.parentElement;
  }
  return true;
}

function visibleIds(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll<HTMLElement>("button, textarea"))
    .filter((element) => isVisible(element))
    .map((element) => element.id);
}

function clipboardEvent(text: string): Event {
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", {
    value: {
      getData: (type: string) => (type === "text/plain" || type === "text" ? text : ""),
    },
  });
  return event;
}

function dragEvent(type: string, types: string[], files: Array<{ name: string }>): Event {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", {
    value: { types, files, dropEffect: "none" },
  });
  return event;
}

function key(target: EventTarget, name: string, options: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...options });
  target.dispatchEvent(event);
  return event;
}

describe("every board 21B state", () => {
  it("found, not saved yet", () => {
    const { $, panel } = mount(fixture("found").state);
    expect(panel.dataset.kind).toBe("found");
    expect($("#status").hidden).toBe(true);
    expect($("#title").textContent).toBe(TITLE);
    expect($("#meta").textContent).toBe("Vaswani, Shazeer, Parmar, et al. · 2017");
    expect($("#found-note").textContent).toBe("BibTeX and PDF found on this page.");
    expect($("#check-bib").hidden).toBe(true);
    expect($("#check-pdf").hidden).toBe(true);
    expect($("#row-project").hidden).toBe(false);
    expect($("#project-label").textContent).toBe("Adaptive Retrieval");
    expect($("#row-cite").hidden).toBe(true);
    expect(isVisible($("#save"))).toBe(true);
    expect($("#save").textContent).toBe("Save this paper");
    expect($("#save").classList.contains("btn-primary")).toBe(true);
    expect(isVisible($("#undo"))).toBe(false);
    expect(isVisible($("#show"))).toBe(false);
    expect(isVisible($("#retry"))).toBe(false);
    expect($("#field-quiet").textContent).toContain("Drop a PDF or paste BibTeX");
    expect(isVisible($("#field-quiet"))).toBe(true);
    expect($("#drop-big").hidden).toBe(true);
    expect($("#live").textContent).toBe("");
  });

  it("saving: BibTeX arrived, PDF still loading with progress", () => {
    const { $, panel } = mount(fixture("saving").state);
    expect(panel.dataset.kind).toBe("saving");
    expect($("#status-text").textContent).toBe("Saving…");
    expect($("#status-icon").getAttribute("data-icon")).toBe("spin");
    expect($("#check-bib").dataset.state).toBe("ok");
    expect($("#check-bib .check-label").textContent).toBe("BibTeX");
    expect($("#check-pdf").dataset.state).toBe("wait");
    expect($("#check-pdf .check-label").textContent).toBe("PDF");
    expect($("#check-pdf .check-meta").textContent).toBe("1.2 of 2.1 MB");
    expect($("#citekey").textContent).toBe("@vaswani2017attention");
    expect($("#row-project").hidden).toBe(false);
    expect(isVisible($("#undo"))).toBe(true);
    expect(isVisible($("#show"))).toBe(true);
    expect($("#show").textContent).toBe("Show in Paper Writer");
    expect($("#live").textContent).toBe("Saving…");
    expect($("#live").getAttribute("aria-live")).toBe("polite");
  });

  it("pdf missing: drop area replaces the quiet field", () => {
    const { $, panel } = mount(fixture("pdf-missing").state);
    expect(panel.dataset.kind).toBe("pdf-missing");
    expect($("#status-text").textContent).toBe("Saved to your library");
    expect($("#check-bib").dataset.state).toBe("ok");
    expect($("#check-pdf").dataset.state).toBe("no");
    expect($("#check-pdf .check-label").textContent).toBe("PDF");
    expect($("#citekey").textContent).toBe("@liu2024lost");
    expect($("#drop-big").hidden).toBe(false);
    expect($("#drop-big-text").textContent).toBe(
      "Open the PDF in the browser and it is added by itself, or drop it here.",
    );
    expect($("#field").hidden).toBe(true);
    expect(isVisible($("#undo"))).toBe(true);
    expect(isVisible($("#show"))).toBe(true);
  });

  it("PDF open in this tab, added", () => {
    const { $, panel } = mount(fixture("pdf-open-joined").state);
    expect(panel.dataset.kind).toBe("pdf-joined");
    expect($("#status-text").textContent).toBe("PDF added to its paper");
    expect($("#check-pdf").dataset.state).toBe("ok");
    expect($("#check-pdf .check-meta").textContent).toBe("from this tab");
    expect($("#citekey").textContent).toBe("@liu2024lost");
    expect(isVisible($("#undo"))).toBe(true);
    expect(isVisible($("#show"))).toBe(true);
  });

  it("BibTeX missing shows the tall field and Add button", () => {
    const { $, panel } = mount(fixture("entry-missing").state);
    expect(panel.dataset.kind).toBe("entry-missing");
    expect($("#status-text").textContent).toBe("Saved without BibTeX");
    expect($("#title").textContent).toBe("1-s2.0-S0306457324001238-main.pdf");
    expect($("#meta").textContent).toBe("No authors or year yet");
    expect($("#check-bib").dataset.state).toBe("no");
    expect($("#check-bib .check-label").textContent).toBe("BibTeX");
    expect($("#check-pdf").dataset.state).toBe("ok");
    expect($("#row-cite").hidden).toBe(true);
    expect($("#field-open").hidden).toBe(false);
    expect($("#field-open").className).toContain("field-open--tall");
    expect($<HTMLTextAreaElement>("#field-input").placeholder).toBe("Paste BibTeX, a DOI or a title");
    expect(isVisible($("#field-add"))).toBe(true);
    expect($("#field-add").textContent).toBe("Add");
    expect(isVisible($("#undo"))).toBe(true);
    expect($("#show").classList.contains("btn-secondary")).toBe(true);
    expect($("#show").classList.contains("btn-primary")).toBe(false);
  });

  it("no paper on this page", () => {
    const { $, panel } = mount(fixture("none").state);
    expect(panel.dataset.kind).toBe("none");
    expect($("#status").hidden).toBe(true);
    expect($("#center-title").textContent).toBe("No paper on this page");
    expect($("#center-sub").textContent).toBe(
      "You can still add one from a file or paste its BibTeX.",
    );
    expect($("#title-block").hidden).toBe(true);
    expect($("#drop-big").hidden).toBe(false);
    expect($("#drop-big-text").textContent).toBe("Drop a PDF here");
    expect($("#field-open").hidden).toBe(false);
    expect($("#field-open").className).toContain("field-open--compact");
    expect($<HTMLTextAreaElement>("#field-input").placeholder).toBe("or paste BibTeX, a DOI or a title");
    expect($("#field-actions").hidden).toBe(true);
    expect(isVisible($("#field-add"))).toBe(false);
  });

  it("already in library · PDF added", () => {
    const { $, panel } = mount(fixture("already-pdf-added").state);
    expect(panel.dataset.kind).toBe("already-pdf-added");
    expect($("#status-text").textContent).toBe("Already in your library · PDF added");
    expect($("#check-pdf .check-meta").textContent).toBe("added now");
    expect(isVisible($("#undo"))).toBe(true);
    expect(isVisible($("#show"))).toBe(true);
  });

  it("already in library has no Undo", () => {
    const { $, panel } = mount(fixture("already").state);
    expect(panel.dataset.kind).toBe("already");
    expect($("#status-text").textContent).toBe("Already in your library");
    expect($("#status-icon").getAttribute("data-icon")).toBe("info");
    expect(isVisible($("#undo"))).toBe(false);
    expect(isVisible($("#show"))).toBe(true);
    expect($("#show").classList.contains("btn-primary")).toBe(true);
    expect($("#citekey").textContent).toBe("@vaswani2017attention");
  });

  it("app closed: waiting for Paper Writer", () => {
    const { $, panel } = mount(fixture("waiting").state);
    expect(panel.dataset.kind).toBe("waiting");
    expect($("#status-text").textContent).toBe("Waiting for Paper Writer");
    expect($("#status-icon").getAttribute("data-icon")).toBe("clock");
    expect($("#body-line").textContent).toBe("Saved. Paper Writer adds it when it opens next.");
    expect($("#checks").hidden).toBe(true);
    expect($("#row-project").hidden).toBe(false);
    expect($("#row-cite").hidden).toBe(true);
    expect(isVisible($("#undo"))).toBe(true);
    expect($("#show").textContent).toBe("Open Paper Writer");
    expect(isVisible($("#show"))).toBe(true);
    expect($("#live").textContent).toBe(
      "Waiting for Paper Writer. Saved. Paper Writer adds it when it opens next.",
    );
  });

  it("app not found without a paper shows no made-up title", () => {
    const { $ } = mount({ ...fixture("app-not-found").state, view: { kind: "none" } });
    expect($("#title-block").hidden).toBe(true);
    expect($("#retry").hidden).toBe(false);
  });

  it("the checks are readable without seeing the icon", () => {
    const { $ } = mount(fixture("pdf-missing").state);
    expect($("#check-pdf").getAttribute("aria-label")).toBe("PDF, missing");
    expect($("#check-bib").getAttribute("aria-label")).toBe("BibTeX, there");
  });

  it("app not found uses the failed message of the state", () => {
    const { $, panel } = mount(fixture("app-not-found").state);
    expect(panel.dataset.kind).toBe("app-not-found");
    expect($("#status-text").textContent).toBe("Paper Writer isn’t answering");
    expect($("#status").dataset.tone).toBe("warning");
    expect($("#body-line").textContent).toBe("Open Paper Writer once, then try again.");
    expect($("#row-project").hidden).toBe(true);
    expect(isVisible($("#retry"))).toBe(true);
    expect(isVisible($("#save"))).toBe(false);
    expect(isVisible($("#undo"))).toBe(false);
    expect(isVisible($("#show"))).toBe(false);
  });

  it("page still loading", () => {
    const { $, panel } = mount(fixture("loading").state);
    expect(panel.dataset.kind).toBe("loading");
    expect($("#center-title").textContent).toBe("Page is still loading");
    expect($("#center-sub").textContent).toBe(
      "The paper shows up here when the page is ready.",
    );
    expect($("#center-icon").getAttribute("data-icon")).toBe("bigspin");
    expect($("#title-block").hidden).toBe(true);
    expect(isVisible($("#field-quiet"))).toBe(true);
    expect($("#field-quiet").textContent).toContain("Drop a PDF or paste BibTeX");
  });

  it("couldn’t save shows the state message, never a code", () => {
    const failed = fixture("failed").state;
    const { $, panel } = mount(failed);
    expect(panel.dataset.kind).toBe("failed");
    expect($("#status-text").textContent).toBe("Couldn’t save this paper");
    expect($("#status-icon").getAttribute("data-icon")).toBe("bad");
    expect(failed.view.kind).toBe("failed");
    if (failed.view.kind === "failed") {
      expect($("#body-line").textContent).toBe(failed.view.message);
    }
    expect($("#body-line").textContent).toBe("The connection stopped halfway. Nothing was added.");
    expect($("#row-project").hidden).toBe(false);
    expect(isVisible($("#retry"))).toBe(true);
    expect($("#live").textContent).toBe(
      "Couldn’t save this paper. The connection stopped halfway. Nothing was added.",
    );
    const second = mount(
      state({
        view: { kind: "failed", paper: foundPaper(), message: "Disk is full." },
      }),
    );
    expect(second.$("#body-line").textContent).toBe("Disk is full.");
    expect(second.$("#title").textContent).toBe(TITLE);
  });

  it("undone shows Removed before phase, even while the app is closed", () => {
    const done = mount(fixture("undone").state);
    expect(done.panel.dataset.kind).toBe("undone");
    expect(done.$("#status-text").textContent).toBe("Removed");
    expect(done.$("#status-icon").getAttribute("data-icon")).toBe("info");
    expect(done.$("#body-line").textContent).toBe("It is no longer in your library.");
    expect(done.$("#row-project").hidden).toBe(false);
    expect(done.$("#checks").hidden).toBe(true);
    expect(isVisible(done.$("#save"))).toBe(true);
    expect(done.$("#save").textContent).toBe("Save again");
    expect(isVisible(done.$("#undo"))).toBe(false);
    expect(isVisible(done.$("#show"))).toBe(false);

    const waiting = mount(fixture("undone-waiting").state);
    expect(waiting.panel.dataset.kind).toBe("undone");
    expect(waiting.$("#status-text").textContent).toBe("Removed");
    expect(waiting.$("#save").textContent).toBe("Save again");
  });

  it("no project yet", () => {
    const { $, panel } = mount(fixture("no-project").state);
    expect(panel.dataset.kind).toBe("no-project");
    expect($("#notice").hidden).toBe(false);
    expect($("#notice-title").textContent).toBe("Create a project first");
    expect($("#notice-body").textContent).toBe(
      "Papers belong to a project. Make one in Paper Writer, then come back.",
    );
    expect($("#details").hidden).toBe(true);
    expect(isVisible($("#show"))).toBe(true);
    expect($("#show").textContent).toBe("Open Paper Writer");
    expect(isVisible($("#save"))).toBe(false);
  });

  it("browser restart needed hides the field", () => {
    const { $, panel } = mount(fixture("wrong-version").state);
    expect(panel.dataset.kind).toBe("wrong-version");
    expect($("#center-title").textContent).toBe("Restart your browser to finish the update");
    expect($("#center-sub").textContent).toBe(
      "Paper Writer was updated. Quit the browser and open it again.",
    );
    expect($("#field").hidden).toBe(true);
    expect($("#field-quiet").hidden).toBe(true);
    expect($("#drop-big").hidden).toBe(true);
    expect($("#actions").hidden).toBe(true);
  });

  it("very long title and 30 authors", () => {
    const { $, panel } = mount(fixture("long-title").state);
    expect(panel.dataset.kind).toBe("saved");
    expect($("#title").textContent).toContain("Observation of a new particle");
    expect($("#title").textContent).toContain("7 TeV and 8 TeV data");
    expect($("#meta").textContent).toBe("Aad, Abajyan, Abbott, et al. (30 authors) · 2012");
    expect($("#project-label").textContent).toBe(
      "Master’s Thesis: Retrieval-Augmented Language Models",
    );
    expect($("#citekey").textContent).toBe("@aad2012observationnewparticle");
  });

  it("renders every fixture and keeps the hidden state JSON for e2e", () => {
    for (const entry of PANEL_FIXTURES) {
      const mounted = mount(entry.state);
      expect(mounted.$("#state-json").textContent).toBe(JSON.stringify(entry.state));
      expect(mounted.$("#state-json").hidden).toBe(true);
      expect(mounted.$(".panel").dataset.app).toBe(entry.state.app);
    }
  });

  it("narrow 320 and wide 480 fixtures render the saved state", () => {
    for (const name of ["narrow-320", "wide-480"]) {
      const entry = fixture(name);
      expect([320, 380, 480]).toContain(entry.width);
      const mounted = mount(entry.state);
      expect(mounted.$("#status-text").textContent).toBe("Saved to your library");
      expect(mounted.$("#title").textContent).toBe(TITLE);
    }
  });
});

describe("saved messages", () => {
  const messages = [
    "Check details",
    "You already worked with this paper. Delete it in Paper Writer.",
    "This paper is in both projects now.",
    "This PDF belongs to a different paper",
  ];

  for (const message of messages) {
    it(`shows "${message}" under the title block`, () => {
      const base = savedState({});
      if (base.view.kind !== "saved") throw new Error("expected saved");
      const mounted = mount({
        ...base,
        view: { ...base.view, item: { ...base.view.item, message } },
      });
      expect(isVisible(mounted.$("#message"))).toBe(true);
      expect(mounted.$("#message").textContent).toBe(message);
      expect(mounted.$("#live").textContent).toContain(message);
    });
  }

  it("hides the message line when the state has none", () => {
    const { $ } = mount(fixture("found").state);
    expect(isVisible($("#message"))).toBe(false);
    expect($("#message").textContent).toBe("");
  });
});

describe("progress, field errors and details", () => {
  it("formats PDF progress as MB with and without a total; spinner only when null", () => {
    const withTotal = mount(fixture("saving").state);
    expect(withTotal.$("#check-pdf .check-meta").textContent).toBe("1.2 of 2.1 MB");

    const noTotal = mount(fixture("saving-no-total").state);
    expect(noTotal.$("#check-pdf .check-meta").textContent).toBe("1.2 MB");

    const spinner = mount(fixture("saving-spinner").state);
    expect(spinner.$("#check-pdf .check-meta").hidden).toBe(true);
    expect(spinner.$("#check-pdf .check-meta").textContent).toBe("");
    expect(spinner.$("#check-pdf .check-icon").getAttribute("data-icon")).toBe("check-wait");
  });

  it("shows fieldError by the field and removes it with the next state", () => {
    const { $, controller } = mount(fixture("field-error").state);
    expect(isVisible($("#field-error"))).toBe(true);
    expect($("#field-error").textContent).toBe("This is not a PDF.");
    expect($("#field-error").getAttribute("role")).toBe("alert");
    expect($("#field-input").getAttribute("aria-invalid")).toBe("true");
    controller.render(fixture("found").state);
    expect(isVisible($("#field-error"))).toBe(false);
    expect($("#field-error").textContent).toBe("");
    expect($("#field-input").getAttribute("aria-invalid")).toBe("false");
  });

  it("shows the project row for a failed save and no project row when there are none", () => {
    const failed = mount(
      state({
        view: { kind: "failed", paper: foundPaper(), message: "Could not save." },
      }),
    );
    expect(failed.$("#row-project").hidden).toBe(false);
    expect(failed.$("#project-label").textContent).toBe("Adaptive Retrieval");
  });
});

describe("hostile text", () => {
  it("writes page text with textContent, never as markup", () => {
    const hostileTitle = `<img src=x onerror="window.pwned=1"> Strange <script>alert(1)</script>`;
    const paper = foundPaper({
      title: hostileTitle,
      authors: ["<b>A</b>, X", "C, Y", "D, Z", "E, W"],
      year: 2020,
      pdf: "linked",
    });
    const { $, panel } = mount(state({ view: { kind: "found", paper } }));
    expect($("#title").textContent).toBe(hostileTitle);
    expect(panel.querySelectorAll("img").length).toBe(0);
    expect(panel.querySelectorAll("script").length).toBe(0);
    expect(panel.querySelectorAll("b").length).toBe(0);
    expect($("#title").children.length).toBe(0);
    expect($("#meta").textContent).toBe("<b>A</b>, C, D, et al. · 2020");
  });

  it("keeps long author lists small and keeps right-to-left text as text", () => {
    const many = Array.from({ length: 500 }, (_, index) => `Author${index + 1}, Z`);
    const paper = foundPaper({
      title: "מאמר בעברית על למידת מכונה",
      authors: many,
      year: 2024,
      pdf: "linked",
    });
    const { $ } = mount(state({ view: { kind: "found", paper } }));
    expect($("#title").getAttribute("dir")).toBe("auto");
    expect($("#meta").getAttribute("dir")).toBe("auto");
    expect($("#title").textContent).toBe("מאמר בעברית על למידת מכונה");
    expect($("#meta").textContent).toBe("Author1, Author2, Author3, et al. (500 authors) · 2024");
    expect($("#meta").textContent).not.toContain("Author4");
  });

  it("handles no title and no authors at all", () => {
    const paper = foundPaper({
      title: null,
      authors: [],
      year: null,
      hasEntry: false,
      pdf: "none",
    });
    const { $ } = mount(state({ view: { kind: "found", paper } }));
    expect($("#title").textContent).toBe("Untitled paper");
    expect($("#meta").textContent).toBe("No authors or year yet");
    expect($("#found-note").textContent).toBe("You can add its BibTeX or PDF below.");
  });

  it("uses item titles and author summaries once the app has them", () => {
    const base = savedState({});
    if (base.view.kind !== "saved") throw new Error("expected saved");
    const long = "A".repeat(400);
    const mounted = mount({
      ...base,
      view: {
        ...base.view,
        paper: foundPaper({ title: "page title" }),
        item: {
          ...base.view.item,
          title: long,
          authors_short: "B, C, D, et al. (99 authors)",
          year: 1999,
        },
      },
    });
    expect(mounted.$("#title").textContent).toBe(long);
    expect(mounted.$("#meta").textContent).toBe("B, C, D, et al. (99 authors) · 1999");
  });
});

describe("spinner delay", () => {
  it("shows no spinner for the first 300 ms and keeps it stable across updates", () => {
    vi.useFakeTimers();
    const { $, controller } = mount(fixture("saving").state);
    const statusSpinner = $("#status-icon .spinner");
    expect(statusSpinner).not.toBeNull();
    expect(statusSpinner.classList.contains("is-visible")).toBe(false);
    const pdfSpinner = $("#check-pdf .spinner");
    expect(pdfSpinner).not.toBeNull();
    expect(pdfSpinner.classList.contains("is-visible")).toBe(false);

    vi.advanceTimersByTime(200);
    // A progress update must not restart the spinner.
    controller.render(fixture("saving-no-total").state);
    expect($("#status-icon .spinner").classList.contains("is-visible")).toBe(false);
    vi.advanceTimersByTime(99);
    expect($("#status-icon .spinner").classList.contains("is-visible")).toBe(false);
    vi.advanceTimersByTime(1);
    expect($("#status-icon .spinner").classList.contains("is-visible")).toBe(true);
    expect($("#check-pdf .spinner").classList.contains("is-visible")).toBe(true);
  });

  it("delays the big loading spinner as well", () => {
    vi.useFakeTimers();
    const { $ } = mount(fixture("loading").state);
    const spinner = $("#center-icon .spinner");
    expect(spinner.classList.contains("is-visible")).toBe(false);
    vi.advanceTimersByTime(299);
    expect(spinner.classList.contains("is-visible")).toBe(false);
    vi.advanceTimersByTime(1);
    expect(spinner.classList.contains("is-visible")).toBe(true);
  });

  it("CSS stops rotation for prefers-reduced-motion and uses no hard-coded colours", () => {
    const css = readFileSync(resolve(process.cwd(), "src/panel/panel.css"), "utf8");
    expect(css).toContain("prefers-reduced-motion: reduce");
    expect(css).toMatch(/prefers-reduced-motion:\s*reduce[\s\S]*animation:\s*none/);
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b/i);
  });
});

describe("keyboard and focus", () => {
  it("follows the visible order for Tab in every layout", () => {
    expect(visibleIds(mount(fixture("found").state).container)).toEqual([
      "project-btn",
      "save",
      "field-quiet",
    ]);
    expect(visibleIds(mount(savedState({})).container)).toEqual([
      "project-btn",
      "copy-btn",
      "undo",
      "show",
      "field-quiet",
    ]);
    expect(visibleIds(mount(fixture("entry-missing").state).container)).toEqual([
      "project-btn",
      "undo",
      "show",
      "field-input",
      "field-add",
    ]);
    expect(visibleIds(mount(fixture("none").state).container)).toEqual(["field-input"]);
    expect(visibleIds(mount(fixture("loading").state).container)).toEqual(["field-quiet"]);
    expect(visibleIds(mount(fixture("wrong-version").state).container)).toEqual([]);
  });

  it("activates the visible buttons with click and keeps ids stable", () => {
    const saved = mount(savedState({}));
    saved.controller.render(savedState({}));
    saved.$("#undo").click();
    saved.$("#show").click();
    expect(saved.actions.undo).toHaveBeenCalledTimes(1);
    expect(saved.actions.show).toHaveBeenCalledTimes(1);

    const found = mount(fixture("found").state);
    found.$("#save").click();
    expect(found.actions.save).toHaveBeenCalledTimes(1);

    const retry = mount(fixture("failed").state);
    retry.$("#retry").click();
    expect(retry.actions.retry).toHaveBeenCalledTimes(1);

    const noProject = mount(fixture("no-project").state);
    noProject.$("#show").click();
    expect(noProject.actions.show).toHaveBeenCalledTimes(1);
  });

  it("opens the project listbox, moves with arrows and selects with Enter", () => {
    const { $, actions } = mount(fixture("menu-open").state);
    const button = $("#project-btn");
    const menu = $("#project-menu");
    expect(button.getAttribute("aria-haspopup")).toBe("listbox");
    expect(button.getAttribute("aria-controls")).toBe("project-menu");
    expect(menu.getAttribute("role")).toBe("listbox");
    expect(menu.hidden).toBe(true);

    button.click();
    expect(menu.hidden).toBe(false);
    expect(button.getAttribute("aria-expanded")).toBe("true");
    const options = Array.from(menu.querySelectorAll<HTMLElement>('[role="option"]'));
    expect(options).toHaveLength(8);
    expect(options[0]?.getAttribute("aria-selected")).toBe("true");
    expect(options[0]?.textContent).toBe("Adaptive Retrieval");
    expect(options[6]?.textContent).toBe("Workshop paper (ECIR) with Jonas and Priya");
    expect(document.activeElement).toBe(options[0]);
    expect(options[0]?.classList.contains("is-active")).toBe(true);

    key(menu, "ArrowDown");
    expect(options[1]?.classList.contains("is-active")).toBe(true);
    expect(document.activeElement).toBe(options[1]);
    key(menu, "Enter");
    expect(actions.chooseProject).toHaveBeenCalledWith("p2");
    expect(menu.hidden).toBe(true);
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(document.activeElement).toBe(button);

    // Reopen with the keyboard and close with Escape.
    const opened = key(button, "ArrowDown");
    expect(opened.defaultPrevented).toBe(true);
    expect(menu.hidden).toBe(false);
    key(menu, "End");
    expect(document.activeElement).toBe(options[7]);
    key(menu, "ArrowDown");
    expect(document.activeElement).toBe(options[0]);
    const escaped = key(menu, "Escape");
    expect(escaped.defaultPrevented).toBe(true);
    expect(menu.hidden).toBe(true);
    expect(document.activeElement).toBe(button);
    expect(actions.chooseProject).toHaveBeenCalledTimes(1);
  });

  it("selects a project with a click and does not move when it is the same project", () => {
    const { $, actions } = mount(fixture("menu-open").state);
    $("#project-btn").click();
    const options = Array.from($("#project-menu").querySelectorAll<HTMLElement>('[role="option"]'));
    options[0]?.click();
    expect(actions.chooseProject).not.toHaveBeenCalled();
    expect($("#project-menu").hidden).toBe(true);

    $("#project-btn").click();
    options[3]?.click();
    expect(actions.chooseProject).toHaveBeenCalledWith("p4");
  });

  it("closes the menu on an outside click", () => {
    const { $, controller } = mount(fixture("menu-open").state);
    $("#project-btn").click();
    expect(controller.menuOpen).toBe(true);
    document.body.click();
    expect(controller.menuOpen).toBe(false);
    expect($("#project-menu").hidden).toBe(true);
  });

  it("keeps a page change from stealing focus and keeps typed text", () => {
    const found = mount(fixture("found").state);
    found.$("#save").focus();
    found.controller.render(
      state({
        view: { kind: "found", paper: foundPaper({ title: "Another paper" }) },
      }),
    );
    expect(document.activeElement).toBe(found.$("#save"));
    expect(found.$("#save").isConnected).toBe(true);

    const saved = mount(savedState({}));
    saved.$("#show").focus();
    saved.controller.render(
      fixture("already-message").state,
    );
    expect(document.activeElement).toBe(saved.$("#show"));
    expect(document.activeElement?.textContent).toBe("Show in Paper Writer");
    expect(saved.$("#message").textContent).toBe(
      "You already worked with this paper. Delete it in Paper Writer.",
    );

    const field = mount(fixture("found").state);
    field.$("#field-quiet").click();
    const input = field.$<HTMLTextAreaElement>("#field-input");
    expect(document.activeElement).toBe(input);
    input.value = "@article{typed";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    field.controller.render(
      state({
        view: { kind: "found", paper: foundPaper({ title: "Page changed again" }) },
      }),
    );
    expect(document.activeElement).toBe(input);
    expect(input.value).toBe("@article{typed");
    expect(field.$("#field-open").hidden).toBe(false);
  });
});

describe("field and paste", () => {
  it("opens the quiet field, adds with Enter, clears and returns focus", () => {
    const { $, actions, panel } = mount(fixture("found").state);
    const quiet = $("#field-quiet");
    quiet.click();
    const input = $<HTMLTextAreaElement>("#field-input");
    expect($("#field-open").hidden).toBe(false);
    expect(document.activeElement).toBe(input);

    key(input, "Enter", { shiftKey: true });
    expect(actions.paste).not.toHaveBeenCalled();

    input.value = "@misc{test}";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    const submitted = key(input, "Enter");
    expect(submitted.defaultPrevented).toBe(true);
    expect(actions.paste).toHaveBeenCalledWith("@misc{test}");
    expect(input.value).toBe("");
    expect($("#field-open").hidden).toBe(true);
    expect(document.activeElement).toBe(quiet);
    expect(panel.dataset.kind).toBe("found");

    quiet.click();
    input.value = "   ";
    key(input, "Enter");
    expect(actions.paste).toHaveBeenCalledTimes(1);
  });

  it("adds from the Add button in the BibTeX-missing field", () => {
    const { $, actions } = mount(fixture("entry-missing").state);
    const input = $<HTMLTextAreaElement>("#field-input");
    expect($("#field-open").hidden).toBe(false);
    input.value = "10.1000/xyz";
    $("#field-add").click();
    expect(actions.paste).toHaveBeenCalledWith("10.1000/xyz");
    expect(input.value).toBe("");
    expect($("#field-open").hidden).toBe(false);
  });

  it("adds with Enter from the compact field on an empty page", () => {
    const { $, actions } = mount(fixture("none").state);
    const input = $<HTMLTextAreaElement>("#field-input");
    input.value = "A title";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    key(input, "Enter");
    expect(actions.paste).toHaveBeenCalledWith("A title");
    expect(input.value).toBe("");
    expect($("#field-open").hidden).toBe(false);
  });

  it("pastes anywhere in the panel, and lets the field paste natively", () => {
    const { $, actions, panel } = mount(fixture("found").state);
    const outside = clipboardEvent("@book{from-anywhere}");
    panel.dispatchEvent(outside);
    expect(outside.defaultPrevented).toBe(true);
    expect(actions.paste).toHaveBeenCalledWith("@book{from-anywhere}");

    actions.paste.mockClear();
    $("#save").click();
    actions.save.mockClear();
    const onButton = clipboardEvent("@book{on-button}");
    $("#save").dispatchEvent(onButton);
    expect(onButton.defaultPrevented).toBe(true);
    expect(actions.paste).toHaveBeenCalledWith("@book{on-button}");

    actions.paste.mockClear();
    $("#field-quiet").click();
    const input = $<HTMLTextAreaElement>("#field-input");
    const inside = clipboardEvent("@book{inside-field}");
    input.dispatchEvent(inside);
    expect(inside.defaultPrevented).toBe(false);
    expect(actions.paste).not.toHaveBeenCalled();

    const blank = clipboardEvent("   ");
    panel.dispatchEvent(blank);
    expect(blank.defaultPrevented).toBe(false);
    expect(actions.paste).not.toHaveBeenCalled();
  });
});

describe("drag and drop", () => {
  const file = { name: "paper.pdf" };

  it("shows the overlay for files anywhere and drops on the whole panel", () => {
    const { $, actions, panel } = mount(savedState({}));
    const overlay = $("#drag-overlay");
    expect(overlay.hidden).toBe(true);

    const textDrag = dragEvent("dragenter", ["text/plain"], []);
    panel.dispatchEvent(textDrag);
    expect(textDrag.defaultPrevented).toBe(false);
    expect(overlay.hidden).toBe(true);

    const enter = dragEvent("dragenter", ["Files"], [file]);
    panel.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);
    expect(overlay.hidden).toBe(false);
    expect($("#drag-overlay-title").textContent).toBe("Drop the PDF here");
    expect($("#drag-overlay-sub").textContent).toBe('It joins “Attention Is All You Need”.');

    const over = dragEvent("dragover", ["Files"], [file]);
    panel.dispatchEvent(over);
    expect(over.defaultPrevented).toBe(true);

    const drop = dragEvent("drop", ["Files"], [file]);
    panel.dispatchEvent(drop);
    expect(drop.defaultPrevented).toBe(true);
    expect(actions.dropFile).toHaveBeenCalledTimes(1);
    expect(actions.dropFile).toHaveBeenCalledWith(file);
    expect(overlay.hidden).toBe(true);
  });

  it("shows a generic line when there is no paper title", () => {
    const { $, actions, panel } = mount(fixture("none").state);
    panel.dispatchEvent(dragEvent("dragenter", ["Files"], [file]));
    expect($("#drag-overlay-sub").textContent).toBe("It adds the PDF to your library.");
    panel.dispatchEvent(dragEvent("drop", ["Files"], [file]));
    expect(actions.dropFile).toHaveBeenCalledWith(file);
    expect($("#drag-overlay").hidden).toBe(true);
  });

  it("drops a file that arrives without a prior dragenter", () => {
    const { actions, panel } = mount(fixture("found").state);
    const drop = dragEvent("drop", ["Files"], [file]);
    panel.dispatchEvent(drop);
    expect(drop.defaultPrevented).toBe(true);
    expect(actions.dropFile).toHaveBeenCalledWith(file);
  });

  it("hides the overlay on dragleave and keeps it until the last leave", () => {
    const { $, panel } = mount(fixture("found").state);
    panel.dispatchEvent(dragEvent("dragenter", ["Files"], [file]));
    panel.dispatchEvent(dragEvent("dragenter", ["Files"], [file]));
    expect($("#drag-overlay").hidden).toBe(false);
    panel.dispatchEvent(dragEvent("dragleave", ["Files"], [file]));
    expect($("#drag-overlay").hidden).toBe(false);
    panel.dispatchEvent(dragEvent("dragleave", ["Files"], [file]));
    expect($("#drag-overlay").hidden).toBe(true);
  });

  it("supports the dev overlay switch", () => {
    const { $, controller } = mount(savedState({}));
    controller.setDragOverlay(true);
    expect($("#drag-overlay").hidden).toBe(false);
    controller.setDragOverlay(false);
    expect($("#drag-overlay").hidden).toBe(true);
  });
});

describe("dev states gallery", () => {
  it("shows every fixture, with widths 320, 380 and 480", () => {
    const html = readFileSync(resolve(process.cwd(), "dev/states.html"), "utf8");
    expect(html).toContain("Paper Writer panel states");
    const font = html.match(/url\("([^"]*DMSans\.woff2)"\)/)?.[1] ?? "";
    expect(existsSync(resolve(process.cwd(), "dev", font)), "the gallery finds the real font").toBe(true);
    for (const entry of PANEL_FIXTURES) {
      expect(html).toContain(`data-id="${entry.id}"`);
      expect(html).toContain(entry.caption);
      expect(html).toContain(fixture(entry.id).caption);
    }
    expect(html).toContain('data-width="320"');
    expect(html).toContain('data-width="380"');
    expect(html).toContain('data-width="480"');
    expect((html.match(/class="gallery-card"/g) ?? []).length).toBe(PANEL_FIXTURES.length);
    expect(html).toContain("BibTeX and PDF found on this page.");
    const parsed = new DOMParser().parseFromString(html, "text/html");
    for (const hidden of Array.from(parsed.querySelectorAll("#state-json, script, style, [hidden]"))) {
      hidden.remove();
    }
    const text = parsed.body.textContent ?? "";
    expect(text).not.toMatch(/\bEntry\b/);
    expect(text).not.toMatch(/\bentry\b/);
    expect(text).toContain("BibTeX missing");
  });
});

describe("build output", () => {
  it("ships exact icons and local fonts", () => {
    const dist = resolve(process.cwd(), "dist");
    const manifest = JSON.parse(readFileSync(resolve(dist, "manifest.json"), "utf8")) as {
      icons: Record<string, string>;
      action: { default_icon: Record<string, string> };
      side_panel: { default_path: string };
    };
    for (const size of ["16", "32", "48", "128"]) {
      const iconPath = resolve(dist, manifest.icons[size] ?? "");
      expect(manifest.icons[size]).toBe(`icons/icon${size}.png`);
      expect(manifest.action.default_icon[size]).toBe(`icons/icon${size}.png`);
      const bytes = readFileSync(iconPath);
      expect(bytes.subarray(1, 4).toString("latin1")).toBe("PNG");
      expect(bytes.readUInt32BE(16)).toBe(Number(size));
      expect(bytes.readUInt32BE(20)).toBe(Number(size));
    }
    expect(manifest.side_panel.default_path).toBe("panel.html");
    for (const font of ["DMSans.woff2", "JetBrainsMono-Regular.woff2"]) {
      expect(existsSync(resolve(dist, "fonts", font))).toBe(true);
    }
    expect(existsSync(resolve(dist, "fonts/LICENSE-DMSans.txt"))).toBe(true);
    expect(existsSync(resolve(dist, "fonts/LICENSE-JetBrainsMono.txt"))).toBe(true);
    const panelHtml = readFileSync(resolve(dist, "panel.html"), "utf8");
    expect(panelHtml).toContain('id="root"');
    expect(panelHtml).not.toMatch(/<style/i);
  });
});
