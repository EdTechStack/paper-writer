/**
 * The panel: draws one `PanelState` and calls `PanelActions`.
 * All text from pages is written with `textContent`; nothing uses `innerHTML`.
 */
import type { FoundPaper, PanelActions, PanelState } from "../model";
import type { ItemState, PanelProject, Part } from "../protocol";
import { createIcon, type IconName } from "./icons";

const SPINNER_DELAY_MS = 300;
const QUIET_TEXT = "Drop a PDF or paste BibTeX";
const PLACEHOLDER = "Paste BibTeX, a DOI or a title";
const PDF_MISSING_TEXT =
  "Open the PDF in the browser and it is added by itself, or drop it here.";

type Tone = "success" | "warning" | "danger" | "accent" | "pill";
type CheckState = "ok" | "wait" | "no";
type FieldMode = "quiet" | "compact" | "tall" | "none";

interface StatusModel {
  icon: IconName;
  tone: Tone;
  text: string;
}

interface CenterModel {
  icon: IconName;
  title: string;
  sub: string;
}

interface CheckModel {
  state: CheckState;
  label: string;
  meta: string;
}

interface ChecksModel {
  sentence?: string;
  bib?: CheckModel;
  pdf?: CheckModel;
}

interface FieldModel {
  mode: FieldMode;
  layout: "quiet" | "none" | "pdf-missing" | "entry-missing";
  quietText: string;
  placeholder: string;
  add: boolean;
  dropBig: { size: number; text: string } | null;
}

interface ActionsModel {
  undo?: boolean;
  show?: { label: string; primary: boolean };
  save?: string;
  retry?: boolean;
}

interface Derived {
  kind: string;
  status: StatusModel | null;
  center: CenterModel | null;
  showTitle: boolean;
  title: string;
  meta: string;
  message: string | null;
  checks: ChecksModel | null;
  bodyLine: string | null;
  notice: { title: string; body: string } | null;
  details: { project: boolean; projectTitle: string; cite: string | null };
  actions: ActionsModel;
  field: FieldModel;
  live: string;
  dragTitle: string | null;
}

function nonEmpty(value: string | null | undefined): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  return trimmed ? trimmed : null;
}

function paperOf(state: PanelState): FoundPaper | null {
  const view = state.view;
  switch (view.kind) {
    case "found":
      return view.paper;
    case "saving":
      return view.paper;
    case "saved":
      return view.paper;
    case "failed":
      return view.paper;
    default:
      return null;
  }
}

function itemOf(state: PanelState): ItemState | null {
  if (state.view.kind === "saving" || state.view.kind === "saved") return state.view.item;
  return null;
}

function surname(name: string): string {
  const trimmed = name.trim();
  const comma = trimmed.indexOf(",");
  if (comma > 0) return trimmed.slice(0, comma).trim();
  const parts = trimmed.split(/\s+/).filter(Boolean);
  return parts[parts.length - 1] ?? trimmed;
}

function formatAuthors(authors: string[]): string {
  const surnames = authors
    .filter((author) => typeof author === "string" && author.trim() !== "")
    .map(surname)
    .filter(Boolean);
  if (surnames.length === 0) return "";
  if (surnames.length <= 3) return surnames.join(", ");
  const first = surnames.slice(0, 3).join(", ");
  return surnames.length >= 10
    ? `${first}, et al. (${surnames.length} authors)`
    : `${first}, et al.`;
}

function withYear(authors: string, year: number | null | undefined): string {
  const parts: string[] = [];
  if (authors) parts.push(authors);
  if (typeof year === "number" && Number.isFinite(year)) parts.push(String(year));
  return parts.join(" · ");
}

function metaLine(paper: FoundPaper | null, item: ItemState | null): string {
  const short = nonEmpty(item?.authors_short);
  if (short) {
    const line = withYear(short, item?.year);
    return line || short;
  }
  if (paper) {
    const authors = formatAuthors(Array.isArray(paper.authors) ? paper.authors : []);
    const year = paper.year ?? item?.year ?? null;
    if (!authors && year === null) return "No authors or year yet";
    return withYear(authors, year);
  }
  if (item) {
    const year = item.year;
    if (typeof year === "number" && Number.isFinite(year)) return String(year);
    const authorLine = nonEmpty(item.authors_short);
    if (authorLine) return authorLine;
  }
  return "";
}

function formatMbNumber(bytes: number): string {
  const safe = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
  return (safe / 1_000_000).toFixed(1);
}

function formatProgress(progress: { done: number; total: number | null }): string {
  if (progress.total === null || progress.total === undefined) {
    return `${formatMbNumber(progress.done)} MB`;
  }
  return `${formatMbNumber(progress.done)} of ${formatMbNumber(progress.total)} MB`;
}

function partState(part: Part): CheckState {
  if (part === "ok") return "ok";
  if (part === "missing") return "no";
  return "wait";
}

function selectedProjectTitle(state: PanelState): string {
  const found = state.projects.find((project) => project.id === state.project);
  return found?.title ?? "";
}

function savedProjectTitle(state: PanelState, item: ItemState): string {
  const fromItem = nonEmpty(item.project?.title);
  if (fromItem) return fromItem;
  const fromList = selectedProjectTitle(state);
  if (fromList) return fromList;
  return state.projects.length > 0 ? "Choose a project" : "";
}

