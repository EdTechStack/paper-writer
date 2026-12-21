import { t } from "~/i18n";
/**
 * Notes beside the text (03B, Paper KZE-0): the Manuscript right pane. Header
 * "Notes" + pop-out (Notes window), search, "This chapter | All" tabs, cards.
 * The card whose anchor is on the cursor line (or that is about a paper cited
 * there) is selected and expanded automatically. "Open note" (or a double-click)
 * opens the full note in the pane (03J, `PaneNote`); it stays open while you switch
 * panes. Picking a paper note shows its paper in the Paper pane.
 */
import { createEffect, createMemo, createSignal, on, Show } from "solid-js";
import { IconButton } from "~/components";
import { fadeTo, zoomFrom, zoomTo } from "~/design/motion";
import { PopOut } from "~/design/icons";
import { pinPanePaper } from "~/features/reader";
import { manuscriptApi } from "~/features/write/manuscriptApi";
import { cursorSync, editorNav, openFile, type RightPaneProps } from "~/features/write/seams";
import type { NoteListItem } from "~/ipc/client";
import { useScreenReady } from "~/shell/screens";
import { createChapterNotes, ChapterNotesHeader, createNoteDetail } from "./ChapterNotes";
import { ExpandedNote } from "./ExpandedNote";
import { cardAtCursor } from "./model";
import { NoteCards } from "./NoteCards";
import { PaneNote } from "./PaneNote";
import { insertQuote } from "./actions";
import { openNotesWindow } from "./window";
import s from "./NotesPane.module.css";

/** 03J opened note per project, kept while the user switches right panes. */
const [openedByProject, setOpenedByProject] = createSignal<Record<string, string | null>>({});

export function NotesPane(props: RightPaneProps) {
  const file = () => {
    const f = openFile();
    return f && f.projectId === props.projectId ? f.path : null;
  };
  const notes = createChapterNotes(() => props.projectId, file);
  const [selected, setSelected] = createSignal<string | null>(null);
  const [expanded, setExpanded] = createSignal<string | null>(null);
  /** 03J: the note opened in the pane (double-click), replacing the cards. */
  const opened = () => openedByProject()[props.projectId] ?? null;
  const setOpened = (id: string | null) => setOpenedByProject((m) => ({ ...m, [props.projectId]: id }));
  /** Picking a paper note shows its paper in the Paper pane. */
  const focusPaper = (i: NoteListItem) => {
    if (i.paper) pinPanePaper(props.projectId, { citekey: i.paper.citekey, page: i.paper.page ?? undefined });
  };
  let paneEl!: HTMLDivElement;
  let expandedEl: HTMLElement | undefined;
  /** C5: rect of the card that opened the note (expanded cards grow downward, so its top stays put). */
  let sourceRect: DOMRect | undefined;
  let zoomedFor: string | null = null;

  const expand = (i: NoteListItem, el: HTMLElement) => {
    sourceRect = el.getBoundingClientRect();
    zoomedFor = null;
    setSelected(i.id);
    setExpanded(i.id);
    focusPaper(i);
  };
  const collapse = () => {
    const id = expanded();
    const el = expandedEl;
    const rect = sourceRect;
    zoomedFor = null;
    if (!id || !el || !rect) {
      setExpanded(null);
      return;
    }
    const card = document.querySelector<HTMLElement>(`[data-note="${CSS.escape(id)}"]`);
    const r = card?.getBoundingClientRect();
    const onScreen = !!r && r.bottom > 0 && r.top < window.innerHeight;
    const target = onScreen ? new DOMRect(r.left, r.top, r.width, rect.height) : null;
    const done = () => setExpanded(null);
    if (target) {
      zoomTo(el, target).finished.then(done, done);
    } else {
      // The card scrolled away: no way back into it, so just fade the body.
      fadeTo(el, { opacity: 0 }, "fast").finished.then(done, done);
    }
  };

  // C5: once the fetched body is in the DOM, grow it out of the clicked card.
  createEffect(
    on(
      () => [expanded(), detail()] as const,
      ([id, d]) => {
        const el = expandedEl;
        const rect = sourceRect;
        // Only the click that opened this note zooms; later edits to its body don't.
        if (!id || !d || d.item.id !== id || zoomedFor === id || !el || !rect) return;
        zoomedFor = id;
        queueMicrotask(() => {
          if (el.isConnected) zoomFrom(el, rect);
        });
      },
      { defer: true },
    ),
  );

  /** The editor's text of the open file (for "cited l. 9" and auto-selection). */
  const editorText = createMemo(() => {
    cursorSync();
    const api = manuscriptApi();
    return api && api.projectId === props.projectId && api.openFile() === file()
      ? (api.view()?.state.doc.toString() ?? null)
      : null;
  });

  // Auto-select the card at the cursor (03B).
  createEffect(
    on([cursorSync, notes.items], ([c, items]) => {
      const f = file();
      if (!c || c.projectId !== props.projectId || !f || c.path !== f) return;
      const doc = manuscriptApi()?.view()?.state.doc;
      if (!doc || c.offset > doc.length) return;
      const line = doc.lineAt(c.offset);
      const hit = cardAtCursor(items, f, line.number, line.text);
      if (hit && hit.id !== selected()) {
        const card = document.querySelector<HTMLElement>(`[data-note="${CSS.escape(hit.id)}"]`);
        sourceRect = card?.getBoundingClientRect();
        zoomedFor = null;
        setSelected(hit.id);
        setExpanded(hit.id);
      }
    }),
  );

  const ref = () => {
    const id = expanded();
    return id ? { projectId: props.projectId, id } : null;
  };
  const detail = createNoteDetail(ref);

  const jump = (item: NoteListItem) => {
    const a = item.anchor;
    if (a) editorNav.open({ path: a.file, offset: a.offset, flash: true, center: true });
  };

  useScreenReady(() => notes.loaded() && (!expanded() || !!detail()));

  return (
    <Show
      when={opened()}
      keyed
      fallback={
        <div
          ref={paneEl}
          class={s.pane}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && detail()) {
              e.preventDefault();
              void insertQuote(detail()!);
            }
          }}
        >
          <header class={s.header}>
            <span class={s.title}>{t("research.notes")}</span>
            <IconButton
              class={s.popout}
              variant="plain"
              label={t("research.openInNotesWindow")}
              icon={<PopOut />}
              onClick={() => void openNotesWindow(props.projectId, selected())}
            />
          </header>
          <ChapterNotesHeader notes={notes} variant="pane" />
          <div class={s.list}>
            <NoteCards
              variant="pane"
              items={notes.items()}
              selected={selected()}
              expanded={expanded()}
              file={file()}
              fileText={editorText()}
              onSelect={expand}
              onLine={jump}
              onOpen={(i, el) => {
                sourceRect = el.getBoundingClientRect();
                zoomedFor = null;
                focusPaper(i);
                setSelected(i.id);
                setExpanded(i.id);
                setOpened(i.id);
              }}
              renderExpanded={() => (
                <Show when={detail()}>
                  {(d) => (
                    <div ref={(el) => (expandedEl = el)} class={s.expandedBody}>
                      <ExpandedNote detail={d()} variant="card" onCollapse={collapse} />
                    </div>
                  )}
                </Show>
              )}
            />
          </div>
        </div>
      }
    >
      {(id) => (
        <PaneNote
          projectId={props.projectId}
          noteId={id}
          file={file()}
          onBack={() => setOpened(null)}
          onOpenNote={(other) => {
            setSelected(other);
            setExpanded(other);
            setOpened(other);
          }}
        />
      )}
    </Show>
  );
}
