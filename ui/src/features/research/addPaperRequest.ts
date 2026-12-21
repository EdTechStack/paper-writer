/**
 * Contract between features that open the Add Paper sheet (01C) and the sheet
 * itself (owned by `features/library`, slice `library-ui`). The editor quick fix
 * "Add to refs.bib…" (unknown cite key), the Citations view and ⇧⌘A go through
 * here, like `openNewProject` for the New Project sheet.
 *
 * The sheet registers the `library.add-paper` action and calls
 * `takeAddPaperPrefill()` when it opens: `citekey` is preserved as the new
 * paper's key (`AddPaperRequest.citekey`), `query` prefills the big field.
 */
import { createSignal } from "solid-js";
import { dispatch } from "~/shell/actions";

export type AddPaperPrefill = {
  /** Library the paper is added to (default: the current project). */
  projectId?: string;
  /** Text for the "Paste a DOI, arXiv link or title" field. */
  query?: string;
  /** Cite key to keep (an unknown `@key` from the manuscript). */
  citekey?: string;
};

const [pending, setPending] = createSignal<AddPaperPrefill | null>(null);

/** The prefill waiting for the sheet (reactive; `null` once taken). */
export { pending as addPaperRequest };

/** Open the Add Paper sheet, optionally prefilled. */
export function openAddPaper(prefill?: AddPaperPrefill) {
  setPending(prefill ?? null);
  dispatch("library.add-paper");
}

/** Called by the sheet when it opens: returns and clears the pending prefill. */
export function takeAddPaperPrefill(): AddPaperPrefill | null {
  const p = pending();
  setPending(null);
  return p;
}
