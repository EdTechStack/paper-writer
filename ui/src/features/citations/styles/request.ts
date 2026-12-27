/** Open/close the one citation style sheet (overlay host in `CitationStyleSheet`). */
import { createSignal } from "solid-js";

export type CitationStyleSheetRequest =
  | {
      kind: "document";
      projectId: string;
      /** Pointed row for deep links (18A IEEE, 18B APA). */
      previewId?: string | null;
      /** Overrides from deep links until the backend command supplies them. */
      locked?: boolean;
      templateName?: string;
    }
  | { kind: "default"; current?: string | null };

const [request, setRequest] = createSignal<CitationStyleSheetRequest | null>(null);
export { request as citationStyleSheetRequest };

export function openCitationStyleSheet(req: CitationStyleSheetRequest) {
  setRequest(req);
}

export function closeCitationStyleSheet() {
  setRequest(null);
}

/** Bumped after a style change or Undo so Document Settings reloads its row. */
const [citationStyleRevision, setCitationStyleRevision] = createSignal(0);
export { citationStyleRevision };

export function bumpCitationStyle() {
  setCitationStyleRevision((n) => n + 1);
}

export function resetCitationStyleRevisionForTests() {
  setCitationStyleRevision(0);
}
