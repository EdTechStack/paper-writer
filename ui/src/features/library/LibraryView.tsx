import { t, tn } from "~/i18n";
/**
 * Library (01A table · 01B dropping · 01E search · 01H empty · 01I Select mode)
 * and All Papers (00G, `projectId: null`). Toolbar (search, Select/Done, Add
 * Paper), sub-header with the segmented filter (scope chips while searching),
 * sortable table, inspector, Select-mode batch bar, window-level PDF drop and
 * ⌘V paste. Click selects, double-click / ↩ opens (Issue 3b §B1).
 */
import { createEffect, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { Button, createPresence, cx, FilterSortButton, filterSortSubtitle, IconButton, MenuPopover, requestFilterSortMenu, toast, type FilterSortSection, type MenuEntry } from "~/components";
import type { Rect } from "~/components/lib/position";
import { Create, Import, Plus, SearchLarge, SelectMode } from "~/design/icons";
import { flip, markZoomSource, move, setInstant } from "~/design/motion";
import { call, commands, type LibraryFilter, type SearchScope } from "~/ipc/client";
import { subscribeFileDrops } from "~/features/folder/dragDrop";
import { BrowserLink } from "~/features/browser/BrowserLink";
import { isTextTarget, registerAction } from "~/shell/actions";
import type { Route } from "~/shell/router";
import { openPaper as openInReader, openPapers } from "~/features/reader";
import { SelectBar, type SelectAction } from "~/features/tables/SelectBar";
import { useNarrowWindow } from "~/features/tables/narrow";
import { useScreenReady } from "~/shell/screens";
import { projectById, projects } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { SHORTCUTS } from "~/shell/shortcuts";
import { isMac } from "~/lib/platform";

const addPaperLabel = () => {
  const key = SHORTCUTS["library.add-paper"];
  const text = t("research.addPaper");
  return key ? `${text} ${key}` : text;
};
import { openCollectionPicker } from "./collections";
import { ALL_SCOPES, createLibrary, type LibraryInit } from "./controller";
import { beginRowDrag } from "./dragRows";
import { CiteQuote, DropArrow, ExportDown, FolderPlus, OpenArrow, Upload } from "./icons";
import { Inspector } from "./Inspector";
import { LibrarySearch } from "./LibrarySearch";
import {
  allPapersSubtitle,
  arrowSelect,
  classifyPaste,
  enterSelect,
  leaveSelect,
  LIBRARY_SORT_OPTIONS,
  librarySortChoice,
  librarySortChoiceLabel,
  librarySortFromChoice,
  librarySubtitle,
  rowClick,
  rowKey,
  selectAll,
  sortLabel,
  type AllPapersRow,
  type LibrarySortChoice,
} from "./model";
import { PaperList } from "./PaperList";
import { openAddPaper, openZoteroImport } from "./requests";
import { addBatch, revealRequest } from "./store";
import s from "./LibraryView.module.css";

const FILTER_LABEL: Record<LibraryFilter, string> = {
  all: "All papers",
  unread: "Unread",
  annotated: "Annotated",
  cited: "Cited in my thesis",
};

const FILTER_ORDER: readonly LibraryFilter[] = ["all", "unread", "annotated", "cited"];

const SCOPE_LABEL: Record<SearchScope, string> = { title: "Title", authors: "Authors", abstract: "Abstract", highlights: "Highlights" };

/** Deep links set these before the view mounts (01E query, 01B drag state, 01K menu). */
export const screenState: { init?: LibraryInit; dropCount?: number; filterMenu?: boolean; focusSearch?: boolean } = {};

/** `project:library` view. */
export function LibraryView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  const paper = () => (props.route.kind === "project" ? props.route.params?.paper : undefined);
  return (
    <Show when={projectId()} keyed>
      {(id) => <LibraryScreen projectId={id} select={paper()} />}
    </Show>
  );
}

/** `home:all-papers` view (00G). */
export function AllPapersView() {
  return <LibraryScreen projectId={null} />;
}

