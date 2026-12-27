import { t } from "~/i18n";
import { isMac } from "~/lib/platform";
/**
 * The Notes window (03D, Paper M1Q-0 "Window"): toolbar "Notes — Retrieval
 * Strategies" / "12 notes linked to chapter 3 · 46 in project", the list column
 * (348: search, This chapter | All, cards) and the reading area (640 column:
 * eyebrow "PAPER NOTE · LINKED TO LINE 24", title 28/34, meta, the editable
 * body with the "✓ Highlight on p. 4 · matches the PDF" line, actions).
 *
 * The webview loads the app with `#notes-window=<projectId>[&note=<id>]`
 * (`main.tsx` → `mountNotesWindow`). It follows the main window's cursor via
 * `write://cursor` and sends "Line 24" jumps as `write://reveal`.
 */
import { createEffect, createResource, createSignal, on, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import { ToastHost } from "~/components";
import { adoptCopiedQuote } from "~/features/research/copiedQuote";
import { cursorSync, setCursorSync, setEditorNav, editorNav } from "~/features/write/seams";
import { call, commands, events, inTauri, type NoteListItem } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { projectById, projects, refetchProjects } from "~/shell/stores";
import { KEY_LABELS } from "~/shell/keyboardMap";
import { canQuote, citeNote, insertQuote, openNoteInPdf } from "./actions";
import { ChapterNotesHeader, createChapterNotes } from "./ChapterNotes";
import { NoteBody } from "./NoteBody";
import { PaperHighlights } from "./PaperHighlights";
import { NoteCards } from "./NoteCards";
import { createNoteHead } from "./noteHead";
import { noteDeps, quoteAttribution } from "./noteDeps";
import { createNoteSession } from "./session";
import { listenNotesEvents, type NoteRef } from "./store";
import { notesWindowParams } from "./window";
import s from "./NotesWindow.module.css";

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export type NotesWindowProps = {
  projectId: string;
  initialNote?: string | null;
  /** The chapter file to scope to before any cursor arrives (03D deep link). */
  initialFile?: string | null;
};

const [requested, setRequested] = createSignal<string | null>(null);

export function NotesWindow(props: NotesWindowProps) {
  onMount(() => {
    if (!projects.loaded) void refetchProjects();
  });
  const file = () => {
    const c = cursorSync();
    return c && c.projectId === props.projectId ? c.path : (props.initialFile ?? null);
  };
  const notes = createChapterNotes(() => props.projectId, file);
  const [selected, setSelected] = createSignal<string | null>(props.initialNote ?? null);
  createEffect(
    on(requested, (id) => {
      if (id) setSelected(id);
    }),
  );
  createEffect(() => {
    if (!notes.loaded() || selected()) return;
    const first = notes.items()[0];
    if (first) setSelected(first.id);
  });

  const ref = (): NoteRef | null => {
    const id = selected();
    return id ? { projectId: props.projectId, id } : null;
  };
  const session = createNoteSession(ref);
  const d = () => session.detail();

  const [outline] = createResource(
    () => props.projectId,
    async (pid) => {
      const r = await call(commands.outlineGet(pid));
      return r.ok ? r.data : null;
    },
  );
  const chapter = () => outline()?.chapters.find((c) => c.file === file()) ?? null;
  const project = () => projectById(props.projectId);
  const title = () =>
    `Notes — ${chapter()?.title ?? project()?.short_title ?? project()?.title ?? "Project"}`;
  const subtitle = () => {
    const ch = chapter();
    const all = `${notes.allCount()} in project`;
    return ch
      ? `${plural(notes.chapterCount(), "note")} linked to chapter ${ch.number} · ${all}`
      : plural(notes.allCount(), "note");
  };

  const [attribution] = createResource(
    () => {
      const x = d();
      return x?.highlight && x.item.paper ? { x } : false;
    },
    ({ x }) => quoteAttribution(x, "verify"),
  );

  const { anchorLine, eyebrow, meta } = createNoteHead(d, file);

  const deps = noteDeps({
    projectId: () => props.projectId,
    selfTitle: () => d()?.item.title ?? "",
    openNote: (id) => setSelected(id),
  });

  const jump = (item: NoteListItem) => {
    const a = item.anchor;
    if (a) editorNav.open({ path: a.file, offset: a.offset, flash: true, center: true });
  };

  useScreenReady(() => notes.loaded() && (!selected() || !!session.doc()) && !outline.loading);

  return (
    <div
      class={s.window}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && d() && canQuote(d())) {
          e.preventDefault();
          void insertQuote(d()!);
        }
      }}
    >
      <header class={s.toolbar} data-tauri-drag-region>
        {isMac && <div class={s.lights} data-tauri-drag-region />}
        <div class={s.titles} data-tauri-drag-region>
          <h1 class={s.heading} data-tauri-drag-region>
            {title()}
          </h1>
          <span class={s.subtitle} data-tauri-drag-region>
            {subtitle()}
          </span>
        </div>
      </header>
      <div class={s.body}>
        <aside class={s.listCol}>
          <ChapterNotesHeader notes={notes} variant="window" />
          <div class={s.cards}>
            <NoteCards
              variant="window"
              items={notes.items()}
              selected={selected()}
              file={file()}
              onSelect={(i) => setSelected(i.id)}
              onLine={jump}
            />
          </div>
        </aside>
        <main class={s.reading}>
          <Show when={d()} fallback={<p class={s.empty}>{session.loading() ? "" : "Select a note."}</p>}>
            {(x) => (
              <article class={s.column}>
                <header class={s.noteHead}>
                  <span class={s.eyebrow}>{eyebrow()}</span>
                  <h2 class={s.title}>{x().item.paper?.title ?? x().item.title}</h2>
                  <span class={s.meta}>
                    <Show when={x().item.paper}>
                      <span class={s.key}>@{x().item.paper!.citekey}</span>
                      {" · "}
                    </Show>
                    {meta()}
                  </span>
                </header>
                <NoteBody
                  doc={session.doc()}
                  projectId={() => props.projectId}
                  variant="window"
                  class={s.noteBody}
                  attribution={attribution() ?? null}
                  onChange={(t) => session.edit(t)}
                  completion={deps.completion}
                  interactions={deps.interactions}
                />
                <div class={s.actions}>
                  <Show when={canQuote(x())}>
                    <button type="button" class={s.action} onClick={() => void insertQuote(x())}>
                      {anchorLine() ? `Insert quote at line ${anchorLine()}` : "Insert quote"}{" "}
                      <span class={s.kbd}>{KEY_LABELS.modEnter}</span>
                    </button>
                  </Show>
                  <Show when={x().item.paper}>
                    <button type="button" class={s.action} onClick={() => void citeNote(x())}>
                      {t("research.cite")}
                    </button>
                    <button type="button" class={s.action} onClick={() => openNoteInPdf(x())}>
                      {t("research.openInPDF")}
                    </button>
                  </Show>
                </div>
                <Show when={x().item.kind === "paper" && x().item.paper}>
                  {(p) => <PaperHighlights projectId={props.projectId} citekey={p().citekey} variant="window" />}
                </Show>
              </article>
            )}
          </Show>
        </main>
      </div>
    </div>
  );
}

