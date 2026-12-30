/**
 * Handle on the mounted Manuscript view for deep links (`registerScreen`) and
 * tests: open a file, step through the file history, set the pane, reveal a
 * target, read the editor view. Issue 2b: one file at a time (no tabs).
 */
import { createSignal, type Accessor } from "solid-js";
import type { EditorView } from "@codemirror/view";
import type { PaneSelection } from "./model";
import type { EditorTarget } from "./seams";

export type ManuscriptApi = {
  projectId: string;
  /** History/split/pane restored from the saved UI state. */
  ready: Accessor<boolean>;
  /** Show `path` in the editor (pushes it onto the file history). */
  open: (path: string) => void;
  /** The file shown in the editor area. */
  openFile: Accessor<string | null>;
  back: () => void;
  forward: () => void;
  setPane: (pane: PaneSelection) => void;
  reveal: (target: EditorTarget) => void;
  view: Accessor<EditorView | undefined>;
  markEdited: (path: string, at: number) => void;
  /** The file is open and loaded into an editor model. */
  fileLoaded: (path: string) => boolean;
  /** Close the open file (the editor shows "No file open"; deep links 19A-none). */
  closeFile: () => void;
  /** Open the document bar's Add menu (deep links 19A…); true puts the cursor in the search field. */
  openAddMenu: (focusSearch: boolean) => void;
};

const [api, setApi] = createSignal<ManuscriptApi | null>(null);
export { api as manuscriptApi };
export function setManuscriptApi(a: ManuscriptApi | null) {
  setApi(a);
}

/** Resolves once a Manuscript view for `projectId` is mounted (deep links). */
export function whenManuscript(projectId: string, timeoutMs = 8000): Promise<ManuscriptApi | null> {
  const start = performance.now();
  return new Promise((resolve) => {
    const check = () => {
      const a = api();
      if (a && a.projectId === projectId && a.ready()) resolve(a);
      else if (performance.now() - start > timeoutMs) resolve(null);
      else setTimeout(check, 16);
    };
    check();
  });
}
