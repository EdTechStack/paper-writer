/**
 * Deep links for the Notes artboards:
 *   07A  Notes view, "Sequence vs. token retrieval" open
 *   07B  the same with the search "granularity" (3 notes, "1 of 2 matches")
 *   03B  Manuscript chapter 3, cursor after `@asa` on line 24, Notes pane with the
 *        card at the cursor expanded
 *   03J  03B, then the Abernathy note opened in the pane (double-click on its card)
 *   03D  the Notes window rendered in the main webview (full 1520×930 frame;
 *        `--snapshot` can't capture the second window)
 *   00H  All Notes (home), "Sequence vs. token retrieval" open
 */
import { createSignal, lazy, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { whenManuscript } from "~/features/write/manuscriptApi";
import { writeSession } from "~/features/write/session";
import { call, commands } from "~/ipc/client";
import { registerOverlay } from "~/shell/slots";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import type { NotesViewApi } from "./NotesView";
import s from "./screens.module.css";

const CHAPTER = "chapters/03-retrieval.typ";
const OPEN_NOTE = "Sequence vs. token retrieval";
const PAPER = "abernathy2020selecting";

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function until(cond: () => boolean, timeoutMs: number) {
  const start = performance.now();
  while (!cond() && performance.now() - start < timeoutMs) await sleep(32);
  return cond();
}

async function notesApi(): Promise<NotesViewApi | null> {
  const { notesViewApi } = await import("./NotesView");
  await until(() => !!notesViewApi()?.ready(), 8000);
  return notesViewApi();
}

async function selectByTitle(api: NotesViewApi, title: string) {
  await until(() => api.items().length > 0, 4000);
  const hit = api.items().find((i) => i.title === title);
  if (hit) api.select({ projectId: hit.project_id, id: hit.id });
  await sleep(50);
  await until(() => api.ready(), 4000);
}

const notesRoute = (ctx: ScreenContext) => ({
  kind: "project" as const,
  projectId: ctx.mainProject?.id ?? "demo",
  view: "notes" as const,
});

// ── 03D host ────────────────────────────────────────────────────────────────

const [windowScreen, setWindowScreen] = createSignal<{ projectId: string; note: string | null } | null>(null);
const NotesWindow = lazy(() => import("./NotesWindow").then((m) => ({ default: m.NotesWindow })));

function WindowScreenHost() {
  return (
    <Show when={windowScreen()} keyed>
      {(w) => (
        <Portal>
          <div class={s.windowScreen}>
            <div class={s.windowFrame}>
              <NotesWindow projectId={w.projectId} initialNote={w.note} initialFile={CHAPTER} />
            </div>
          </div>
        </Portal>
      )}
    </Show>
  );
}

/** The demo's Abernathy paper note in chapter 3 (03B/03D). */
async function chapterNote(projectId: string): Promise<string | null> {
  const r = await call(
    commands.notesList(projectId, { filter: "all", search: null, chapter: CHAPTER, paper: null }),
  );
  if (!r.ok) return null;
  return (
    (
      r.data.items.find((i) => i.paper?.citekey === PAPER && i.anchor) ??
      r.data.items.find((i) => i.paper?.citekey === PAPER) ??
      r.data.items[0]
    )?.id ?? null
  );
}

/** 03B/03J: chapter 3 with the Notes pane, cursor after `@asa` on line 24. */
async function setupNotesPane(ctx: ScreenContext) {
  const pid = ctx.mainProject?.id;
  const api = pid ? await whenManuscript(pid) : null;
  if (!api || !pid) return;
  api.setPane("notes");
  api.open("main.typ");
  api.open(CHAPTER);
  await until(() => api.fileLoaded(CHAPTER) && !!api.view(), 8000);
  await until(() => !!writeSession(pid).compile(), 8000);
  const view = api.view();
  if (view && view.state.doc.lines >= 24) {
    const line = view.state.doc.line(24);
    const i = line.text.indexOf("@asa");
    api.reveal({ path: CHAPTER, offset: i >= 0 ? line.from + i + 4 : line.to, center: false });
  }
  await sleep(400);
}

export function registerNotesScreens() {
  registerOverlay("notes-window-screen", WindowScreenHost);

  registerScreen("07A", {
    description: "Notes: “Sequence vs. token retrieval” open",
    route: notesRoute,
    setup: async () => {
      const api = await notesApi();
      if (api) await selectByTitle(api, OPEN_NOTE);
    },
  });

  registerScreen("07B", {
    description: "Notes search: “granularity”, the open note shows its matches",
    route: notesRoute,
    setup: async () => {
      const api = await notesApi();
      if (!api) return;
      await selectByTitle(api, OPEN_NOTE);
      api.setSearch("granularity");
      await sleep(150);
      await until(() => api.ready(), 4000);
      const input = document.querySelector<HTMLInputElement>('input[aria-label="Search notes"]');
      input?.focus();
      input?.setSelectionRange(input.value.length, input.value.length);
    },
  });

  registerScreen("00H", {
    description: "All Notes (home): notes of all projects, “Sequence vs. token retrieval” open",
    route: { kind: "home", filter: "all-notes" },
    setup: async () => {
      const api = await notesApi();
      if (api) await selectByTitle(api, OPEN_NOTE);
    },
  });

  registerScreen("03B", {
    description:
      "Manuscript chapter 3 with the Notes pane; cursor after @asa on line 24 selects the Abernathy note",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
    setup: (ctx) => setupNotesPane(ctx),
  });

  registerScreen("03J", {
    description: "Manuscript chapter 3, the Abernathy paper note opened in the Notes pane (double-click)",
    route: (ctx) => ({ kind: "project", projectId: ctx.mainProject?.id ?? "demo", view: "manuscript" }),
    setup: async (ctx) => {
      await setupNotesPane(ctx);
      const pid = ctx.mainProject?.id;
      const id = pid ? await chapterNote(pid) : null;
      await until(() => !!document.querySelector(`[data-note="${id}"]`), 4000);
      document
        .querySelector(`[data-note="${id}"]`)
        ?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      await sleep(300);
    },
  });

  registerScreen("03D", {
    description: "Notes window (03D) rendered in the main webview at full window size",
    route: notesRoute,
    setup: async (ctx) => {
      const pid = ctx.mainProject?.id;
      if (!pid) return;
      const note = await chapterNote(pid);
      setWindowScreen({ projectId: pid, note });
      await sleep(300);
    },
  });
}

// ── 07S states ─────────────────────────────────────────────────────────────

/** A demo project with no notes at all (the empty Notes state). */
function notesEmptyRoute(ctx: ScreenContext) {
  return {
    kind: "project" as const,
    projectId: ctx.projects.find((p) => p.title === "Exposé: Adaptive Retrieval")?.id ?? ctx.mainProject?.id ?? "demo",
    view: "notes" as const,
  };
}

registerScreen("07S-notes-empty", {
  description: "States: Notes — empty (No notes yet)",
  route: notesEmptyRoute,
  setup: async () => {
    await notesApi();
  },
});

registerScreen("07S-notes-no-results", {
  description: "States: Notes — no search results for “critique tokens”",
  route: notesRoute,
  setup: async () => {
    const api = await notesApi();
    api?.setSearch("critique tokens");
    await sleep(200);
  },
});
