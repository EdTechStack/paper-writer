/**
 * Light handles shared by the Folder pane (lazy chunk), the file viewer and the
 * 03F deep link: the mounted pane's imperative API, and the most recently
 * opened `.typ` file per project ("Insert as figure" target).
 */
import { createRoot, createSignal, on, createEffect, type Accessor } from "solid-js";
import { openFile } from "~/features/write/seams";

export type FolderApi = {
  projectId: string;
  /** The tree has loaded (or failed). */
  ready: Accessor<boolean>;
  select: (path: string | null) => void;
  /** Open the context menu for `path` (`null` = the project root) at a viewport point (default: below the row). */
  openMenu: (path: string | null, at?: { x: number; y: number }) => void;
  /** Row element of a visible entry. */
  row: (path: string) => HTMLElement | undefined;
};

const [api, setApi] = createSignal<FolderApi | null>(null);
export { api as folderApi };
export function setFolderApi(a: FolderApi | null) {
  setApi(a);
}

// ── Last opened .typ file ────────────────────────────────────────────────────

const lastTyp = new Map<string, string>();

/** The `.typ` file most recently shown in the editor for `projectId`. */
export function lastTypFile(projectId: string): string | null {
  return lastTyp.get(projectId) ?? null;
}

/** Track `openFile` (call once at boot). */
export function trackLastTypFile() {
  createRoot(() => {
    createEffect(
      on(openFile, (f) => {
        if (f && f.path.toLowerCase().endsWith(".typ")) lastTyp.set(f.projectId, f.path);
      }),
    );
  });
}

/** Test hook. */
export function setLastTypFileForTests(projectId: string, path: string | null) {
  if (path) lastTyp.set(projectId, path);
  else lastTyp.delete(projectId);
}
