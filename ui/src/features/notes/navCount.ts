/** Sidebar "Notes 46" (project mode): the open project's note count, kept current on `notes://changed`. */
import { createEffect, createRoot, on } from "solid-js";
import { call, commands } from "~/ipc/client";
import { setProjectNav } from "~/shell/projectNav";
import { router } from "~/shell/router";
import { emptyQuery, notesVersion } from "./store";

let installed = false;

export function installNotesNavCount() {
  if (installed) return;
  installed = true;
  createRoot(() => {
    const pid = () => {
      const r = router.current();
      return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
    };
    createEffect(
      on([pid, () => notesVersion(pid())], async ([p]) => {
        if (!p) return;
        const r = await call(commands.notesList(p, emptyQuery()));
        if (r.ok && pid() === p) setProjectNav("counts", "notes", r.data.counts.all);
      }),
    );
  });
}
