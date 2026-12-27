/**
 * Seam between the extension's brain (`session.ts`, slice `reader`) and its look (`panel/`, slice `panel`).
 * The panel draws exactly one `PanelState` and calls `PanelActions`; it never talks to the browser or the helper.
 */
import type { ItemState, PanelProject } from "./protocol";

/** Is the app there? */
export type AppLink =
  | "connecting"
  | "running"
  /** Saving works; the app adds the papers when it opens next. */
  | "closed"
  /** "Open Paper Writer once, then try again." */
  | "not-found"
  /** "Restart your browser to finish the update." */
  | "wrong-version";

/** What the page, the PDF tab or the drop field gave us. */
export interface FoundPaper {
  title: string | null;
  authors: string[];
  year: number | null;
  /** The page names a DOI, an arXiv id or enough of its own data for an entry. */
  hasEntry: boolean;
  /**
   * `linked`: the page names a PDF. `open`: this tab shows the PDF. `dropped`: the user gave it.
   * `none`: opening the PDF in the browser adds it by itself.
   */
  pdf: "none" | "linked" | "open" | "dropped";
  /** The open PDF was matched to the paper looked at before. */
  joined: boolean;
}

/** Bytes of the PDF fetched by the panel so far, and its length when known. */
export interface PdfProgress {
  done: number;
  total: number | null;
}

export type PanelView =
  /** "Page is still loading". */
  | { kind: "loading" }
  /** No paper on this page. The field works alone. */
  | { kind: "none" }
  /** A paper, not saved. */
  | { kind: "found"; paper: FoundPaper }
  /** On its way: `item` says what arrived already. `pdf_progress` is null for the in-page fetch. */
  | {
      kind: "saving";
      paper: FoundPaper;
      item: ItemState | null;
      pdf_progress: PdfProgress | null;
    }
  /** Saved, already there, waiting for the app, or undone (`item.phase`, `item.outcome`, `item.entry`, `item.pdf`). */
  | { kind: "saved"; paper: FoundPaper; item: ItemState }
  | { kind: "failed"; paper: FoundPaper; message: string };

export interface PanelState {
  app: AppLink;
  view: PanelView;
  projects: PanelProject[];
  /** Where the next paper goes. Empty list and `null`: "Make a project in Paper Writer first". */
  project: string | null;
  /** The last thing dropped or pasted could not be used ("This is not a PDF"). Gone with the next action. */
  fieldError: string | null;
}

export interface PanelActions {
  save(): void;
  retry(): void;
  undo(): void;
  /** Not saved yet: where it will go. Saved: moves the paper. */
  chooseProject(id: string): void;
  dropFile(file: File): void;
  paste(text: string): void;
  /** Also "Open Paper Writer". */
  show(): void;
}

export interface PanelSession extends PanelActions {
  readonly state: PanelState;
  /** Calls `listener` after every change; returns the way to stop. */
  subscribe(listener: (state: PanelState) => void): () => void;
}
