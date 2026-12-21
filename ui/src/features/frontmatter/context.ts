import type { Accessor } from "solid-js";
import type { FrontMatterStore } from "./store";

/** What every 04A row needs from the view (passed as a prop, no global state). */
export type FormContext = {
  projectId: string;
  store: FrontMatterStore;
  /** A field got (key) or lost (`null`) focus: drives the preview overlay. */
  onFocusField: (key: string | null) => void;
  /** Rows register their focus target so click-to-field can focus + flash them. */
  registerField: (key: string, el: HTMLElement) => void;
  /** Field currently flashing after a click on the page. */
  flashKey: Accessor<string | null>;
  /** Document Parts row highlighted after a click on one of its pages (§B8). */
  highlightKeys: Accessor<readonly string[]>;
  /** "pp. 1–47" for the Main text row (from `engine_document_info`). */
  mainTextPages: Accessor<string>;
  /** Switch Form | source and put the cursor/scroll at a value's offset (LaTeX "Edit in source"). */
  openSource: (offset?: number | null) => void;
};