function derivePanel(state: PanelState): Derived {
  const view = state.view;
  const paper = paperOf(state);
  const item = itemOf(state);
  const savedItem = view.kind === "saved" ? view.item : null;

  const quiet: FieldModel = {
    mode: "quiet",
    layout: "quiet",
    quietText: QUIET_TEXT,
    placeholder: PLACEHOLDER,
    add: false,
    dropBig: null,
  };

  const base: Derived = {
    kind: "loading",
    status: null,
    center: null,
    showTitle: false,
    title: "",
    meta: "",
    message: null,
    checks: null,
    bodyLine: null,
    notice: null,
    details: { project: false, projectTitle: "", cite: null },
    actions: {},
    field: { ...quiet },
    live: "",
    dragTitle: null,
  };

  const withPaper = (kind: string): Derived => {
    const title =
      nonEmpty(item?.title) ?? nonEmpty(paper?.title) ?? "Untitled paper";
    return {
      ...base,
      kind,
      showTitle: true,
      title,
      meta: metaLine(paper, item),
      message: nonEmpty(item?.message),
      dragTitle: nonEmpty(item?.title) ?? nonEmpty(paper?.title) ?? null,
    };
  };

  if (state.app === "wrong-version") {
    const title = "Restart your browser to finish the update";
    return {
      ...base,
      kind: "wrong-version",
      center: {
        icon: "refresh",
        title,
        sub: "Paper Writer was updated. Quit the browser and open it again.",
      },
      field: { ...quiet, mode: "none", layout: "none", quietText: "" },
      live: title,
    };
  }

  if (state.app === "not-found") {
    const derived = withPaper("app-not-found");
    const body =
      view.kind === "failed" && nonEmpty(view.message)
        ? (nonEmpty(view.message) as string)
        : "Open Paper Writer once, then try again.";
    const statusText = "Paper Writer isn’t answering";
    return {
      ...derived,
      showTitle: paper !== null,
      status: { icon: "warn", tone: "warning", text: statusText },
      bodyLine: body,
      details: { project: false, projectTitle: "", cite: null },
      actions: { retry: true },
      field: { ...quiet },
      live: `${statusText}. ${body}`,
    };
  }

  if (view.kind === "loading") {
    return {
      ...base,
      kind: "loading",
      center: {
        icon: "bigspin",
        title: "Page is still loading",
        sub: "The paper shows up here when the page is ready.",
      },
      field: { ...quiet },
    };
  }

  if (view.kind === "none") {
    return {
      ...base,
      kind: "none",
      center: {
        icon: "doc",
        title: "No paper on this page",
        sub: "You can still add one from a file or paste its BibTeX.",
      },
      field: {
        mode: "compact",
        layout: "none",
        quietText: "",
        placeholder: "or paste BibTeX, a DOI or a title",
        add: false,
        dropBig: { size: 84, text: "Drop a PDF here" },
      },
    };
  }

  if (view.kind === "failed") {
    const derived = withPaper("failed");
    const message = nonEmpty(view.message) ?? "Could not save this paper.";
    const hasProjects = state.projects.length > 0;
    const projectTitle = selectedProjectTitle(state) || (hasProjects ? "Choose a project" : "");
    return {
      ...derived,
      status: { icon: "bad", tone: "danger", text: "Couldn’t save this paper" },
      bodyLine: message,
      details: { project: hasProjects && projectTitle !== "", projectTitle, cite: null },
      actions: { retry: true },
      field: { ...quiet },
      live: `Couldn’t save this paper. ${message}`,
    };
  }

  if (view.kind === "found") {
    if (state.projects.length === 0) {
      const derived = withPaper("no-project");
      const notice = {
        title: "Create a project first",
        body: "Papers belong to a project. Make one in Paper Writer, then come back.",
      };
      return {
        ...derived,
        notice,
        actions: { show: { label: "Open Paper Writer", primary: true } },
        field: { ...quiet },
        live: `${notice.title}. ${notice.body}`,
      };
    }
    const derived = withPaper("found");
    const hasPdf = view.paper.pdf !== "none";
    let sentence = "You can add its BibTeX or PDF below.";
    if (view.paper.hasEntry && hasPdf) sentence = "BibTeX and PDF found on this page.";
    else if (view.paper.hasEntry) sentence = "BibTeX found on this page.";
    else if (hasPdf) sentence = "PDF found on this page.";
    const projectTitle = selectedProjectTitle(state) || "Choose a project";
    return {
      ...derived,
      checks: { sentence },
      details: { project: true, projectTitle, cite: null },
      actions: { save: "Save this paper" },
      field: { ...quiet },
    };
  }

  if (view.kind === "saving") {
    const derived = withPaper("saving");
    const bibState = item
      ? partState(item.entry)
      : view.paper.hasEntry
        ? "ok"
        : "wait";
    const pdfState = item ? partState(item.pdf) : "wait";
    const progress = view.pdf_progress ? formatProgress(view.pdf_progress) : "";
    const projectTitle = selectedProjectTitle(state) || "Choose a project";
    return {
      ...derived,
      status: { icon: "spin", tone: "accent", text: "Saving…" },
      checks: {
        bib: { state: bibState, label: "BibTeX", meta: "" },
        pdf: { state: pdfState, label: "PDF", meta: progress },
      },
      details: {
        project: state.projects.length > 0,
        projectTitle,
        cite: nonEmpty(item?.citekey),
      },
      actions: { undo: true, show: { label: "Show in Paper Writer", primary: true } },
      field: { ...quiet },
      live: "Saving…",
    };
  }

  // saved
  const saved = savedItem as ItemState;
  const undone = saved.outcome === "undone";
  const waiting = !undone && saved.phase === "waiting";
  const entryMissing = saved.entry === "missing";
  const pdfMissing = saved.pdf === "missing";
  const outcome = saved.outcome;
  const joinedFromTab = view.paper.pdf === "open" && view.paper.joined;
  const projectTitle = savedProjectTitle(state, saved);
  const projectRow = projectTitle !== "";

  let kind = "saved";
  if (undone) kind = "undone";
  else if (waiting) kind = "waiting";
  else if (outcome === "already-there") kind = "already";
  else if (outcome === "pdf-added") kind = joinedFromTab ? "pdf-joined" : "already-pdf-added";
  else if (entryMissing && pdfMissing) kind = "entry-missing-pdf-missing";
  else if (entryMissing) kind = "entry-missing";
  else if (pdfMissing) kind = "pdf-missing";

  const derived = { ...withPaper(kind), details: { project: projectRow, projectTitle, cite: null as string | null } };

  let status: StatusModel;
  if (undone) status = { icon: "info", tone: "pill", text: "Removed" };
  else if (waiting) status = { icon: "clock", tone: "pill", text: "Waiting for Paper Writer" };
  else if (outcome === "already-there")
    status = { icon: "info", tone: "pill", text: "Already in your library" };
  else if (outcome === "pdf-added")
    status = joinedFromTab
      ? { icon: "ok", tone: "success", text: "PDF added to its paper" }
      : { icon: "ok", tone: "success", text: "Already in your library · PDF added" };
  else if (entryMissing)
    status = { icon: "warn", tone: "warning", text: "Saved without BibTeX" };
  else status = { icon: "ok", tone: "success", text: "Saved to your library" };

  const liveBase = status.text;
  const live = derived.message ? `${liveBase}. ${derived.message}` : liveBase;

  if (undone) {
    return {
      ...derived,
      status,
      bodyLine: "It is no longer in your library.",
      actions: { save: "Save again" },
      field: { ...quiet },
      live: "Removed. It is no longer in your library.",
    };
  }

  if (waiting) {
    return {
      ...derived,
      status,
      bodyLine: "Saved. Paper Writer adds it when it opens next.",
      actions: { undo: true, show: { label: "Open Paper Writer", primary: true } },
      field: { ...quiet },
      live: `Waiting for Paper Writer. ${derived.message ?? "Saved. Paper Writer adds it when it opens next."}`,
    };
  }

  let pdfMeta = "";
  if (saved.pdf === "ok") {
    if (joinedFromTab) pdfMeta = "from this tab";
    else if (outcome === "pdf-added") pdfMeta = "added now";
  }
  const checks: ChecksModel = {
    bib: { state: partState(saved.entry), label: "BibTeX", meta: "" },
    pdf: { state: partState(saved.pdf), label: "PDF", meta: pdfMeta },
  };

  const canUndo = outcome !== "already-there";
  const actions: ActionsModel = {
    undo: canUndo,
    show: { label: "Show in Paper Writer", primary: !entryMissing },
  };
  if (entryMissing) {
    const dropBig = pdfMissing ? { size: 96, text: PDF_MISSING_TEXT } : null;
    return {
      ...derived,
      status,
      checks,
      details: { project: projectRow, projectTitle, cite: null },
      actions,
      field: {
        mode: "tall",
        layout: "entry-missing",
        quietText: "",
        placeholder: PLACEHOLDER,
        add: true,
        dropBig,
      },
      live,
    };
  }
  if (pdfMissing) {
    return {
      ...derived,
      status,
      checks,
      details: {
        project: projectRow,
        projectTitle,
        cite: nonEmpty(saved.citekey),
      },
      actions,
      field: {
        mode: "none",
        layout: "pdf-missing",
        quietText: "",
        placeholder: PLACEHOLDER,
        add: false,
        dropBig: { size: 96, text: PDF_MISSING_TEXT },
      },
      live,
    };
  }
  return {
    ...derived,
    status,
    checks,
    details: {
      project: projectRow,
      projectTitle,
      cite: nonEmpty(saved.citekey),
    },
    actions,
    field: { ...quiet },
    live,
  };
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.setAttribute("class", className);
  if (text !== undefined) element.textContent = text;
  return element;
}

