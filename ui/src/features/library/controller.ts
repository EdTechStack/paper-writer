/**
 * One Library view's state (01A/01E/01I, 00G): query, page, selection,
 * inspector detail and the actions on selected papers. Created per mounted
 * view (`createLibrary`); shared state lives in `./store`.
 */
import { batch, createEffect, createMemo, createSignal, on, onCleanup, untrack } from "solid-js";
import { createStore } from "solid-js/store";
import { toast } from "~/components";
import {
  call,
  commands,
  type LibraryFilter,
  type LibraryPage,
  type PaperDetail,
  type SearchScope,
} from "~/ipc/client";
import { cite } from "~/features/research";
import type { HeaderSort } from "~/features/tables/sort";
import { projectNav } from "~/shell/projectNav";
import { projectById, projects } from "~/shell/stores";
import {
  dedupeAcrossProjects,
  EMPTY_SELECTION,
  orderedSelection,
  pruneSelection,
  rowKey,
  sortPapers,
  type AllPapersRow,
  type LibraryCol,
  type Selection,
} from "./model";
import {
  bumpTick,
  cachedLibraryPage,
  cachedLibraryView,
  cachedPaperDetail,
  changeTick,
  headerSortFor,
  isShownAsNew,
  libraryPageKey,
  markFresh,
  patchCollections,
  pendingFor,
  rememberLibraryPage,
  rememberLibraryView,
  rememberPaperDetail,
  setDownloadingRows,
  setHeaderSortFor,
} from "./store";

export const ALL_SCOPES: readonly SearchScope[] = ["title", "authors", "abstract", "highlights"];

export type LibraryInit = {
  filter?: LibraryFilter;
  search?: string;
  scopes?: SearchScope[];
  /** Select this paper once it is listed (`params.paper`, 07A "Show in Library"). */
  select?: string;
  /** Deep links: also check these papers and turn Select mode on (01I "2 selected"). */
  check?: string[];
  /** Deep links: header sort to start with (`null` = default order). */
  sort?: HeaderSort<LibraryCol>;
};

export type Library = ReturnType<typeof createLibrary>;