/** The copied quote source arrives from the main window via `write://quote-copied`. */
export function listenCopiedQuote() {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  void events.writeQuoteCopied.listen((e) => adoptCopiedQuote(e.payload));
}

/** Boot the Notes window webview (`#notes-window=<projectId>[&note=<id>]`). */
export function mountNotesWindow(root: HTMLElement) {
  const params = notesWindowParams();
  if (!params) return;
  const { projectId, noteId } = params;
  listenNotesEvents();
  if (inTauri) {
    void events.writeCursor.listen((e) => {
      const c = e.payload;
      if (c.project_id === projectId) setCursorSync({ projectId, path: c.path, offset: c.offset });
    });
    // The copied quote source from the main window's reader (Issue 11 §4).
    listenCopiedQuote();
    void events.windowNotes.listen((e) => {
      if (e.payload.project_id === projectId && e.payload.open && e.payload.note_id)
        setRequested(e.payload.note_id);
    });
    // "Line 24": the main window opens the chapter and comes to the front.
    setEditorNav({
      open: (t) => {
        if (t.offset === undefined) return;
        void events.writeReveal.emit({
          project_id: projectId,
          path: t.path,
          offset: t.offset,
          flash: !!t.flash,
        });
      },
    });
  }
  return render(
    () => (
      <>
        <NotesWindow projectId={projectId} initialNote={noteId} />
        <ToastHost />
      </>
    ),
    root,
  );
}
