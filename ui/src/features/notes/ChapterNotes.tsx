import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
/**
 * Shared by the 03B pane and the 03D window: "Search notes… ⌘F" field and the
 * "This chapter 12 | All 46" scope tabs (Paper KZF-0 / MLR-0), plus the two
 * list queries behind them, and the expanded note's detail.
 */
import { createResource, createSignal, For, type Accessor } from "solid-js";
import { cx } from "~/components";
import { Search } from "~/design/icons";
import type { NoteListItem } from "~/ipc/client";
import { createNotesList, emptyQuery, getNote, notesVersion } from "./store";
import s from "./ChapterNotes.module.css";

export type Scope = "chapter" | "all";

export function createChapterNotes(projectId: Accessor<string | null>, file: Accessor<string | null>) {
  const [scope, setScope] = createSignal<Scope>("chapter");
  const [search, setSearch] = createSignal("");
  const pid = () => projectId() ?? undefined;
  const chapter = createNotesList(pid, () => emptyQuery({ chapter: file() ?? "", search: search() || null }));
  const all = createNotesList(pid, () => emptyQuery({ search: search() || null }));
  const items = (): readonly NoteListItem[] =>
    scope() === "chapter" && file() ? chapter.page().items : all.page().items;
  return {
    scope,
    setScope,
    search,
    setSearch,
    items,
    loaded: () => chapter.loaded() && all.loaded(),
    chapterCount: () => (file() ? chapter.page().counts.this_chapter : 0),
    allCount: () => all.page().counts.all,
  };
}

export type ChapterNotes = ReturnType<typeof createChapterNotes>;

/** Detail of one note (the expanded 03B card, the 03D reading area), refetched on change. */
export function createNoteDetail(ref: Accessor<{ projectId: string; id: string } | null>) {
  const [detail] = createResource(
    () => {
      const r = ref();
      return r ? { ...r, v: notesVersion(r.projectId) } : false;
    },
    ({ projectId, id }) => getNote(projectId, id),
  );
  return () => (detail.loading ? detail.latest : detail()) ?? null;
}

export function ChapterNotesHeader(props: {
  notes: ChapterNotes;
  variant: "pane" | "window";
  searchRef?: (el: HTMLInputElement) => void;
}) {
  const tabs = () =>
    [
      { id: "chapter" as const, label: "This chapter", count: props.notes.chapterCount() },
      { id: "all" as const, label: "All", count: props.notes.allCount() },
    ] as const;
  return (
    <div class={cx(s.header, s[props.variant])}>
      <label class={s.search}>
        <Search size={13} class={s.icon} />
        <input
          ref={props.searchRef}
          class={s.input}
          type="search"
          placeholder={t("research.searchNotes")}
          value={props.notes.search()}
          onInput={(e) => props.notes.setSearch(e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape" && props.notes.search()) {
              e.preventDefault();
              props.notes.setSearch("");
            }
          }}
          spellcheck={false}
          autocomplete="off"
          aria-label={t("research.searchNotes2")}
        />
        {SHORTCUTS["search.contextual"] ? <span class={s.kbd}>{t("research.f", { find: SHORTCUTS["search.contextual"] ?? "" })}</span> : null}
      </label>
      <div class={s.tabs} role="tablist" aria-label={t("research.scope")}>
        <For each={tabs()}>
          {(t) => (
            <button
              type="button"
              role="tab"
              aria-selected={props.notes.scope() === t.id}
              class={cx(s.tab, props.notes.scope() === t.id && s.tabOn)}
              onClick={() => props.notes.setScope(t.id)}
            >
              <span class={s.tabLabel} data-text={t.label}>
                {t.label}
              </span>
              <span class={s.tabCount}>{t.count}</span>
            </button>
          )}
        </For>
      </div>
    </div>
  );
}
