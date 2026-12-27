/**
 * Plain placeholder panel (slice `panel` replaces this file and `panel.html`).
 * It draws `PanelState` as text and buttons and calls `PanelActions`; it never talks to the browser.
 */
import type { FoundPaper, PanelSession, PanelState } from "../model";
import { createSession } from "../session";

function byId<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`Missing element #${id}`);
  return element as T;
}

const title = byId("title");
const meta = byId("meta");
const entry = byId("entry");
const pdf = byId("pdf");
const status = byId("status");
const app = byId("app");
const fieldError = byId("field-error");
const project = byId<HTMLSelectElement>("project");
const saveButton = byId<HTMLButtonElement>("save");
const retryButton = byId<HTMLButtonElement>("retry");
const undoButton = byId<HTMLButtonElement>("undo");
const showButton = byId<HTMLButtonElement>("show");
const drop = byId("drop");
const bib = byId<HTMLTextAreaElement>("bib");
const pasteButton = byId<HTMLButtonElement>("paste");
const stateJson = byId("state-json");

const session: PanelSession = createSession();

function paperOf(state: PanelState): FoundPaper | null {
  const view = state.view;
  if (view.kind === "found" || view.kind === "saving" || view.kind === "saved" || view.kind === "failed") {
    return view.paper;
  }
  return null;
}

function appText(value: PanelState["app"]): string {
  switch (value) {
    case "connecting":
      return "Connecting…";
    case "running":
      return "Connected";
    case "closed":
      return "App closed";
    case "not-found":
      return "App not found";
    case "wrong-version":
      return "Restart your browser";
  }
}

function render(): void {
  const state = session.state;
  const view = state.view;
  const paper = paperOf(state);
  const item = view.kind === "saving" || view.kind === "saved" ? view.item : null;
  let heading = "No paper on this page";
  if (view.kind === "loading") heading = "Page is still loading";
  else if (paper) heading = paper.title ?? item?.title ?? "Untitled";
  else if (view.kind === "saved") heading = view.item.title ?? "Untitled";
  title.textContent = heading;

  meta.textContent = paper
    ? [paper.authors.slice(0, 4).join(", ") + (paper.authors.length > 4 ? " …" : ""), paper.year]
        .filter((value) => value !== null && value !== "" && value !== undefined)
        .join(" · ")
    : "";
  entry.textContent = item
    ? `Entry: ${item.entry}`
    : paper
      ? paper.hasEntry
        ? "Entry: page data"
        : "Entry: missing"
      : "";
  pdf.textContent = item
    ? `PDF: ${item.pdf}`
    : paper
      ? `PDF: ${paper.pdf}${paper.joined ? " (joined)" : ""}`
      : "";
  status.textContent =
    view.kind === "saved"
      ? `saved · ${view.item.phase}${view.item.outcome ? ` · ${view.item.outcome}` : ""}`
      : view.kind === "saving"
        ? `saving${view.item ? ` · ${view.item.phase}` : ""}${
            view.pdf_progress
              ? ` · PDF ${view.pdf_progress.done}/${view.pdf_progress.total ?? "?"} bytes`
              : ""
          }`
        : view.kind === "failed"
          ? `failed: ${view.message}`
          : view.kind === "found"
            ? `found${view.paper.joined ? " · joined" : ""}`
            : view.kind;
  app.textContent = appText(state.app);
  fieldError.textContent = state.fieldError ?? "";

  const saved = view.kind === "saved";
  const undone = saved && view.item.outcome === "undone";
  const showSave =
    view.kind === "found" || view.kind === "saving" || view.kind === "failed" || undone;
  saveButton.hidden = !showSave;
  saveButton.disabled = view.kind === "saving";
  saveButton.textContent =
    view.kind === "saving" ? "Saving…" : undone ? "Save again" : "Save this paper";
  retryButton.hidden = view.kind !== "failed";
  undoButton.hidden = !saved || undone;
  showButton.hidden = !(saved || (view.kind === "saving" && view.item));

  const selected = saved ? (view.item.project?.id ?? state.project ?? "") : (state.project ?? "");
  project.replaceChildren();
  if (state.projects.length === 0) {
    const option = document.createElement("option");
    option.value = "";
    option.textContent = "No project";
    project.append(option);
  } else {
    for (const entryProject of state.projects) {
      const option = document.createElement("option");
      option.value = entryProject.id;
      option.textContent = entryProject.title;
      project.append(option);
    }
  }
  project.value = selected;

  document.body.dataset.app = state.app;
  document.body.dataset.view = view.kind;
  document.body.dataset.joined = paper?.joined ? "1" : "0";
  stateJson.textContent = JSON.stringify(state);
}

session.subscribe(render);
render();

saveButton.addEventListener("click", () => session.save());
retryButton.addEventListener("click", () => session.retry());
undoButton.addEventListener("click", () => session.undo());
showButton.addEventListener("click", () => session.show());
project.addEventListener("change", () => session.chooseProject(project.value));
pasteButton.addEventListener("click", () => {
  const value = bib.value;
  if (!value.trim()) return;
  session.paste(value);
  bib.value = "";
});

let dragDepth = 0;
document.addEventListener("dragover", (event) => {
  event.preventDefault();
  drop.classList.add("over");
});
document.addEventListener("dragenter", (event) => {
  event.preventDefault();
  dragDepth++;
  drop.classList.add("over");
});
document.addEventListener("dragleave", () => {
  dragDepth = Math.max(0, dragDepth - 1);
  if (dragDepth === 0) drop.classList.remove("over");
});
document.addEventListener("drop", (event) => {
  event.preventDefault();
  dragDepth = 0;
  drop.classList.remove("over");
  const file = event.dataTransfer?.files?.[0];
  if (file) session.dropFile(file);
});
