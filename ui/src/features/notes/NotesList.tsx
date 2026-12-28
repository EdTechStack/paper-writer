import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
/**
 * The notes list column (07A, 07B, 00H; Paper JU2-0 / QQ6-0 / YMU-0): one 52 px
 * header with title + subtitle, the filter & sort button and a 150 px search
 * field, then PINNED / THIS WEEK / EARLIER groups ("3 NOTES" while searching).
 * The search field and filter no longer sit inside the scrolling list.
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import {
  Button,
  cx,
  FilterSortButton,
  type FilterSortOption,
  type FilterSortSection,
} from "~/components";
import { ClearX, Notes, PaperRef, Plus, Search } from "~/design/icons";
import { flip } from "~/design/motion";
import { TypeOut } from "~/components/TypeOut";
import type { NoteListItem, NotesCounts, NotesFilter } from "~/ipc/client";
import { now, projectById } from "~/shell/stores";
import {
  chapterChip,
  groupNotes,
  kindChip,
  listTime,
  projectLabel,
  splitMatches,
  type NotesSort,
} from "./model";
import s from "./NotesList.module.css";

export type NotesListProps = {
  title: string;
  subtitle: string;
  onNew: () => void;
  search: string;
  onSearch: (q: string) => void;
  searchPlaceholder: string;
  searchRef?: (el: HTMLInputElement) => void;
  filter: NotesFilter;
  onFilter: (f: NotesFilter) => void;
  counts: NotesCounts;
  sort: NotesSort;
  onSort: (s: NotesSort) => void;
  /** 00H: the "Project" section at the end of the filter menu. */
  projectSection?: {
    value: string | null;
    options: readonly { id: string; label: string }[];
    onChange: (id: string | null) => void;
  };
  items: readonly NoteListItem[];
  selected: string | null;
  onSelect: (item: NoteListItem) => void;
  /** 00H: project eyebrow on every item. */
  showProject?: boolean;
  /** Enter / ⇧Enter in the search field (07B match cycling). */
  onSearchKey?: (e: KeyboardEvent) => void;
  /** The list is still loading: never show the empty state (owner review 4). */
  loading?: boolean;
  /** Scroll offset to restore on mount (kept on back, owner review 4). */
  initialScrollTop?: number;
  onScrollTop?: (top: number) => void;
};

export function Highlighted(props: { text: string; ranges: readonly number[][]; class?: string }) {
  return (
    <For each={splitMatches(props.text, props.ranges)}>
      {(seg) => (seg.match ? <mark class={cx(s.match, props.class)}>{seg.text}</mark> : seg.text)}
    </For>
  );
}

