/**
 * Notes (Issue 3 §6 + §9): 07A/07B Notes view, 00H All Notes, 03B Notes right
 * pane, 03D Notes window (booted from `main.tsx`), ⌥⌘N New Note.
 */
import { lazy } from "solid-js";
import { toast } from "~/components/Toast";
import { registerRightPane } from "~/features/write/seams";
import { registerAction } from "~/shell/actions";
import { registerView, router } from "~/shell/router";
import { bootstrap, projects } from "~/shell/stores";
import { registerNotesScreens } from "./screens";
import { createNote, listenNotesEvents, rememberSelection } from "./store";
import { installNotesNavCount } from "./navCount";
import { installNotesWindowBridge } from "./window";

const NotesView = lazy(() => import("./NotesView").then((m) => ({ default: m.ProjectNotesView })));
const AllNotes = lazy(() => import("./NotesView").then((m) => ({ default: m.AllNotesView })));
const NotesPane = lazy(() => import("./NotesPane").then((m) => ({ default: m.NotesPane })));

registerView("project:notes", NotesView);
registerView("home:all-notes", AllNotes);
registerRightPane("notes", NotesPane);

/** ⌥⌘N outside the Notes view: create a note in the current project and show it. */
registerAction("note.new", async () => {
  const r = router.current();
  const pid =
    r.kind === "project" || r.kind === "reader"
      ? r.projectId
      : (bootstrap()?.recent_project?.id ?? projects.list.find((p) => !p.archived)?.id);
  if (!pid) {
    toast.show({ title: "Open a project to add a note", tone: "info" });
    return;
  }
  const d = await createNote(pid);
  if (!d) return;
  rememberSelection(`07A:${pid}`, { projectId: pid, id: d.item.id });
  router.navigate({ kind: "project", projectId: pid, view: "notes" });
});

listenNotesEvents();
installNotesWindowBridge();
installNotesNavCount();
registerNotesScreens();

export { notesWindowParams } from "./window";
