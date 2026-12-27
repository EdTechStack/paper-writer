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