export function createLibrary(projectId: () => string | null, init: LibraryInit = {}) {
  const across = () => projectId() === null;
  const [filter, setFilter] = createSignal<LibraryFilter>(init.filter ?? "all");
  /** Header sort (client-side over the listed rows); `null` = recently added / 01E relevance. */
  const sort = () => headerSortFor(projectId());
  const setSort = (s: HeaderSort<LibraryCol> | null) => setHeaderSortFor(projectId(), s);
  if (init.sort !== undefined) setSort(init.sort);
  /** Select mode (01I): checkbox column + batch bar. */
  const kept = cachedLibraryView(projectId());
  const [selectMode, setSelectMode] = createSignal(kept?.selectMode ?? false);
  const [search, setSearch] = createSignal(init.search ?? "");
  /** Search committed for loading: "typing pauses" (05b B1), so the list only moves once. */
  const [querySearch, setQuerySearch] = createSignal(init.search ?? "");
  const [scopes, setScopes] = createSignal<SearchScope[]>(init.scopes ?? [...ALL_SCOPES]);
  const collection = () => (across() ? null : projectNav.collection);
  const queryKey = () =>
    libraryPageKey(projectId(), { filter: filter(), search: querySearch(), scopes: scopes(), collection: collection() });

  // Coming back from the reader: start from the page we already loaded (owner
  // review 4). The refetch below only runs when the project changed since then.
  const seeded = cachedLibraryPage(queryKey());
  const [state, setState] = createStore<{ page: LibraryPage | null; loading: boolean; error: string | null }>({
    page: seeded?.page ?? null,
    loading: !seeded,
    error: null,
  });
  /** Rows removed locally (optimistic) until the refetch lands. */
  const [hidden, setHidden] = createSignal<ReadonlySet<string>>(new Set());

  let seq = 0;
  /** Resolves when the most recent list fetch (or immediate cached read) has landed. */
  let currentLoad: Promise<void> = Promise.resolve();
  const load = async () => {
    const id = projectId();
    const q = querySearch().trim();
    const f = filter();
    const sc = scopes();
    const col = collection();
    const tick = changeTick(id);
    const key = libraryPageKey(id, { filter: f, search: q, scopes: sc, collection: col });
    const my = ++seq;
    const r = await call(
      commands.libraryList(id, {
        filter: f,
        collection: col,
        sort: "added",
        reverse: false,
        search: q || null,
        scopes: q && sc.length < ALL_SCOPES.length ? sc : [],
      }),
    );
    if (my !== seq) return;
    batch(() => {
      if (r.ok) {
        setState("page", r.data);
        setState("error", null);
        rememberLibraryPage(key, r.data, tick);
      } else setState("error", r.error.message);
      setState("loading", false);
      setHidden(new Set<string>());
    });
  };

  let firstRun = true;
  createEffect(
    on([projectId, filter, querySearch, scopes, collection, () => changeTick(projectId())], () => {
      if (firstRun) {
        firstRun = false;
        const snap = cachedLibraryPage(queryKey());
        if (snap && snap.tick === changeTick(projectId())) return;
      }
      currentLoad = load();
    }),
  );

  const rows = createMemo<AllPapersRow[]>(() => {
    const list = state.page?.rows ?? [];
    const h = hidden();
    const visible = h.size ? list.filter((r) => !h.has(rowKey(r, across()))) : list;
    const marked = visible.map((r) => (isShownAsNew(r.project_id, r.citekey) ? { ...r, is_new: true } : r));
    const merged = across() ? dedupeAcrossProjects(marked) : marked.map((r) => ({ ...r, other_projects: [] }));
    return sortPapers(merged, sort());
  });
  const order = createMemo(() => rows().map((r) => rowKey(r, across())));
  const byKey = createMemo(() => new Map(rows().map((r) => [rowKey(r, across()), r] as const)));
  const pending = () => (across() ? [] : pendingFor(projectId()));

  // ── Selection ─────────────────────────────────────────────────────────────
  const [selection, setSelection] = createSignal<Selection>(kept?.selection ?? EMPTY_SELECTION);
  // Keep the selection (and Select mode) for the next mount (owner review 4).
  createEffect(() => rememberLibraryView(projectId(), selection(), selectMode()));
  /** Last paper selected by `reveal()` (07A "Show in Library"): the list scrolls it into view. */
  const [revealed, setRevealed] = createSignal<string | null>(null);
  let wanted = init.select ?? null;
  createEffect(
    on(order, (o) => {
      if (wanted) {
        const key = across() ? o.find((k) => k.endsWith(`/${wanted}`)) : o.includes(wanted) ? wanted : undefined;
        if (key) {
          wanted = null;
          const extra = (init.check ?? []).map((c) => o.find((k) => k === c || k.endsWith(`/${c}`))).filter((k): k is string => !!k);
          if (extra.length) setSelectMode(true);
          setSelection({ keys: new Set([key, ...extra]), anchor: key, focus: key });
          return;
        }
      }
      const cur = untrack(selection);
      const pruned = pruneSelection(cur, o);
      // Keep an inspector subject: the first row when nothing is focused (01A shows one).
      if (!pruned.focus && o.length && !untrack(() => state.loading)) {
        const first = o[0]!;
        setSelection({ keys: untrack(selectMode) ? pruned.keys : new Set([first]), anchor: first, focus: first });
      } else if (pruned !== cur) setSelection(pruned);
    }),
  );
  /**
   * Search text changes on every keystroke for the field, but the list only
   * reloads when typing pauses (`commitSearch`). That keeps motion off the
   * typing path (05b principle 8) and gives B1 one calm FLIP.
   */
  const commitSearch = (value = search()) => {
    if (value !== querySearch()) setQuerySearch(value);
  };
  /** Resolve when the current list fetch has landed (list FLIP waits on it). */
  const whenSettled = () => currentLoad;

  /** Select a paper by cite key once it is listed. */
  const reveal = (citekey: string) => {
    wanted = citekey;
    const o = order();
    const key = across() ? o.find((k) => k.endsWith(`/${citekey}`)) : o.includes(citekey) ? citekey : undefined;
    if (key) {
      wanted = null;
      setRevealed(key);
      setSelection(untrack(selectMode) ? { ...selection(), focus: key } : { keys: new Set([key]), anchor: key, focus: key });
    }
  };
  const selectedRows = () => orderedSelection(selection(), order()).map((k) => byKey().get(k)!).filter(Boolean);
  const focusRow = () => {
    const f = selection().focus;
    return f ? byKey().get(f) : undefined;
  };

  // ── Inspector detail ──────────────────────────────────────────────────────
  const [detail, setDetail] = createSignal<PaperDetail | null>(null);
  const [detailLoading, setDetailLoading] = createSignal(false);
  let detailSeq = 0;
  createEffect(
    on([() => focusRow()?.project_id, () => focusRow()?.citekey, () => changeTick(focusRow()?.project_id ?? null)], ([pid, key]) => {
      const my = ++detailSeq;
      if (!pid || !key) {
        setDetail(null);
        setDetailLoading(false);
        return;
      }
      const tick = changeTick(pid);
      const cached = cachedPaperDetail(pid, key, tick);
      if (cached) {
        setDetail(cached);
        setDetailLoading(false);
      } else setDetailLoading(true);
      void call(commands.libraryPaper(pid, key)).then((r) => {
        if (my !== detailSeq) return;
        setDetailLoading(false);
        if (r.ok) {
          setDetail(r.data);
          rememberPaperDetail(pid, key, r.data, tick);
        } else if (!cached) setDetail(null);
      });
    }),
  );

  // ── Actions ───────────────────────────────────────────────────────────────
  const groupByProject = (list: AllPapersRow[]) => {
    const m = new Map<string, string[]>();
    for (const r of list) m.set(r.project_id, [...(m.get(r.project_id) ?? []), r.citekey]);
    return m;
  };

  /** ⌫: remove with an undo toast (no dialog). */
  const remove = async (list = selectedRows()) => {
    if (!list.length) return;
    const keys = new Set(list.map((r) => rowKey(r, across())));
    setHidden((h) => new Set([...h, ...keys]));
    const tokens: Array<{ project: string; token: string }> = [];
    let count = 0;
    for (const [project, citekeys] of groupByProject(list)) {
      const r = await call(commands.libraryRemove(project, citekeys));
      if (r.ok) {
        tokens.push({ project, token: r.data.token });
        count += r.data.count;
      } else {
        setHidden((h) => new Set([...h].filter((k) => !keys.has(k))));
        toast.show({ title: "Couldn’t remove", meta: r.error.message, tone: "error" });
        return;
      }
    }
    const first = list[0]!;
    toast.show({
      title: count === 1 ? `Removed ${first.title}` : `Removed ${count} papers`,
      meta: count === 1 ? `@${first.citekey}` : undefined,
      actions: [
        {
          label: "Undo",
          onClick: () => {
            markFresh(first.project_id, list.map((r) => r.citekey));
            void Promise.all(tokens.map((t) => call(commands.libraryUndoRemove(t.project, t.token)))).then(() => {
              for (const t of tokens) bumpTick(t.project);
            });
          },
        },
      ],
    });
  };

  /** Batch bar "Cite": `@a @b` at the last cursor. */
  const citeSelected = (list = selectedRows()) => {
    const id = projectId() ?? list[0]?.project_id;
    if (!id || !list.length) return;
    void cite(id, list.map((r) => r.citekey));
  };

  /** Batch bar "Export BibTeX": copies the entries. */
  const exportBibtex = async (list = selectedRows()) => {
    if (!list.length) return;
    const parts: string[] = [];
    for (const [project, citekeys] of groupByProject(list)) {
      const r = await call(commands.libraryExportBibtex(project, citekeys));
      if (!r.ok) {
        toast.show({ title: "Couldn’t export BibTeX", meta: r.error.message, tone: "error" });
        return;
      }
      parts.push(r.data.trim());
    }
    try {
      await navigator.clipboard.writeText(`${parts.join("\n\n")}\n`);
      toast.show({ title: `Copied BibTeX for ${list.length} ${list.length === 1 ? "paper" : "papers"}`, tone: "success" });
    } catch {
      toast.show({ title: "Couldn’t copy to the clipboard", tone: "error" });
    }
  };

  /** Batch bar / sidebar drop: add to a collection (counts update optimistically). */
  const addToCollection = async (collectionId: string, list = selectedRows()) => {
    const id = projectId();
    if (!id || !list.length) return;
    const keys = list.map((r) => r.citekey);
    patchCollections(id, (cols) => cols.map((c) => (c.id === collectionId ? { ...c, count: c.count + keys.length } : c)));
    const r = await call(commands.librarySetCollections(id, keys, [collectionId], []));
    if (!r.ok) {
      patchCollections(id, (cols) => cols.map((c) => (c.id === collectionId ? { ...c, count: Math.max(0, c.count - keys.length) } : c)));
      toast.show({ title: "Couldn’t add to the collection", meta: r.error.message, tone: "error" });
      return;
    }
    bumpTick(id);
  };

  /** 00G "Add to project…" (PDFs are cloned). */
  const addToProject = async (toProject: string, list = selectedRows()) => {
    let added = 0;
    for (const [project, citekeys] of groupByProject(list)) {
      if (project === toProject) continue;
      const r = await call(commands.libraryAddToProject(project, citekeys, toProject));
      if (!r.ok) {
        toast.show({ title: "Couldn’t add to the project", meta: r.error.message, tone: "error" });
        return;
      }
      added += r.data;
    }
    const name = projectById(toProject)?.title ?? "the project";
    toast.show({
      title: added === 0 ? `Already in ${name}` : `Added ${added} ${added === 1 ? "paper" : "papers"} to ${name}`,
      tone: added ? "success" : "info",
    });
    bumpTick(toProject);
  };

  const projectCount = () => projects.list.filter((p) => !p.archived && p.engine === "typst").length;

  onCleanup(() => {
    seq++;
    detailSeq++;
  });

  /** 01J: fetch every missing PDF in the background (progress via `import://progress`). */
  const downloadMissing = async () => {
    const id = projectId();
    if (!id) return;
    const keys = (state.page?.rows ?? []).filter((r) => r.attachment_status === "missing").map((r) => r.citekey);
    setDownloadingRows(id, keys, true);
    const r = await call(commands.libraryDownloadMissing(id));
    if (!r.ok) {
      setDownloadingRows(id, keys, false);
      toast.show({ title: "Couldn’t download the missing PDFs", meta: r.error.message, tone: "error" });
    }
  };

  return {
    projectId,
    across,
    filter,
    setFilter,
    sort,
    setSort,
    selectMode,
    setSelectMode,
    search,
    setSearch,
    commitSearch,
    whenSettled,
    scopes,
    setScopes,
    collection,
    state,
    rows,
    order,
    byKey,
    pending,
    selection,
    setSelection,
    selectedRows,
    focusRow,
    reveal,
    revealed,
    detail,
    detailLoading,
    remove,
    citeSelected,
    exportBibtex,
    downloadMissing,
    addToCollection,
    addToProject,
    projectCount,
    reload: load,
  };
}
