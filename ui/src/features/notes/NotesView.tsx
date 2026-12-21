/**
 * Notes view (07A, 07B) and All Notes (00H): list column + note editor. The
 * shell toolbar is hidden; both panes draw their own headers in its band.
 */
import { createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { t } from "~/i18n";
import type { NotesFilter, NoteListItem } from "~/ipc/client";
import { registerAction } from "~/shell/actions";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { projectById, projects } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { groupNotes, newNoteKind, sortNotes, type NotesSort } from "./model";
import { NoteEditor, type NoteEditorApi } from "./NoteEditor";
import { NotesList } from "./NotesList";
import { createNoteSession } from "./session";
import {
  cachedListScroll,
  createNote,
  createNotesList,
  emptyQuery,
  rememberedSelection,
  rememberListScroll,
  rememberSelection,
  type NoteRef,
} from "./store";
import s from "./NotesView.module.css";

/** Imperative handle for deep links (07B types a query, picks a note). */
export type NotesViewApi = {
  setSearch: (q: string) => void;
  select: (ref: NoteRef) => void;
  ready: () => boolean;
  items: () => readonly NoteListItem[];
};
const [viewApi, setViewApi] = createSignal<NotesViewApi | null>(null);
export { viewApi as notesViewApi };

export function ProjectNotesView(props: { route: Route }) {
  const pid = () => (props.route.kind === "project" ? props.route.projectId : "");
  return <NotesScreen projectId={pid()} />;
}

export function AllNotesView() {
  return <NotesScreen projectId={null} />;
}

const plural = (n: number, one: string, many = `${one}s`) =>
  `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

function NotesScreen(props: { projectId: string | null }) {
  const all = () => props.projectId === null;
  const scope = () => (all() ? "00H" : `07A:${props.projectId}`);
  const listScope = () => (all() ? `00H:${projectFilter() ?? "*"}` : scope());
  const [filter, setFilter] = createSignal<NotesFilter>("all");
  const [sort, setSort] = createSignal<NotesSort>("recent");
  const [search, setSearch] = createSignal("");
  const [debounced, setDebounced] = createSignal("");
  const [projectFilter, setProjectFilter] = createSignal<string | null>(null);
  let searchInput: HTMLInputElement | undefined;
  let editorApi: NoteEditorApi | undefined;

  let timer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(search, (q) => {
      clearTimeout(timer);
      if (!q.trim()) setDebounced("");
      else timer = setTimeout(() => setDebounced(q), 60);
    }),
  );
  onCleanup(() => clearTimeout(timer));

  const listProject = () => (all() ? projectFilter() : props.projectId);
  const list = createNotesList(listProject, () =>
    emptyQuery({ filter: filter(), search: debounced() || null }),
  );
  const items = () => sortNotes(list.page().items, sort());
  const counts = () => list.page().counts;

  const [selected, setSelected] = createSignal<NoteRef | null>(rememberedSelection(scope()));
  createEffect(on(selected, (r) => rememberSelection(scope(), r)));
  // Keep a valid selection: the first note when nothing (or a vanished note) is selected.
  createEffect(() => {
    if (!list.loaded()) return;
    const sel = selected();
    const its = items();
    if (sel && its.some((i) => i.id === sel.id && i.project_id === sel.projectId)) return;
    if (sel && debounced()) return; // searching: keep the open note even if it doesn't match
    // The first row the list shows (it groups Pinned / This week / Earlier).
    const first = groupNotes(its, !!debounced())[0]?.items[0];
    setSelected(first ? { projectId: first.project_id, id: first.id } : null);
  });

  const session = createNoteSession(selected);

  const newNote = async () => {
    const target = all() ? (projectFilter() ?? projects.list.find((p) => !p.archived)?.id) : props.projectId;
    if (!target) return;
    const d = await createNote(target, { kind: newNoteKind(filter()) });
    if (!d) return;
    setSearch("");
    setSelected({ projectId: target, id: d.item.id });
    // Title selected for typing once the editor shows it.
    setTimeout(() => editorApi?.focusTitle(true), 60);
  };

  onMount(() => {
    const offs = [
      registerAction("search.contextual", () => {
        searchInput?.focus();
        searchInput?.select();
      }),
      registerAction("note.new", () => void newNote()),
    ];
    onCleanup(() => offs.forEach((f) => f()));
  });

  setViewApi({
    setSearch: (q) => {
      setSearch(q);
      setDebounced(q);
    },
    select: (r) => setSelected(r),
    ready: () => list.loaded() && (!selected() || !!session.detail()),
    items,
  });
  onCleanup(() => setViewApi(null));
  useScreenReady(() => list.loaded() && (!selected() || !!session.doc()));

  useToolbar(() => ({ title: all() ? "All Notes" : "Notes", hidden: true }));

  const subtitle = () => {
    const c = counts();
    const label: Record<NotesFilter, string> = {
      all: t("research.allNotes"),
      "on-papers": t("research.onPapers"),
      ideas: t("research.ideas"),
      supervisor: t("research.supervisor"),
    };
    const count: Record<NotesFilter, number> = {
      all: c.all,
      "on-papers": c.on_papers,
      ideas: c.ideas,
      supervisor: c.supervisor,
    };
    const shown =
      filter() === "all"
        ? plural(c.all, "note")
        : `${label[filter()]} · ${count[filter()]} of ${plural(c.all, "note")}`;
    // All Notes: a project filter is named in the subtitle, like a Show filter.
    const pid = all() ? projectFilter() : null;
    const project = pid ? projectById(pid) : undefined;
    const head = project ? `${project.short_title ?? project.title} · ${shown}` : shown;
    const suffix: Record<NotesSort, string | null> = {
      recent: null,
      created: t("research.recentlyCreated").toLowerCase(),
      title: t("research.titleAZ").toLowerCase(),
      paper: t("research.byPaper").toLowerCase(),
    };
    const tail = suffix[sort()];
    return tail ? `${head} · ${tail}` : head;
  };

  return (
    <div class={s.view}>
      <NotesList
        title={all() ? "All Notes" : "Notes"}
        subtitle={list.loaded() ? subtitle() : ""}
        onNew={() => void newNote()}
        search={search()}
        onSearch={setSearch}
        searchPlaceholder={t("research.searchNotes2")}
        searchRef={(el) => (searchInput = el)}
        onSearchKey={(e) => {
          if (e.key === "Enter" && debounced()) {
            e.preventDefault();
            if (e.shiftKey) editorApi?.prevMatch();
            else editorApi?.nextMatch();
          }
        }}
        filter={filter()}
        onFilter={setFilter}
        counts={counts()}
        sort={sort()}
        onSort={setSort}
        projectSection={
          all()
            ? {
                value: projectFilter(),
                options: projects.list
                  .filter((p) => !p.archived)
                  .map((p) => ({ id: p.id, label: p.short_title ?? p.title })),
                onChange: setProjectFilter,
              }
            : undefined
        }
        items={items()}
        selected={selected()?.id ?? null}
        onSelect={(i) => setSelected({ projectId: i.project_id, id: i.id })}
        showProject={all() && !projectFilter()}
        loading={!list.loaded()}
        initialScrollTop={cachedListScroll(listScope())}
        onScrollTop={(top) => rememberListScroll(listScope(), top)}
      />
      <NoteEditor
        session={session}
        search={debounced()}
        showProject={all()}
        onNew={() => void newNote()}
        onOpenNote={(projectId, id) => setSelected({ projectId, id })}
        onGone={() => setSelected(null)}
        api={(a) => (editorApi = a)}
      />
    </div>
  );
}
