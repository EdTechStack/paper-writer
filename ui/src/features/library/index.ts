/**
 * Library feature (Issue 3 §2.3 + §3): 01A–01H, 00G All Papers, sidebar
 * COLLECTIONS + Library/Reading/Citations counts, Add Paper (01C) and Zotero
 * (01F) sheets, drop + paste imports. Imported once at startup (`main.tsx`).
 *
 * Other features open the Add Paper sheet with `openAddPaper(prefill)` from
 * `~/features/research` (dispatches `library.add-paper`); Zotero: `openZoteroImport`.
 */
import { createEffect, createRoot, on } from "solid-js";
import { registerAction } from "~/shell/actions";
import { registerOverlay } from "~/shell/slots";
import { projectNavHandlers, setProjectNav } from "~/shell/projectNav";
import { registerView, router } from "~/shell/router";
import { bootstrap, projects } from "~/shell/stores";
import { takeAddPaperPrefill } from "~/features/research";
import { AddPaperSheet } from "./AddPaperSheet";
import { CollectionOverlays, openCollectionMenu, openNewCollection } from "./collections";
import { AllPapersView, LibraryView } from "./LibraryView";
import { openAddPaper, openZoteroImport } from "./requests";
import { ZoteroSheet } from "./ZoteroSheet";
import { clearNav, listenLibraryEvents, refreshNav } from "./store";
import "./screens";

export { openZoteroImport } from "./requests";

registerView("project:library", LibraryView);
registerView("home:all-papers", AllPapersView);
registerOverlay("library-add-paper", AddPaperSheet);
registerOverlay("library-zotero", ZoteroSheet);
registerOverlay("library-collections", CollectionOverlays);

/** Project of the current route (project views, reader). */
function routeProject(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

function defaultProject(): string | undefined {
  return routeProject() ?? bootstrap()?.recent_project?.id ?? projects.list.find((p) => !p.archived && p.engine === "typst")?.id;
}

// ⇧⌘A, menu, and `openAddPaper(prefill)` from `~/features/research` (quick fix "Add to refs.bib…", Citations).
registerAction("library.add-paper", () => {
  const pre = takeAddPaperPrefill();
  const pid = pre?.projectId ?? routeProject() ?? undefined;
  openAddPaper({ projectId: pid, query: pre?.query, citekey: pre?.citekey });
});
registerAction("library.import-zotero", () => {
  const pid = defaultProject();
  if (pid) openZoteroImport(pid);
});

projectNavHandlers.onCollectionMenu = (id, e) => {
  const pid = routeProject();
  if (pid) openCollectionMenu(pid, id, e);
};
projectNavHandlers.onNewCollection = (anchor) => {
  const pid = routeProject();
  if (pid) openNewCollection(pid, anchor);
};
// A collection click outside the Library opens the Library filtered by it.
projectNavHandlers.onCollection = () => {
  const r = router.current();
  if (r.kind === "project" && r.view !== "library") router.navigate({ kind: "project", projectId: r.projectId, view: "library" });
};

// Sidebar counts (Library 128 · Reading 3 · Citations 64) + COLLECTIONS of the open project.
createRoot(() => {
  listenLibraryEvents();
  createEffect(
    on(routeProject, (pid, prev) => {
      if (pid === prev) return;
      if (!pid) {
        clearNav();
        return;
      }
      if (prev) {
        setProjectNav("collection", null);
        setProjectNav("collections", []);
        setProjectNav("counts", (c) => ({ ...c, library: null, reading: null, citations: null }));
      }
      void refreshNav(pid);
    }),
  );
});
