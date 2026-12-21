/**
 * Open the Library sheets from anywhere (toolbar, empty state, menu actions,
 * diagnostics "Add to refs.bib…", deep links). The sheets are always-mounted
 * overlays that read these signals.
 */
import { createSignal } from "solid-js";
import type { ImportScan, LookupResult } from "~/ipc/client";

export type AddPaperOpen = {
  /** Target project; `undefined` (All Papers) = a project picker preselected to the last opened project. */
  projectId?: string;
  /** Prefill of the big field (DOI, arXiv link, title, or a missing cite key). */
  query?: string;
  /** Cite key to keep (an unknown `@key` from the manuscript, "Add to refs.bib…"). */
  citekey?: string;
  /** Preselected collection id (default: the sidebar's selected collection, else the last used). */
  collection?: string | null;
  /** Deep links: show this lookup result instead of asking the resolvers. */
  result?: LookupResult;
};

const [addPaper, setAddPaper] = createSignal<AddPaperOpen | null>(null);
export { addPaper };

/** 01C Add Paper sheet. */
export function openAddPaper(req: AddPaperOpen = {}) {
  setAddPaper({ ...req });
}
export function closeAddPaper() {
  setAddPaper(null);
}

/** `deselect`: collection ids that start unchecked (deep links). */
export type ZoteroRequest = { projectId: string; scan?: ImportScan; deselect?: string[] };
const [zotero, setZotero] = createSignal<ZoteroRequest | null>(null);
export { zotero };

/** 01F Import from Zotero sheet. */
export function openZoteroImport(projectId: string, scan?: ImportScan, deselect?: string[]) {
  setAddPaper(null);
  setZotero({ projectId, scan, deselect });
}
export function closeZoteroImport() {
  setZotero(null);
}