export interface PanelController {
  render(state: PanelState): void;
  setDragOverlay(visible: boolean): void;
  readonly menuOpen: boolean;
  destroy(): void;
}

export function createPanel(host: HTMLElement, actions: PanelActions): PanelController {
  const panel = el("div", "panel");
  panel.id = "drop";
  panel.setAttribute("role", "region");
  panel.setAttribute("aria-label", "Paper Writer");

  const content = el("div", "content");

  // Status line.
  const statusEl = el("div", "status");
  statusEl.id = "status";
  statusEl.hidden = true;
  const statusIcon = el("span", "status-icon");
  statusIcon.id = "status-icon";
  const statusText = el("span", "status-text");
  statusText.id = "status-text";
  statusEl.append(statusIcon, statusText);

  // Centered message (loading, no paper, wrong version).
  const centerEl = el("div", "center");
  centerEl.id = "center";
  centerEl.hidden = true;
  const centerIcon = el("div", "center-icon");
  centerIcon.id = "center-icon";
  const centerTitle = el("h2", "center-title");
  centerTitle.id = "center-title";
  centerTitle.setAttribute("dir", "auto");
  const centerSub = el("p", "center-sub");
  centerSub.id = "center-sub";
  centerSub.setAttribute("dir", "auto");
  centerEl.append(centerIcon, centerTitle, centerSub);

  // Title block.
  const titleBlock = el("div", "title-block");
  titleBlock.id = "title-block";
  titleBlock.hidden = true;
  const titleEl = el("h1", "title");
  titleEl.id = "title";
  titleEl.setAttribute("dir", "auto");
  const metaEl = el("p", "meta");
  metaEl.id = "meta";
  metaEl.setAttribute("dir", "auto");
  const messageEl = el("p", "message");
  messageEl.id = "message";
  messageEl.setAttribute("dir", "auto");
  messageEl.hidden = true;
  titleBlock.append(titleEl, metaEl, messageEl);

  // Checks.
  const checksEl = el("div", "checks");
  checksEl.id = "checks";
  checksEl.hidden = true;
  const foundNote = el("p", "found-note");
  foundNote.id = "found-note";
  foundNote.hidden = true;
  const checkBib = el("div", "check");
  checkBib.id = "check-bib";
  const checkBibIcon = el("span", "check-icon");
  checkBibIcon.id = "check-bib-icon";
  const checkBibLabel = el("span", "check-label");
  checkBibLabel.id = "check-bib-label";
  const checkBibMeta = el("span", "check-meta");
  checkBibMeta.id = "check-bib-meta";
  checkBib.append(checkBibIcon, checkBibLabel, checkBibMeta);
  const checkPdf = el("div", "check");
  checkPdf.id = "check-pdf";
  const checkPdfIcon = el("span", "check-icon");
  checkPdfIcon.id = "check-pdf-icon";
  const checkPdfLabel = el("span", "check-label");
  checkPdfLabel.id = "check-pdf-label";
  const checkPdfMeta = el("span", "check-meta");
  checkPdfMeta.id = "check-pdf-meta";
  checkPdf.append(checkPdfIcon, checkPdfLabel, checkPdfMeta);
  checksEl.append(foundNote, checkBib, checkPdf);

  // Quiet body line (waiting, failed, undone).
  const bodyLine = el("p", "body-line");
  bodyLine.id = "body-line";
  bodyLine.setAttribute("dir", "auto");
  bodyLine.hidden = true;

  // Notice (no project).
  const noticeEl = el("div", "notice");
  noticeEl.id = "notice";
  noticeEl.hidden = true;
  const noticeTitle = el("p", "notice-title");
  noticeTitle.id = "notice-title";
  noticeTitle.setAttribute("dir", "auto");
  const noticeBody = el("p", "notice-body");
  noticeBody.id = "notice-body";
  noticeBody.setAttribute("dir", "auto");
  noticeEl.append(noticeTitle, noticeBody);

  // Details: project row and cite key row.
  const detailsEl = el("div", "details");
  detailsEl.id = "details";
  detailsEl.hidden = true;

  const rowProject = el("div", "row row-project");
  rowProject.id = "row-project";
  rowProject.hidden = true;
  const projectLabelLead = el("span", "row-label", "In");
  const projectBtn = el("button", "project-btn");
  projectBtn.type = "button";
  projectBtn.id = "project-btn";
  projectBtn.setAttribute("aria-haspopup", "listbox");
  projectBtn.setAttribute("aria-expanded", "false");
  projectBtn.setAttribute("aria-controls", "project-menu");
  const projectLabel = el("span", "project-label");
  projectLabel.id = "project-label";
  const caretHolder = el("span", "project-caret");
  caretHolder.append(createIcon("caret"));
  projectBtn.append(projectLabel, caretHolder);

  const projectMenu = el("div", "project-menu");
  projectMenu.id = "project-menu";
  projectMenu.setAttribute("role", "listbox");
  projectMenu.setAttribute("aria-label", "Project");
  projectMenu.hidden = true;
  rowProject.append(projectLabelLead, projectBtn, projectMenu);

  const rowCite = el("div", "row row-cite");
  rowCite.id = "row-cite";
  rowCite.hidden = true;
  const citeLead = el("span", "row-label", "Cite key");
  const citeKey = el("code", "citekey");
  citeKey.id = "citekey";
  citeKey.setAttribute("dir", "ltr");
  const copyBtn = el("button", "copy-btn");
  copyBtn.type = "button";
  copyBtn.id = "copy-btn";
  copyBtn.setAttribute("aria-label", "Copy cite key");
  copyBtn.setAttribute("title", "Copy cite key");
  copyBtn.append(createIcon("copy"));
  rowCite.append(citeLead, citeKey, copyBtn);

  detailsEl.append(rowProject, rowCite);

  // Actions.
  const actionsEl = el("div", "actions");
  actionsEl.id = "actions";
  actionsEl.hidden = true;
  const undoBtn = el("button", "btn btn-secondary", "Undo");
  undoBtn.type = "button";
  undoBtn.id = "undo";
  undoBtn.hidden = true;
  const showBtn = el("button", "btn btn-primary btn-grow", "Show in Paper Writer");
  showBtn.type = "button";
  showBtn.id = "show";
  showBtn.hidden = true;
  const saveBtn = el("button", "btn btn-primary btn-grow", "Save this paper");
  saveBtn.type = "button";
  saveBtn.id = "save";
  saveBtn.hidden = true;
  const retryBtn = el("button", "btn btn-primary btn-grow", "Try again");
  retryBtn.type = "button";
  retryBtn.id = "retry";
  retryBtn.hidden = true;
  actionsEl.append(undoBtn, showBtn, saveBtn, retryBtn);

  content.append(statusEl, centerEl, titleBlock, checksEl, bodyLine, noticeEl, detailsEl, actionsEl);

  // Bottom field slot.
  const fieldSlot = el("div", "field-slot");
  fieldSlot.id = "field-slot";

  const dropBig = el("div", "drop-big");
  dropBig.id = "drop-big";
  dropBig.hidden = true;
  const dropBigIcon = el("div", "drop-big-icon");
  dropBigIcon.id = "drop-big-icon";
  const dropBigText = el("p", "drop-big-text");
  dropBigText.id = "drop-big-text";
  dropBigText.setAttribute("dir", "auto");
  dropBig.append(dropBigIcon, dropBigText);

  const fieldEl = el("div", "field");
  fieldEl.id = "field";
  const fieldQuiet = el("button", "field-quiet");
  fieldQuiet.type = "button";
  fieldQuiet.id = "field-quiet";
  const quietIcon = el("span", "field-quiet-icon");
  quietIcon.append(createIcon("plus"));
  const quietLabel = el("span", "field-quiet-text", QUIET_TEXT);
  quietLabel.id = "field-quiet-text";
  fieldQuiet.append(quietIcon, quietLabel);

  const fieldOpen = el("div", "field-open field-open--tall");
  fieldOpen.id = "field-open";
  fieldOpen.hidden = true;
  const fieldInput = el("textarea", "field-input");
  fieldInput.id = "field-input";
  fieldInput.rows = 1;
  fieldInput.setAttribute("aria-label", "BibTeX, DOI or title");
  fieldInput.setAttribute("aria-describedby", "field-error");
  fieldInput.spellcheck = false;
  fieldOpen.append(fieldInput);

  const fieldActions = el("div", "field-actions");
  fieldActions.id = "field-actions";
  fieldActions.hidden = true;
  const fieldAdd = el("button", "btn btn-primary", "Add");
  fieldAdd.type = "button";
  fieldAdd.id = "field-add";
  fieldActions.append(fieldAdd);

  fieldEl.append(fieldQuiet, fieldOpen, fieldActions);

  const fieldError = el("p", "field-error");
  fieldError.id = "field-error";
  fieldError.setAttribute("role", "alert");
  fieldError.setAttribute("dir", "auto");
  fieldError.hidden = true;

  fieldSlot.append(dropBig, fieldEl, fieldError);

  // Drag overlay.
  const dragOverlay = el("div", "drag-overlay");
  dragOverlay.id = "drag-overlay";
  dragOverlay.hidden = true;
  const dragInner = el("div", "drag-overlay-inner");
  dragInner.id = "drag-overlay-inner";
  const dragIcon = el("div", "drag-overlay-icon");
  dragIcon.id = "drag-overlay-icon";
  dragIcon.append(createIcon("up"));
  const dragTitle = el("p", "drag-overlay-title");
  dragTitle.id = "drag-overlay-title";
  dragTitle.textContent = "Drop the PDF here";
  const dragSub = el("p", "drag-overlay-sub");
  dragSub.id = "drag-overlay-sub";
  dragSub.setAttribute("dir", "auto");
  dragInner.append(dragIcon, dragTitle, dragSub);
  dragOverlay.append(dragInner);

  // Announcer and test state.
  const live = el("div", "sr-only");
  live.id = "live";
  live.setAttribute("aria-live", "polite");
  live.setAttribute("aria-atomic", "true");
  const stateJson = el("pre", "state-json");
  stateJson.id = "state-json";
  stateJson.hidden = true;

  panel.append(content, fieldSlot, dragOverlay, live, stateJson);
  host.replaceChildren(panel);

  // ── Icon state helpers ────────────────────────────────────────────────────
  const spinnerTimers = new Map<Element, ReturnType<typeof setTimeout>>();
  const spinnerKind = (name: IconName): boolean =>
    name === "spin" || name === "check-wait" || name === "bigspin";

  function setIcon(holder: Element, name: IconName): void {
    if (holder.getAttribute("data-icon") === name) return;
    const previous = spinnerTimers.get(holder);
    if (previous !== undefined) {
      clearTimeout(previous);
      spinnerTimers.delete(holder);
    }
    const icon = createIcon(name);
    holder.setAttribute("data-icon", name);
    if (spinnerKind(name)) {
      const wrap = el("span", "spinner");
      wrap.append(icon);
      holder.replaceChildren(wrap);
      const timer = setTimeout(() => {
        spinnerTimers.delete(holder);
        wrap.classList.add("is-visible");
      }, SPINNER_DELAY_MS);
      spinnerTimers.set(holder, timer);
    } else {
      holder.replaceChildren(icon);
    }
  }

  function clearIcon(holder: Element): void {
    const previous = spinnerTimers.get(holder);
    if (previous !== undefined) {
      clearTimeout(previous);
      spinnerTimers.delete(holder);
    }
    holder.removeAttribute("data-icon");
  }

  // ── State ─────────────────────────────────────────────────────────────────
  let lastState: PanelState | null = null;
  let lastLive = "";
  let fieldUserOpen = false;
  let fieldDirty = false;
  let dragDepth = 0;
  let previewOverlay = false;
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  function updateCheck(
    row: HTMLElement,
    iconHolder: Element,
    labelEl: Element,
    metaEl: HTMLElement,
    check: CheckModel,
  ): void {
    row.dataset.state = check.state;
    row.classList.toggle("is-no", check.state === "no");
    setIcon(
      iconHolder,
      check.state === "ok" ? "check-ok" : check.state === "wait" ? "check-wait" : "check-no",
    );
    labelEl.textContent = check.label;
    metaEl.textContent = check.meta;
    metaEl.hidden = check.meta === "";
    // The icon alone says it to the eye; this says it to a screen reader.
    const spoken = { ok: "there", wait: "on its way", no: "missing" }[check.state];
    row.setAttribute("role", "group");
    row.setAttribute("aria-label", [check.label, spoken, check.meta].filter(Boolean).join(", "));
  }

  function syncButton(
    button: HTMLButtonElement,
    visible: boolean,
    label: string,
    primary: boolean,
    grow: boolean,
  ): void {
    button.hidden = !visible;
    if (!visible) return;
    if (button.textContent !== label) button.textContent = label;
    button.classList.toggle("btn-primary", primary);
    button.classList.toggle("btn-secondary", !primary);
    button.classList.toggle("btn-grow", grow);
  }

  function showDrag(title: string | null): void {
    dragSub.textContent = title
      ? `It joins “${title}”.`
      : "It adds the PDF to your library.";
  }

  function applyDragVisibility(): void {
    const visible = previewOverlay || dragDepth > 0;
    dragOverlay.hidden = !visible;
    if (visible) showDrag(lastState ? derivePanel(lastState).dragTitle : null);
  }

  function render(state: PanelState): void {
    lastState = state;
    const derived = derivePanel(state);
    panel.dataset.app = state.app;
    panel.dataset.view = state.view.kind;
    panel.dataset.kind = derived.kind;

    // Status.
    if (derived.status) {
      statusEl.hidden = false;
      statusEl.dataset.tone = derived.status.tone;
      setIcon(statusIcon, derived.status.icon);
      statusText.textContent = derived.status.text;
    } else {
      statusEl.hidden = true;
      clearIcon(statusIcon);
    }

    // Center.
    if (derived.center) {
      centerEl.hidden = false;
      setIcon(centerIcon, derived.center.icon);
      centerTitle.textContent = derived.center.title;
      centerSub.textContent = derived.center.sub;
    } else {
      centerEl.hidden = true;
      clearIcon(centerIcon);
    }

    // Title block.
    if (derived.showTitle) {
      titleBlock.hidden = false;
      titleEl.textContent = derived.title;
      metaEl.textContent = derived.meta;
      if (derived.message) {
        messageEl.hidden = false;
        messageEl.textContent = derived.message;
      } else {
        messageEl.hidden = true;
        messageEl.textContent = "";
      }
    } else {
      titleBlock.hidden = true;
      messageEl.hidden = true;
    }

    // Checks.
    if (derived.checks) {
      checksEl.hidden = false;
      if (derived.checks.sentence !== undefined) {
        foundNote.hidden = false;
        foundNote.textContent = derived.checks.sentence;
        checkBib.hidden = true;
        checkPdf.hidden = true;
        clearIcon(checkBibIcon);
        clearIcon(checkPdfIcon);
      } else {
        foundNote.hidden = true;
        if (derived.checks.bib) {
          checkBib.hidden = false;
          updateCheck(checkBib, checkBibIcon, checkBibLabel, checkBibMeta, derived.checks.bib);
        } else {
          checkBib.hidden = true;
          clearIcon(checkBibIcon);
        }
        if (derived.checks.pdf) {
          checkPdf.hidden = false;
          updateCheck(checkPdf, checkPdfIcon, checkPdfLabel, checkPdfMeta, derived.checks.pdf);
        } else {
          checkPdf.hidden = true;
          clearIcon(checkPdfIcon);
        }
      }
    } else {
      checksEl.hidden = true;
      foundNote.hidden = true;
      checkBib.hidden = true;
      checkPdf.hidden = true;
      clearIcon(checkBibIcon);
      clearIcon(checkPdfIcon);
    }

    // Body line.
    if (derived.bodyLine !== null) {
      bodyLine.hidden = false;
      bodyLine.textContent = derived.bodyLine;
    } else {
      bodyLine.hidden = true;
      bodyLine.textContent = "";
    }

    // Notice.
    if (derived.notice) {
      noticeEl.hidden = false;
      noticeTitle.textContent = derived.notice.title;
      noticeBody.textContent = derived.notice.body;
    } else {
      noticeEl.hidden = true;
    }

    // Details.
    const showDetails = derived.details.project || derived.details.cite !== null;
    detailsEl.hidden = !showDetails;
    rowProject.hidden = !derived.details.project;
    if (derived.details.project) {
      projectLabel.textContent = derived.details.projectTitle;
    } else {
      closeMenu(false);
    }
    rowCite.hidden = derived.details.cite === null;
    if (derived.details.cite !== null) {
      citeKey.textContent = `@${derived.details.cite}`;
    } else {
      citeKey.textContent = "";
    }

    // Project menu options.
    const savedItem = state.view.kind === "saved" ? state.view.item : null;
    const selectedId = savedItem?.project?.id ?? state.project;
    syncMenu(state.projects, selectedId);

    // Actions.
    syncButton(undoBtn, !!derived.actions.undo, "Undo", false, false);
    if (derived.actions.show) {
      syncButton(
        showBtn,
        true,
        derived.actions.show.label,
        derived.actions.show.primary,
        true,
      );
    } else {
      syncButton(showBtn, false, "Show in Paper Writer", true, true);
    }
    syncButton(saveBtn, !!derived.actions.save, derived.actions.save ?? "Save this paper", true, true);
    syncButton(retryBtn, !!derived.actions.retry, "Try again", true, true);
    actionsEl.hidden = !(
      derived.actions.undo ||
      derived.actions.show ||
      derived.actions.save ||
      derived.actions.retry
    );

    // Field.
    const field = derived.field;
    let mode: FieldMode = field.mode;
    let add = field.add;
    let placeholder = field.placeholder;
    if (mode === "quiet" && (fieldUserOpen || fieldDirty)) {
      mode = "tall";
      add = true;
      placeholder = PLACEHOLDER;
    }
    fieldSlot.dataset.layout = field.layout;
    dropBig.hidden = field.dropBig === null;
    if (field.dropBig) {
      dropBig.dataset.size = String(field.dropBig.size);
      dropBigText.textContent = field.dropBig.text;
      setIcon(dropBigIcon, "up");
    } else {
      clearIcon(dropBigIcon);
    }
    if (mode === "none") {
      fieldEl.hidden = true;
      fieldQuiet.hidden = true;
      fieldOpen.hidden = true;
      fieldActions.hidden = true;
    } else {
      fieldEl.hidden = false;
      if (mode === "quiet") {
        fieldQuiet.hidden = false;
        quietLabel.textContent = field.quietText;
        fieldOpen.hidden = true;
        fieldActions.hidden = true;
      } else {
        fieldQuiet.hidden = true;
        fieldOpen.hidden = false;
        fieldActions.hidden = !add;
        fieldOpen.setAttribute(
          "class",
          mode === "compact" ? "field-open field-open--compact" : "field-open field-open--tall",
        );
        if (fieldInput.placeholder !== placeholder) fieldInput.placeholder = placeholder;
        fieldInput.rows = mode === "compact" ? 1 : 3;
      }
    }
    const errorText = nonEmpty(state.fieldError);
    const showError = errorText !== null && !(mode === "none" && field.dropBig === null);
    fieldError.hidden = !showError;
    fieldError.textContent = showError ? (errorText as string) : "";
    fieldInput.setAttribute("aria-invalid", showError ? "true" : "false");

    // Drag overlay.
    applyDragVisibility();

    // Live region.
    if (derived.live !== lastLive) {
      lastLive = derived.live;
      live.textContent = derived.live;
    }

    // Hidden state for tests and e2e.
    stateJson.textContent = JSON.stringify(state);
  }

  // ── Project menu ──────────────────────────────────────────────────────────
  let menuOpen = false;
  let menuOptions: HTMLElement[] = [];
  let menuProjects: PanelProject[] = [];
  let menuSignature = "";
  let menuSelected: string | null = null;
  let activeIndex = 0;

  function selectedMenuIndex(): number {
    const index = menuProjects.findIndex((project) => project.id === menuSelected);
    return index >= 0 ? index : 0;
  }

  function setActive(index: number, focus: boolean): void {
    if (menuOptions.length === 0) return;
    const count = menuOptions.length;
    activeIndex = ((index % count) + count) % count;
    for (let i = 0; i < menuOptions.length; i++) {
      menuOptions[i]?.classList.toggle("is-active", i === activeIndex);
    }
    const option = menuOptions[activeIndex];
    if (option && focus) {
      option.focus();
      if (typeof option.scrollIntoView === "function") {
        option.scrollIntoView({ block: "nearest" });
      }
    }
  }

  function openMenu(): void {
    if (menuOptions.length === 0) return;
    menuOpen = true;
    projectMenu.hidden = false;
    projectBtn.setAttribute("aria-expanded", "true");
    setActive(selectedMenuIndex(), true);
  }

  function closeMenu(refocus: boolean): void {
    const wasOpen = menuOpen;
    menuOpen = false;
    projectMenu.hidden = true;
    projectBtn.setAttribute("aria-expanded", "false");
    if (refocus && wasOpen) projectBtn.focus();
  }

  function selectActive(): void {
    const project = menuProjects[activeIndex];
    const same = menuSelected !== null && project?.id === menuSelected;
    closeMenu(true);
    if (project && !same) actions.chooseProject(project.id);
  }

  function optionFromEvent(event: Event): HTMLElement | null {
    const target = event.target;
    if (!(target instanceof Element)) return null;
    const option = target.closest('[role="option"]');
    return option instanceof HTMLElement && projectMenu.contains(option) ? option : null;
  }

  function syncMenu(projects: PanelProject[], selectedId: string | null): void {
    const signature = `${selectedId ?? ""}\u0000${projects
      .map((project) => `${project.id}\u0001${project.title}`)
      .join("\u0002")}`;
    if (signature === menuSignature) return;
    const hadMenuFocus = projectMenu.contains(document.activeElement);
    menuSignature = signature;
    menuSelected = selectedId;
    menuProjects = projects.map((project) => ({ id: project.id, title: project.title }));
    menuOptions = [];
    projectMenu.replaceChildren();
    for (let index = 0; index < menuProjects.length; index++) {
      const project = menuProjects[index];
      if (!project) continue;
      const option = el("div", "menu-option");
      option.setAttribute("role", "option");
      option.id = `project-option-${index}`;
      option.tabIndex = -1;
      option.dataset.id = project.id;
      option.setAttribute("aria-selected", project.id === selectedId ? "true" : "false");
      const mark = el("span", "menu-option-mark");
      if (project.id === selectedId) mark.append(createIcon("menu-check"));
      const label = el("span", "menu-option-label", project.title);
      option.append(mark, label);
      option.addEventListener("mousemove", () => {
        if (menuOpen) setActive(index, false);
      });
      projectMenu.append(option);
      menuOptions.push(option);
    }
    if (menuOpen) {
      if (menuOptions.length === 0) {
        closeMenu(false);
      } else {
        setActive(selectedMenuIndex(), hadMenuFocus);
      }
    }
  }

  projectBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    if (menuOpen) closeMenu(true);
    else openMenu();
  });

  projectBtn.addEventListener("keydown", (event) => {
    if (menuOpen) {
      if (event.key === "Escape") {
        event.preventDefault();
        closeMenu(true);
      }
      return;
    }
    if (
      event.key === "ArrowDown" ||
      event.key === "ArrowUp" ||
      event.key === "Enter" ||
      event.key === " "
    ) {
      event.preventDefault();
      openMenu();
    }
  });

  projectMenu.addEventListener("keydown", (event) => {
    if (!menuOpen) return;
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        setActive(activeIndex + 1, true);
        break;
      case "ArrowUp":
        event.preventDefault();
        setActive(activeIndex - 1, true);
        break;
      case "Home":
        event.preventDefault();
        setActive(0, true);
        break;
      case "End":
        event.preventDefault();
        setActive(menuOptions.length - 1, true);
        break;
      case "Enter":
      case " ":
        event.preventDefault();
        selectActive();
        break;
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        closeMenu(true);
        break;
      case "Tab":
        closeMenu(true);
        break;
      default:
        break;
    }
  });

  projectMenu.addEventListener("click", (event) => {
    const option = optionFromEvent(event);
    if (!option) return;
    const index = menuOptions.indexOf(option);
    if (index < 0) return;
    activeIndex = index;
    selectActive();
  });

  // ── Field ─────────────────────────────────────────────────────────────────
  function submitField(): void {
    const value = fieldInput.value;
    if (!value.trim()) return;
    const wasFocused = document.activeElement === fieldInput;
    actions.paste(value);
    fieldInput.value = "";
    fieldUserOpen = false;
    fieldDirty = false;
    if (lastState) render(lastState);
    if (wasFocused && fieldOpen.hidden && !fieldQuiet.hidden) fieldQuiet.focus();
  }

  fieldQuiet.addEventListener("click", () => {
    fieldUserOpen = true;
    if (lastState) render(lastState);
    fieldInput.focus();
  });

  fieldInput.addEventListener("input", () => {
    fieldDirty = fieldInput.value.trim() !== "";
  });

  fieldInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      submitField();
    } else if (event.key === "Escape" && fieldInput.value === "") {
      event.preventDefault();
      if (lastState && derivePanel(lastState).field.mode === "quiet") {
        fieldUserOpen = false;
        render(lastState);
        fieldQuiet.focus();
      }
    }
  });

  fieldAdd.addEventListener("click", () => submitField());

  // ── Actions ───────────────────────────────────────────────────────────────
  saveBtn.addEventListener("click", () => actions.save());
  retryBtn.addEventListener("click", () => actions.retry());
  undoBtn.addEventListener("click", () => actions.undo());
  showBtn.addEventListener("click", () => actions.show());

  copyBtn.addEventListener("click", () => {
    const text = (citeKey.textContent ?? "").replace(/^@/, "");
    if (!text) return;
    try {
      void navigator.clipboard?.writeText(text).catch(() => {});
    } catch {
      // clipboard not available
    }
    copyBtn.setAttribute("aria-label", "Copied cite key");
    copyBtn.replaceChildren(createIcon("check-ok"));
    if (copiedTimer !== null) clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedTimer = null;
      copyBtn.setAttribute("aria-label", "Copy cite key");
      copyBtn.replaceChildren(createIcon("copy"));
    }, 1200);
  });

  // ── Global paste and drop ─────────────────────────────────────────────────
  function hasFiles(event: DragEvent): boolean {
    const transfer = event.dataTransfer;
    if (!transfer) return false;
    const types = transfer.types;
    let list: string[];
    try {
      list = Array.from(types ?? []);
    } catch {
      list = [];
    }
    if (list.includes("Files")) return true;
    return !!transfer.files && transfer.files.length > 0;
  }

  function onPaste(event: ClipboardEvent): void {
    const target = event.target;
    if (target instanceof Node && (target === fieldInput || fieldInput.contains(target))) {
      fieldUserOpen = true;
      return;
    }
    const data = event.clipboardData;
    if (!data) return;
    const text = data.getData("text/plain") || data.getData("text") || "";
    if (!text.trim()) return;
    event.preventDefault();
    actions.paste(text);
  }

  function onDragEnter(event: DragEvent): void {
    if (!hasFiles(event)) return;
    event.preventDefault();
    dragDepth++;
    applyDragVisibility();
  }

  function onDragOver(event: DragEvent): void {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) {
      try {
        event.dataTransfer.dropEffect = "copy";
      } catch {
        // read-only in some environments
      }
    }
    if (dragDepth === 0) dragDepth = 1;
    applyDragVisibility();
  }

  function onDragLeave(event: DragEvent): void {
    if (!hasFiles(event) && dragDepth === 0) return;
    dragDepth = Math.max(0, dragDepth - 1);
    applyDragVisibility();
  }

  function onDrop(event: DragEvent): void {
    const transfer = event.dataTransfer;
    const files = transfer?.files;
    if (!files || files.length === 0) {
      if (!hasFiles(event)) return;
      event.preventDefault();
      dragDepth = 0;
      applyDragVisibility();
      return;
    }
    event.preventDefault();
    dragDepth = 0;
    applyDragVisibility();
    const file = files[0];
    if (file) actions.dropFile(file);
  }

  function resetDrag(): void {
    dragDepth = 0;
    applyDragVisibility();
  }

  function onDocumentClick(event: Event): void {
    if (!menuOpen) return;
    const target = event.target;
    if (target instanceof Node && rowProject.contains(target)) return;
    closeMenu(false);
  }

  document.addEventListener("paste", onPaste);
  document.addEventListener("dragenter", onDragEnter);
  document.addEventListener("dragover", onDragOver);
  document.addEventListener("dragleave", onDragLeave);
  document.addEventListener("drop", onDrop);
  document.addEventListener("dragend", resetDrag);
  document.addEventListener("click", onDocumentClick);

  function setDragOverlay(visible: boolean): void {
    previewOverlay = visible;
    applyDragVisibility();
  }

  return {
    render,
    setDragOverlay,
    get menuOpen(): boolean {
      return menuOpen;
    },
    destroy(): void {
      document.removeEventListener("paste", onPaste);
      document.removeEventListener("dragenter", onDragEnter);
      document.removeEventListener("dragover", onDragOver);
      document.removeEventListener("dragleave", onDragLeave);
      document.removeEventListener("drop", onDrop);
      document.removeEventListener("dragend", resetDrag);
      document.removeEventListener("click", onDocumentClick);
      for (const timer of spinnerTimers.values()) clearTimeout(timer);
      spinnerTimers.clear();
      if (copiedTimer !== null) clearTimeout(copiedTimer);
    },
  };
}

export interface PanelSessionLike extends PanelActions {
  readonly state: PanelState;
  subscribe(listener: (state: PanelState) => void): () => void;
}

export function mountPanel(host: HTMLElement, session: PanelSessionLike): PanelController {
  const controller = createPanel(host, session);
  controller.render(session.state);
  const unsubscribe = session.subscribe((state) => controller.render(state));
  const destroy = controller.destroy.bind(controller);
  return {
    render: (state) => controller.render(state),
    setDragOverlay: (visible) => controller.setDragOverlay(visible),
    get menuOpen() {
      return controller.menuOpen;
    },
    destroy: () => {
      unsubscribe();
      destroy();
    },
  };
}

// Exposed for tests; not part of the contract.
export const __test = { derivePanel };