function LibraryScreen(props: { projectId: string | null; select?: string }) {
  const init = { ...screenState.init, select: props.select ?? screenState.init?.select };
  screenState.init = undefined;
  // eslint-disable-next-line solid/reactivity -- fixed for the lifetime of the screen (keyed by project)
  const pid = props.projectId;
  const lib = createLibrary(() => pid, init);
  createEffect(on(() => props.select, (k) => k && lib.reveal(k), { defer: true }));
  createEffect(on(revealRequest, (r) => r && lib.reveal(r.citekey), { defer: true }));

  let searchInput: HTMLInputElement | undefined;
  const [drop, setDrop] = createSignal<number | null>(screenState.dropCount ?? null);
  screenState.dropCount = undefined;
  /** 01K: open the filter & sort menu once the list is loaded. */
  let wantsFilterMenu = screenState.filterMenu ?? false;
  screenState.filterMenu = undefined;
  const focusSearch = screenState.focusSearch ?? false;
  screenState.focusSearch = undefined;
  const [projectMenu, setProjectMenu] = createSignal<HTMLElement | Rect | null>(null);

  /** The list scroller (PaperList reports it through `scrollRef`). */
  let listEl: HTMLDivElement | undefined;
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(searchTimer));

  /**
   * 05b B1: run a list-changing store write inside one FLIP. Filter and
   * collection changes load asynchronously, so `mutate` can await the fetch;
   * old rows stay visible until the new page lands, then glide/fade.
   */
  const withListMotion = (mutate: () => void | Promise<void>) => {
    if (!listEl) {
      void mutate();
      return;
    }
    void flip(listEl, mutate, { ghost: true });
  };

  const changeFilter = (value: LibraryFilter) =>
    withListMotion(async () => {
      lib.setFilter(value);
      await lib.whenSettled();
    });

  const changeSort = (value: LibrarySortChoice) => withListMotion(() => lib.setSort(librarySortFromChoice(value)));

  /** Typing updates the field at once; the list reloads (and FLIPs) when typing pauses. */
  const changeSearch = (value: string) => {
    lib.setSearch(value);
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      withListMotion(async () => {
        lib.commitSearch();
        await lib.whenSettled();
      });
    }, 160);
  };

  const clearSearch = () => {
    clearTimeout(searchTimer);
    withListMotion(async () => {
      lib.setSearch("");
      lib.commitSearch("");
      await lib.whenSettled();
    });
  };

  // Collection picked in the sidebar: the controller starts the fetch before
  // this effect runs, so the FLIP can wait for it and animate the new rows.
  createEffect(
    on(
      () => lib.collection(),
      () => withListMotion(() => lib.whenSettled()),
      { defer: true },
    ),
  );

  useScreenReady(() => !lib.state.loading && (!lib.focusRow() || !lib.detailLoading()));

  createEffect(() => {
    if (!wantsFilterMenu || lib.state.loading || lib.detailLoading()) return;
    let last: Element | null = null;
    let timer: ReturnType<typeof setTimeout>;
    onCleanup(() => clearTimeout(timer));
    const openWhenSettled = () => {
      const button = document.querySelector('[aria-label="Filter & sort"]');
      if (!button || button !== last) {
        last = button;
        timer = setTimeout(openWhenSettled, 50);
        return;
      }
      wantsFilterMenu = false;
      requestFilterSortMenu();
    };
    timer = setTimeout(openWhenSettled, 50);
  });

  const searching = () => lib.search().trim().length > 0;
  const page = () => lib.state.page;
  const total = () => page()?.total ?? 0;
  const empty = () =>
    !lib.across() && !lib.state.loading && !searching() && lib.filter() === "all" && total() === 0 && lib.pending().length === 0 && !lib.state.error;
  const importing = () => Math.max(page()?.importing ?? 0, lib.pending().length);
  const narrow = useNarrowWindow();
  const inspectorShown = () => !narrow() && !empty();

  const projectTitle = () => (pid ? (projectById(pid)?.title ?? "") : "");
  const openPaper = (row: AllPapersRow) => {
    // A3: the reader zooms out of the clicked row (also covers ↩ on the focused row).
    const key = rowKey(row, lib.across());
    const source = listEl
      ? Array.from(listEl.querySelectorAll<HTMLElement>("[data-row-key]")).find((el) => el.dataset.rowKey === key)
      : undefined;
    if (source) markZoomSource(source);
    openInReader(row.project_id, row.citekey);
  };

  /** Batch "Open": all checked papers as one list in the reader (All Papers: those of one project). */
  const openSelected = () => {
    const sel = lib.selectedRows();
    const first = sel[0];
    if (!first) return;
    const project = first.project_id;
    const keys = sel.filter((r) => r.project_id === project || r.other_projects.includes(project)).map((r) => r.citekey);
    if (keys.length < sel.length) {
      toast.show({
        title: `Opened ${keys.length} of ${sel.length} papers`,
        meta: `The reader opens papers of one project at a time (${projectById(project)?.title ?? "this project"}).`,
        tone: "info",
      });
    }
    openPapers(project, keys);
  };

  const toggleSelectMode = () => {
    if (lib.selectMode()) {
      lib.setSelectMode(false);
      lib.setSelection(leaveSelect(lib.selection()));
    } else {
      lib.setSelectMode(true);
      lib.setSelection(enterSelect(lib.selection()));
    }
  };

  // ── Toolbar ───────────────────────────────────────────────────────────────
  const counts = () => page()?.counts;
  const sortText = () => {
    const sort = lib.sort();
    const choice = librarySortChoice(sort);
    return choice ? librarySortChoiceLabel(choice) : sortLabel(sort, false);
  };
  const subtitleBase = () => {
    // Nothing until the first page is known: the subtitle types out then.
    if (!page()) return "";
    const c = counts();
    const missing = !lib.across() ? (page()?.missing_pdfs ?? 0) : 0;
    const sort = !searching() && !empty() && missing === 0 ? sortText() : undefined;
    if (lib.filter() !== "all") {
      return filterSortSubtitle({
        filter: FILTER_LABEL[lib.filter()],
        count: c ? c[lib.filter()] : total(),
        total: c?.all ?? total(),
        noun: "papers",
        sort,
      });
    }
    if (lib.across()) {
      const base = allPapersSubtitle(lib.rows().length, new Set(lib.rows().flatMap((r) => [r.project_id, ...r.other_projects])).size);
      return sort ? `${base} · ${sort}` : base;
    }
    if (!page()) return "";
    const hiddenMissing = searching() ? 0 : page()!.missing_pdfs;
    const base = librarySubtitle(total(), page()!.highlight_count, hiddenMissing);
    return sort ? `${base} · ${sort}` : base;
  };
  /** Import progress stays visible; Select mode leaves the subtitle as it is (owner 2026-12-05). */
  const subtitle = () => {
    const base = subtitleBase();
    const n = importing();
    if (!n) return base;
    const busy = `${n} ${t("research.importing")}`;
    return base ? `${base} · ${busy}` : busy;
  };
  const filterSections = (): FilterSortSection[] => {
    const c = counts();
    return [
      {
        id: "show",
        label: t("research.show"),
        value: lib.filter(),
        onChange: (value) => changeFilter(value as LibraryFilter),
        options: FILTER_ORDER.map((value) => ({ value, label: FILTER_LABEL[value], count: c?.[value] })),
      },
      {
        id: "sort",
        label: t("research.sortBy"),
        value: librarySortChoice(lib.sort()) ?? "",
        onChange: (value) => changeSort(value as LibrarySortChoice),
        options: LIBRARY_SORT_OPTIONS,
      },
    ];
  };
  const addPaper = () => openAddPaper(pid ? { projectId: pid } : {});
  // Built once, outside the toolbar accessor: it re-runs whenever the subtitle or layout changes, and JSX
  // created inside it would replace the search field (dropping its focus) on every result reload.
  const trailing = (
    <>
      <Show when={!lib.across() && !searching() && (page()?.missing_pdfs ?? 0) > 0}>
        {/* Icon only (owner 2026-12-03); the name + count live in the tooltip / aria-label. */}
        <IconButton
          variant="control"
          label={`${t("research.downloadMissingPDFs")}${page()!.missing_pdfs})`}
          icon={<Import size={16} />}
          onClick={() => void lib.downloadMissing()}
        />
      </Show>
      {/* Filter & sort, then Select, then search (owner 2026-12-04; search keeps its edge). */}
      <Show when={!empty()}>
        <FilterSortButton sections={filterSections()} />
        <IconButton
          variant="control"
          label={t("research.selectMode")}
          on={lib.selectMode()}
          icon={<SelectMode size={17} filled={lib.selectMode()} />}
          onClick={toggleSelectMode}
        />
      </Show>
      <LibrarySearch
        value={lib.search()}
        onInput={changeSearch}
        placeholder={lib.across() ? "Search all papers" : "Search library"}
        inputRef={(el) => (searchInput = el)}
        onKeyDown={onSearchKey}
        forceFocus={focusSearch && searching()}
      />
      <Show when={empty()}>
        <Button variant="create" label={addPaperLabel()} icon={<Create />} onClick={addPaper} />
      </Show>
    </>
  );
  const actions = <Button variant="create" label={addPaperLabel()} icon={<Create />} onClick={addPaper} />;
  useToolbar(() => ({
    title: lib.across() ? "All Papers" : "Library",
    subtitle: subtitle(),
    trailing,
    actions: empty() ? undefined : actions,
    layout: empty() ? undefined : { side: inspectorShown() ? 340 : undefined },
  }));

  // ── Selection + keyboard ──────────────────────────────────────────────────
  const onRowClick = (key: string, e: MouseEvent, toggle?: boolean) => {
    const r = rowClick(lib.selection(), key, lib.order(), { meta: e.metaKey || e.ctrlKey, shift: e.shiftKey }, lib.selectMode() || !!toggle);
    lib.setSelectMode(r.select);
    lib.setSelection(r.sel);
  };
  /** ↑/↓: normal mode moves the selection; Select mode moves the focus (⇧ extends the checks). */
  const arrow = (dir: 1 | -1, extend: boolean) => {
    const cur = lib.selection();
    if (extend) {
      lib.setSelectMode(true);
      lib.setSelection(arrowSelect(cur, lib.order(), dir, true));
    } else if (lib.selectMode()) {
      const next = arrowSelect(cur, lib.order(), dir, false).focus;
      lib.setSelection({ ...cur, anchor: next, focus: next });
    } else lib.setSelection(arrowSelect(cur, lib.order(), dir, false));
  };

  const quickLook = async () => {
    const row = lib.focusRow();
    if (!row) return;
    let sha = lib.detail()?.row.citekey === row.citekey ? lib.detail()?.pdf_sha : undefined;
    if (sha === undefined) {
      const r = await call(commands.libraryPaper(row.project_id, row.citekey));
      sha = r.ok ? r.data.pdf_sha : null;
    }
    if (!sha) {
      toast.show({ title: "No PDF yet", meta: `@${row.citekey} has no PDF to preview.`, tone: "info" });
      return;
    }
    const r = await call(commands.filesQuickLook(row.project_id, `library/pdf/${sha}.pdf`));
    if (!r.ok) toast.show({ title: "Couldn’t preview the PDF", meta: r.error.message, tone: "error" });
  };

  const overlayOpen = () => !!document.querySelector("[data-overlay-layer]");

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      arrow(e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
    } else if (e.key === "Enter") {
      // Typed faster than the 160 ms pause: load the typed query first, so
      // Enter opens a row of the results the field shows, not the old ones.
      clearTimeout(searchTimer);
      lib.commitSearch();
      void lib.whenSettled().then(() => {
        const row = lib.focusRow();
        if (row) openPaper(row);
      });
    }
  }

  createEffect(() => {
    if (!focusSearch || !searching()) return;
    requestAnimationFrame(() => {
      searchInput?.focus({ preventScroll: true });
      searchInput?.select();
    });
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || isTextTarget(e.target) || overlayOpen()) return;
      const mod = e.metaKey || e.ctrlKey;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        arrow(e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
      } else if (mod && e.code === "KeyA" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        lib.setSelectMode(true);
        lib.setSelection(selectAll(lib.order(), lib.selection()));
      } else if (e.key === " " && !mod) {
        e.preventDefault();
        const f = lib.selection().focus;
        if (lib.selectMode() && f) onRowClick(f, new MouseEvent("click"), true);
        else if (isMac) void quickLook();
      } else if (e.key === "Enter" && !mod) {
        const row = lib.focusRow();
        if (row) {
          e.preventDefault();
          openPaper(row);
        }
      } else if ((e.key === "Backspace" || e.key === "Delete") && !lib.across()) {
        if (lib.selection().keys.size) {
          e.preventDefault();
          // B3: the leaving rows fade as ghosts while the rest close the gap.
          withListMotion(() => {
            void lib.remove();
          });
        }
      } else if (e.key === "Escape") {
        if (lib.selectMode()) toggleSelectMode();
        else if (lib.search()) clearSearch();
      }
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
    onCleanup(
      registerAction("search.contextual", () => {
        searchInput?.focus();
        searchInput?.select();
      }),
    );

    if (pid) {
      // ⌘V: DOI / arXiv / BibTeX text or Finder files (file URLs).
      const onPaste = (e: ClipboardEvent) => {
        if (isTextTarget(e.target) || overlayOpen()) return;
        const data = e.clipboardData;
        if (!data) return;
        const uris = (data.getData("text/uri-list") || "")
          .split(/\r?\n/)
          .filter((l) => l.startsWith("file://"))
          .map((l) => decodeURIComponent(l.replace(/^file:\/\//, "")));
        if (uris.length) {
          e.preventDefault();
          void importPaths(uris);
          return;
        }
        const text = data.getData("text/plain");
        if (!classifyPaste(text)) {
          if (data.files.length) toast.show({ title: "Drag the PDFs onto the window to add them", tone: "info" });
          return;
        }
        e.preventDefault();
        void (async () => {
          const r = await call(commands.importPaste(pid, text));
          if (r.ok) addBatch(pid, r.data);
          else toast.show({ title: "Couldn’t add from the clipboard", meta: r.error.message, tone: "error" });
        })();
      };
      window.addEventListener("paste", onPaste);
      onCleanup(() => window.removeEventListener("paste", onPaste));

      // 01B: window-level file drag (Tauri drag-drop events).
      onCleanup(
        subscribeFileDrops((ev) => {
          if (ev.type === "enter") setDrop(Math.max(1, ev.paths.length));
          else if (ev.type === "leave") setDrop(null);
          else if (ev.type === "drop") {
            setDrop(null);
            void importPaths(ev.paths);
          }
        }),
      );
    }
  });

  const importPaths = async (paths: string[]) => {
    if (!pid || !paths.length) return;
    const r = await call(commands.importPaths(pid, paths));
    if (r.ok) addBatch(pid, r.data);
    else toast.show({ title: "Couldn’t add the files", meta: r.error.message, tone: "error" });
  };

  // ── Drag rows onto a sidebar collection ───────────────────────────────────
  const onRowPointerDown = (key: string, e: PointerEvent) => {
    if (lib.across()) return;
    const target = e.currentTarget as HTMLElement;
    beginRowDrag(e, target, {
      label: () => {
        const sel = lib.selection().keys.has(key) ? lib.selectedRows() : [lib.byKey().get(key)!];
        return sel.length > 1 ? `${sel.length} papers` : (sel[0]?.title ?? "");
      },
      count: () => (lib.selection().keys.has(key) ? lib.selection().keys.size : 1),
      onStart: () => {
        if (!lib.selection().keys.has(key)) lib.setSelection({ keys: new Set([key]), anchor: key, focus: key });
      },
      onDrop: (collectionId) => void lib.addToCollection(collectionId),
    });
  };

  // ── Batch bar (Select mode) ───────────────────────────────────────────────
  const open: SelectAction = { id: "open", label: "Open", icon: <OpenArrow />, run: openSelected };
  const exportBib: SelectAction = { id: "export", label: "Export BibTeX", icon: <ExportDown />, run: () => void lib.exportBibtex() };
  const batchActions = (): SelectAction[] =>
    lib.across()
      ? [open, { id: "project", label: "Add to project…", icon: <FolderPlus />, run: (el) => setProjectMenu(el) }, exportBib]
      : [
          open,
          { id: "cite", label: "Cite", icon: <CiteQuote />, run: () => lib.citeSelected() },
          {
            id: "collection",
            label: "Add to collection",
            icon: <FolderPlus />,
            run: (el) => openCollectionPicker(pid!, el, (id) => void lib.addToCollection(id)),
          },
          exportBib,
        ];

  const projectItems = (): MenuEntry[] =>
    projects.list
      .filter((p) => !p.archived && !p.missing && p.engine === "typst")
      .map((p) => ({ id: p.id, label: p.title, subtitle: p.short_title ?? undefined }));

  // 05b C2: the inspector slides x +16 with fade; the list width follows on one
  // spring through `--inspector-slot` (allowed layout animation #3). The inner
  // Inspector keeps its own 340 px width, so its content slides as one block.
  const INSPECTOR_W = "340px";
  let pageEl!: HTMLDivElement;
  const inspector = createPresence(() => inspectorShown(), {
    appear: false,
    enter: (el) => {
      setInstant(pageEl, { "--inspector-slot": "0px" } as never);
      move(pageEl, { "--inspector-slot": INSPECTOR_W } as never, "default");
      return move(el, { x: [16, 0], opacity: [0, 1] }, "default");
    },
    exit: (el) => {
      move(pageEl, { "--inspector-slot": "0px" } as never, "default");
      return move(el, { x: 16, opacity: 0 }, "default");
    },
    reenter: (el) => {
      move(pageEl, { "--inspector-slot": INSPECTOR_W } as never, "default");
      return move(el, { x: 0, opacity: 1 }, "default");
    },
  });
  onMount(() => {
    if (!inspectorShown()) setInstant(pageEl, { "--inspector-slot": "0px" } as never);
  });

  return (
    <div ref={pageEl} class={s.page}>
      <Show when={!empty()} fallback={<EmptyLibrary projectId={pid!} dropping={drop() !== null} />}>
        <section class={s.list} aria-label={lib.across() ? "All papers" : `${projectTitle()} library`}>
          {/* Search results row only; Select mode adds no row (owner 2026-12-04):
              the checkbox lane slides in and the count lives in the select bar. */}
          <Show when={searching()}>
            <div class={s.filterRow}>
              <div class={s.count}>
                <b class={s.countNum}>{lib.rows().length}</b>
                <span>
                  {tn("library.resultsFor", lib.rows().length, { query: lib.search().trim(), total: total() })}
                  <Show when={lib.sort()}> {t("research.sortedBy")} {sortLabel(lib.sort(), true)}</Show>
                </span>
              </div>
              <div class={s.scopes} role="group" aria-label={t("research.searchIn")}>
                <span class={s.scopeLabel}>{t("research.searchIn")}</span>
                <For each={ALL_SCOPES}>
                  {(sc) => {
                    const on = () => lib.scopes().includes(sc);
                    return (
                      <button
                        type="button"
                        class={cx(s.scope, on() && s.scopeOn)}
                        aria-pressed={on()}
                        onClick={() =>
                          lib.setScopes((l) => (l.includes(sc) ? (l.length > 1 ? l.filter((x) => x !== sc) : l) : ALL_SCOPES.filter((x) => x === sc || l.includes(x))))
                        }
                      >
                        {SCOPE_LABEL[sc]}
                      </button>
                    );
                  }}
                </For>
              </div>
            </div>
          </Show>

          <Show when={!lib.state.error} fallback={<div class={s.error}>{lib.state.error}</div>}>
            <PaperList
              lib={lib}
              footer={!lib.across() && !searching() && drop() === null}
              onRowClick={onRowClick}
              onOpen={openPaper}
              onRowPointerDown={onRowPointerDown}
              scrollRef={(el) => (listEl = el)}
            />
            <Show when={searching() && !lib.state.loading && lib.rows().length === 0}>
              <div class={s.noResults} role="status">
                <div class={s.noResultsIcon} aria-hidden="true">
                  <SearchLarge size={18} />
                </div>
                <p class={s.noResultsText}>{t("library.noResults", { query: lib.search().trim() })}</p>
                <p class={s.noResultsMeta}>{t("library.noResultsMeta")}</p>
                <button type="button" class={s.linkButton} onClick={clearSearch}>
                  {t("research.clearSearch")}
                </button>
              </div>
            </Show>
          </Show>

          <SelectBar
            label={t("research.selectedPapers")}
            count={lib.selectMode() ? lib.selection().keys.size : 0}
            actions={batchActions()}
            onClose={toggleSelectMode}
          />
          <DropOverlay count={drop()} />
        </section>
        <Show when={inspector.mounted()}>
          <div ref={inspector.ref} class={s.inspectorSlot}>
            <Inspector lib={lib} onOpen={openPaper} onAddToProject={(el) => setProjectMenu(el)} />
          </div>
        </Show>
      </Show>

      <MenuPopover
        open={!!projectMenu()}
        onClose={() => setProjectMenu(null)}
        anchor={projectMenu() ?? undefined}
        placement="top"
        width={260}
        label={t("research.addToProject2")}
        items={projectItems()}
        onSelect={(id) => {
          const sel = lib.selectedRows();
          void lib.addToProject(id, sel.length ? sel : lib.focusRow() ? [lib.focusRow()!] : []);
        }}
      />
    </div>
  );
}

/** 01B: dashed accent drop border over the list with the "Drop to add N papers" card. */
function DropOverlay(props: { count: number | null }) {
  return (
    <Show when={props.count !== null}>
      <div class={s.dropOverlay} aria-live="polite">
        <div class={s.dropCard}>
          <span class={s.dropDisc}>
            <DropArrow color="var(--c-accent)" />
          </span>
          <span class={s.dropTitle}>
            {t("research.dropToAdd")} {props.count} {props.count === 1 ? "paper" : "papers"}
          </span>
          <span class={s.dropSub}>{t("research.metadataCiteKeyAndBibTeXAre")}</span>
        </div>
      </div>
    </Show>
  );
}

/** 01H: dashed drop area with "+ Add Paper" and "Import from Zotero…" (toolbar keeps its "+ Add Paper"). */
function EmptyLibrary(props: { projectId: string; dropping: boolean }) {
  return (
    <section class={s.emptyWrap} aria-label={t("research.emptyLibrary")}>
      <div class={cx(s.empty, props.dropping && s.emptyDropping)}>
        <span class={s.emptyIcon}>
          <Upload size={20} strokeWidth={1.2} color="var(--c-accent)" />
        </span>
        <p class={s.emptyText}>{t("research.dropPDFsHerePasteADOI")}</p>
        <div class={s.emptyActions}>
          <Button icon={<Plus />} onClick={() => openAddPaper({ projectId: props.projectId })}>
            {t("research.addPaper")}
          </Button>
          <button type="button" class={s.emptyLink} onClick={() => openZoteroImport(props.projectId)}>
            {t("research.importFromZotero")}
          </button>
          <BrowserLink variant="empty" />
        </div>
      </div>
    </section>
  );
}