export function NotesList(props: NotesListProps) {
  const searching = () => props.search.trim().length > 0;
  // B1/B3: the rendered rows lag one frame behind the props so `flip` can
  // measure the old layout before the new rows (filter, sort, search) land.
  const [items, setItems] = createSignal<readonly NoteListItem[]>(props.items);
  let seeded = false;
  let listEl: HTMLDivElement | undefined;
  createEffect(
    on(
      () => props.items,
      (next) => {
        if (!seeded) {
          seeded = true;
          setItems(next);
          return;
        }
        if (!listEl) {
          setItems(next);
          return;
        }
        void flip(listEl, () => {
          setItems(next);
        }, { ghost: true });
      },
    ),
  );
  const groups = createMemo(() => groupNotes(items(), searching()));
  const showOptions = (): FilterSortOption[] => [
    { value: "all", label: t("research.allNotes"), count: props.counts.all },
    { value: "on-papers", label: t("research.onPapers"), count: props.counts.on_papers },
    { value: "ideas", label: t("research.ideas"), count: props.counts.ideas },
    { value: "supervisor", label: t("research.supervisor"), count: props.counts.supervisor },
  ];
  const sections = (): FilterSortSection[] => [
    {
      id: "show",
      label: t("research.show"),
      value: props.filter,
      options: showOptions(),
      onChange: (v: string) => props.onFilter(v as NotesFilter),
    },
    {
      id: "sort",
      label: t("research.sortBy"),
      value: props.sort,
      options: [
        { value: "recent", label: t("research.recentlyEdited") },
        { value: "created", label: t("research.recentlyCreated") },
        { value: "title", label: t("research.titleAZ") },
        { value: "paper", label: t("research.byPaper") },
      ],
      onChange: (v: string) => props.onSort(v as NotesSort),
    },
    ...(props.projectSection
      ? [
          {
            id: "project",
            label: t("research.project"),
            value: props.projectSection.value ?? "all",
            options: [
              { value: "all", label: t("research.allProjects") },
              ...props.projectSection.options.map((o) => ({ value: o.id, label: o.label })),
            ],
            onChange: (v: string) => props.projectSection?.onChange(v === "all" ? null : v),
          },
        ]
      : []),
  ];

  let input: HTMLInputElement | undefined;
  onMount(() => {
    if (!listEl) return;
    const top = props.initialScrollTop ?? 0;
    if (top) queueMicrotask(() => (listEl!.scrollTop = top));
    const onScroll = () => props.onScrollTop?.(listEl!.scrollTop);
    listEl.addEventListener("scroll", onScroll, { passive: true });
    onCleanup(() => listEl?.removeEventListener("scroll", onScroll));
  });
  return (
    <div class={s.column}>
      <header class={s.header}>
        <div class={s.heading}>
          <h1 class={s.title}>{props.title}</h1>
          <TypeOut class={s.subtitle} text={props.subtitle} />
        </div>
        <div class={s.headerTools}>
          <FilterSortButton
            sections={sections()}
            label={t("research.filterSort")}
            active={props.filter !== "all" || !!props.projectSection?.value}
          />
          <label class={cx(s.search, searching() && s.searchActive)}>
            <Search class={s.searchIcon} />
            <input
              ref={(el) => {
                input = el;
                props.searchRef?.(el);
              }}
              class={s.searchInput}
              type="search"
              placeholder={props.searchPlaceholder}
              value={props.search}
              onInput={(e) => props.onSearch(e.currentTarget.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape" && props.search) {
                  e.preventDefault();
                  props.onSearch("");
                  return;
                }
                props.onSearchKey?.(e);
              }}
              spellcheck={false}
              autocomplete="off"
              aria-label={props.searchPlaceholder}
            />
            <Show when={searching()} fallback={<Show when={SHORTCUTS["search.contextual"]}>{(find) => <span class={s.kbd}>{t("research.f", { find: find() })}</span>}</Show>} >
              <button
                type="button"
                class={s.clear}
                aria-label={t("research.clearSearch")}
                onClick={() => {
                  props.onSearch("");
                  input?.focus();
                }}
              >
                <ClearX />
              </button>
            </Show>
          </label>
        </div>
      </header>
      <div ref={listEl} class={s.list} role="listbox" aria-label={t("research.notes")}>
        <For each={groups()}>
          {(g, gi) => (
            <section class={s.group} role="group">
              <h2 role="presentation" class={cx(s.groupLabel, gi() > 0 && s.groupLabelGap)}>{g.label}</h2>
              <For each={g.items}>
                {(item, i) => {
                  const selected = () => item.id === props.selected;
                  const nextSelected = () => g.items[i() + 1]?.id === props.selected;
                  const last = () => i() === g.items.length - 1;
                  return (
                    <NoteRow
                      item={item}
                      selected={selected()}
                      divider={!selected() && !nextSelected() && !last()}
                      showProject={props.showProject}
                      onSelect={() => props.onSelect(item)}
                    />
                  );
                }}
              </For>
            </section>
          )}
        </For>
        <Show when={!props.loading && items().length === 0}>
          <div class={s.emptyState} role="presentation">
            <Show
              when={searching()}
              fallback={
                <>
                  <div class={s.emptyIcon} aria-hidden="true">
                    <Notes size={18} />
                  </div>
                  <Show
                    when={SHORTCUTS["reader.note"]?.split(" / ")[0]}
                    fallback={<p class={s.emptyText}>{t("notes.emptyPlain")}</p>}
                  >
                    {(noteKey) => <p class={s.emptyText}>{t("notes.empty", { note: noteKey() })}</p>}
                  </Show>
                  <Button variant="primary" size={30} icon={<Plus />} onClick={props.onNew}>
                    {t("research.newNote")}
                  </Button>
                  <Show when={SHORTCUTS["note.new"]}>{(key) => <p class={s.emptyHint}>{t("notes.newNoteHint", { newNote: key() })}</p>}</Show>
                </>
              }
            >
              <p class={s.emptyText}>{t("notes.noResults")}</p>
              <Button variant="link" onClick={() => props.onSearch("")}>
                {t("research.clearSearch")}
              </Button>
            </Show>
          </div>
        </Show>
      </div>
    </div>
  );
}

function NoteRow(props: {
  item: NoteListItem;
  selected: boolean;
  divider: boolean;
  showProject?: boolean;
  onSelect: () => void;
}) {
  const chip = () => kindChip(props.item);
  const ch = () => chapterChip(props.item.anchor);
  return (
    <div
      role="option"
      aria-selected={props.selected}
      tabIndex={props.selected ? 0 : -1}
      data-note={props.item.id}
      data-flip-key={props.item.id}
      class={cx(s.item, props.selected && s.selected, props.divider && s.divider)}
      onClick={() => props.onSelect()}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          props.onSelect();
        }
      }}
    >
      <Show when={props.showProject && props.item.project_title}>
        <span class={s.project}>
          {projectLabel(projectById(props.item.project_id), props.item.project_title)}
        </span>
      </Show>
      <div class={s.titleRow}>
        <span class={s.itemTitle}>
          <Highlighted text={props.item.title} ranges={props.item.title_matches} />
        </span>
        <span class={s.time}>{listTime(props.item.updated, now())}</span>
      </div>
      <p class={s.excerpt}>
        <Highlighted text={props.item.excerpt} ranges={props.item.excerpt_matches} />
      </p>
      <Show when={props.item.paper}>
        {(p) => (
          <div class={s.paper}>
            <PaperRef class={s.paperIcon} />
            <div class={s.paperText}>
              <span class={s.paperTitle}>{p().title}</span>
              <span class={s.key}>@{p().citekey}</span>
            </div>
            <Show when={ch()}>
              <span class={s.chapter}>{ch()}</span>
            </Show>
          </div>
        )}
      </Show>
      <Show when={chip()}>
        <div class={s.chips}>
          <span class={s.chip}>{chip()}</span>
        </div>
      </Show>
    </div>
  );
}
