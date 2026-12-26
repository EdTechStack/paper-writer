import { t } from "~/i18n";
/**
 * Citations (08A, Issue 3 §7): every reference of the project (library papers +
 * foreign refs.bib entries + unknown cited keys) with bibliography numbering,
 * USED IN chips, health STATUS and one-click fixes; inspector (always on) with
 * the formatted entry (IEEE | APA), USED IN list, BibTeX. Issue 3b §B7: click
 * selects, double-click / ↩ opens; sortable headers; Select mode (08C) with the
 * glass batch bar (Copy cite keys · Copy BibTeX).
 */
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { Button, Checkbox, createPresence, FilterSortButton, IconButton, toast, type FilterSortSection } from "~/components";
import { cx } from "~/components/lib/overlay";
import { BookOpen, CheckStatus, CopyBib, LinkCopy, Plus, Quote, SelectMode } from "~/design/icons";
import { flip, move as moveTo, setInstant, toggleLane } from "~/design/motion";
import { useNarrowWindow } from "~/features/tables/narrow";
import { LibrarySearch } from "~/features/library/LibrarySearch";
import { openAddPaper } from "~/features/library/requests";
import { openPaper } from "~/features/reader";
import { SelectBar } from "~/features/tables/SelectBar";
import { ariaSort, nextSort, sortArrow, type HeaderSort } from "~/features/tables/sort";
import { call, commands, type CitationFilter, type CitationRow, type UsageChip } from "~/ipc/client";
import { isTextTarget, registerAction } from "~/shell/actions";
import { router, type Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { useToolbar } from "~/shell/toolbarStore";
import { primaryKey } from "~/lib/platform";
import { citationText } from "../research/format";
import { citeTarget, loadCitationContext } from "../research/actions";
import { CitationInspector } from "./Inspector";
import {
  CITATION_NATURAL,
  CITATION_SORT_OPTIONS,
  DEFAULT_CITATION_SORT,
  citationSortChoice,
  citationSortFromChoice,
  isBroken,
  numberLabel,
  primaryIssue,
  rowMeta,
  sortCitations,
  toolbarSubtitle,
  type CitationCol,
  type CitationSortChoice,
} from "./model";
import { applyFixKey, openUsage } from "./fixes";
import { citationsVersion, createCitationsPage } from "./store";
import s from "./CitationsView.module.css";

/** Imperative handle for deep links (08A selects RAG and checks two rows, 08B opens the sheet). */
export type CitationsViewApi = {
  ready: () => boolean;
  select: (key: string) => void;
  /** Checks these rows and turns Select mode on (08C); `[]` leaves Select mode. */
  setChecked: (keys: string[]) => void;
  setSort: (sort: HeaderSort<CitationCol>) => void;
  rows: () => readonly CitationRow[];
  editEntry: (key: string) => void;
  /** 07S states: Cited (nothing cited yet) / All (no references). */
  setFilter: (f: CitationFilter) => void;
};
const [viewApi, setViewApi] = createSignal<CitationsViewApi | null>(null);
export { viewApi as citationsViewApi };

export function CitationsView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  const [filter, setFilter] = createSignal<CitationFilter>("all");
  const [search, setSearch] = createSignal("");
  const [sort, setSort] = createSignal<HeaderSort<CitationCol>>(DEFAULT_CITATION_SORT);
  /** Select mode (08C): checkbox column + batch bar. */
  const [selectMode, setSelectMode] = createSignal(false);
  const [selected, setSelected] = createSignal<string | null>(
    props.route.kind === "project" ? (props.route.params?.key ?? null) : null,
  );
  const [checked, setChecked] = createSignal<ReadonlySet<string>>(new Set());
  const [editing, setEditing] = createSignal<string | null>(null);
  let searchInput: HTMLInputElement | undefined;
  let listEl: HTMLDivElement | undefined;
  let tableEl: HTMLDivElement | undefined;

  const data = createCitationsPage(projectId, filter, search);
  const rows = createMemo(() => sortCitations(data.page().rows, sort()));
  const counts = () => data.page().counts;

  // B1/B3: rows render from a local copy so `flip` can measure the old order
  // before the new one lands (also covers async search results).
  const [shownRows, setShownRows] = createSignal<readonly CitationRow[]>([]);
  let seededRows = false;
  createEffect(
    on(
      rows,
      (next) => {
        if (!seededRows) {
          if (!next.length) return;
          seededRows = true;
          setShownRows(next);
          return;
        }
        if (!tableEl) {
          setShownRows(next);
          return;
        }
        void flip(tableEl, () => {
          setShownRows(next);
        }, { ghost: true });
      },
    ),
  );

  // C2: below 1280 px the inspector leaves the same way it arrived (x +16, fade)
  // while its width closes on one spring.
  const narrow = useNarrowWindow();
  const inspectorShown = () => !narrow();
  const inspector = createPresence(inspectorShown, {
    appear: false,
    enter: (el) => {
      setInstant(el, { width: 0, x: 16, opacity: 0 });
      return moveTo(el, { width: 360, x: 0, opacity: 1 }, "default");
    },
    exit: (el) => moveTo(el, { width: 0, x: 16, opacity: 0 }, "default"),
    // Re-opened mid-exit: the width must come back too (the default settle only
    // restores opacity/transform), from wherever the exit got to.
    reenter: (el) => moveTo(el, { width: 360, x: 0, opacity: 1 }, "default"),
  });

  // B4 (owner 2026-12-04): the checkbox lane slides in from the left with a
  // small bounce; only cells that really move (#, title) glide, Used in and
  // Status stay put. Leaving: the checkboxes vanish at once and the title glides back (see `toggleLane`).
  const [checksMounted, setChecksMounted] = createSignal(selectMode());
  createEffect(
    on(
      selectMode,
      (show) =>
        toggleLane(show, {
          rows: () => Array.from(tableEl?.querySelectorAll<HTMLElement>('[role="row"]') ?? []),
          isLane: (cell) => cell.hasAttribute("data-check-col"),
          mount: setChecksMounted,
        }),
      { defer: true },
    ),
  );

  // Keep a valid selection: the first row when nothing (or a vanished key) is selected.
  createEffect(() => {
    if (!data.loaded()) return;
    const sel = selected();
    const list = rows();
    if (sel && list.some((r) => r.citekey === sel)) return;
    if (sel && search()) return;
    setSelected(list[0]?.citekey ?? null);
  });
  // Drop checks of rows that disappeared.
  createEffect(
    on(rows, (list) => {
      const keys = new Set(list.map((r) => r.citekey));
      const c = checked();
      if ([...c].some((k) => !keys.has(k))) setChecked(new Set([...c].filter((k) => keys.has(k))));
    }),
  );

  const toggleChecked = (key: string, on: boolean) =>
    setChecked((c) => {
      const n = new Set(c);
      if (on) n.add(key);
      else n.delete(key);
      return n;
    });
  const allChecked = () => rows().length > 0 && rows().every((r) => checked().has(r.citekey));
  const toggleAll = () => setChecked(allChecked() ? new Set<string>() : new Set(rows().map((r) => r.citekey)));

  const enterSelect = () => setSelectMode(true);
  const leaveSelect = () => {
    setSelectMode(false);
    setChecked(new Set<string>());
  };
  const toggleSelectMode = () => (selectMode() ? leaveSelect() : enterSelect());

  /** Row click: select (inspector); ⌘-click toggles and ⇧-click extends the checks (Select mode turns on). */
  let anchor: string | null = null;
  const onRowClick = (key: string, e: MouseEvent) => {
    setSelected(key);
    const meta = e.metaKey || e.ctrlKey;
    if (e.shiftKey && (anchor ?? selected())) {
      const list = rows().map((r) => r.citekey);
      const a = list.indexOf(anchor ?? key);
      const b = list.indexOf(key);
      const [lo, hi] = a <= b ? [a, b] : [b, a];
      setSelectMode(true);
      setChecked((c) => new Set([...(meta ? c : []), ...list.slice(Math.max(0, lo), hi + 1)]));
      return;
    }
    anchor = key;
    if (meta && !selectMode()) {
      // Entering Select mode by ⌘-click keeps the previously selected row checked.
      const prev = selected();
      setSelectMode(true);
      setChecked(new Set([...(prev && prev !== key ? [prev] : []), key]));
    } else if (meta || selectMode()) toggleChecked(key, !checked().has(key));
  };

  /** Double-click / ↩: open the paper (library entries) or edit the entry. */
  const openRow = (row: CitationRow | undefined) => {
    if (!row) return;
    if (row.in_library) openPaper(projectId(), row.citekey);
    else if (row.title) setEditing(row.citekey);
  };

  const focusSearch = () => {
    searchInput?.focus();
    searchInput?.select();
  };

  const move = (delta: number) => {
    const list = rows();
    if (!list.length) return;
    const i = list.findIndex((r) => r.citekey === selected());
    const next = list[Math.max(0, Math.min(list.length - 1, (i < 0 ? 0 : i) + delta))]!;
    setSelected(next.citekey);
    listEl?.querySelector(`[data-key="${CSS.escape(next.citekey)}"]`)?.scrollIntoView({ block: "nearest" });
  };

  const overlayOpen = () => !!document.querySelector("[data-overlay-layer]");
  const onKey = (e: KeyboardEvent) => {
    if (e.defaultPrevented || isTextTarget(e.target) || overlayOpen() || editing()) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      move(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      move(-1);
    } else if (e.key === "Enter" && !primaryKey(e)) {
      e.preventDefault();
      openRow(rows().find((r) => r.citekey === selected()));
    } else if (e.key === " " && selected() && selectMode()) {
      e.preventDefault();
      toggleChecked(selected()!, !checked().has(selected()!));
    } else if (e.key === "Escape" && selectMode()) leaveSelect();
    else if (e.key === "a" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      setSelectMode(true);
      setChecked(new Set(rows().map((r) => r.citekey)));
    }
  };

  onMount(() => {
    const offs = [registerAction("search.contextual", focusSearch)];
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      offs.forEach((f) => f());
      window.removeEventListener("keydown", onKey);
    });
  });

  setViewApi({
    ready: () => data.loaded(),
    select: setSelected,
    setChecked: (keys) => {
      setSelectMode(keys.length > 0);
      setChecked(new Set(keys));
    },
    setSort,
    rows,
    editEntry: setEditing,
    setFilter,
  });
  onCleanup(() => setViewApi(null));
  useScreenReady(() => data.loaded());

  // Ready before the click so the clipboard write stays inside the user gesture.
  const [copyContext] = createResource(
    () => [projectId(), citationsVersion(projectId())] as const,
    async ([pid]) => {
      if (!pid) return null;
      const target = await citeTarget(pid);
      // No chapter yet: the main file decides the syntax.
      return await loadCitationContext(pid, target?.path ?? "");
    },
  );

  const copyKeys = () => {
    const keys = [...checked()];
    const context = copyContext();
    if (!context) {
      toast.show({ title: "Citations aren’t ready yet", meta: "Try again in a moment.", tone: "info" });
      return;
    }
    const text = citationText({ context, keys, form: "normal" });
    void navigator.clipboard.writeText(text).then(
      () => toast.show({ title: `Copied ${keys.length} cite key${keys.length === 1 ? "" : "s"}`, meta: text }),
      () => toast.show({ title: "Couldn’t copy to the clipboard", tone: "error" }),
    );
  };
  const copyBibtex = async () => {
    const keys = [...checked()];
    const lib = rows().filter((r) => keys.includes(r.citekey) && r.in_library).map((r) => r.citekey);
    const foreign = keys.filter((k) => !lib.includes(k));
    const parts: string[] = [];
    if (lib.length) {
      const r = await call(commands.libraryExportBibtex(projectId(), lib));
      if (r.ok) parts.push(r.data.trim());
    }
    for (const k of foreign) {
      const d = await call(commands.citationsEntryGet(projectId(), k));
      if (d.ok && d.data.bibtex.trim()) parts.push(d.data.bibtex.trim());
    }
    if (!parts.length) {
      toast.show({ title: "Nothing to copy", meta: "Unknown keys have no BibTeX entry.", tone: "info" });
      return;
    }
    await navigator.clipboard.writeText(`${parts.join("\n\n")}\n`);
    const n = keys.length - foreign.filter((k) => !rows().find((r) => r.citekey === k)?.title).length;
    toast.show({ title: `Copied BibTeX for ${n} reference${n === 1 ? "" : "s"}` });
  };

  const filterSections = (): FilterSortSection[] => [
    {
      id: "show",
      label: t("research.show"),
      value: filter(),
      onChange: (value) => setFilter(value as CitationFilter),
      options: [
        { value: "all", label: "All", count: counts().all },
        { value: "cited", label: "Cited", count: counts().cited },
        { value: "uncited", label: "Uncited", count: counts().uncited },
        { value: "needs-fix", label: "Needs fix", count: counts().needs_fix },
      ],
    },
    {
      id: "sort",
      label: t("research.sortBy"),
      value: citationSortChoice(sort()) ?? "",
      onChange: (value) => setSort(citationSortFromChoice(value as CitationSortChoice)),
      options: CITATION_SORT_OPTIONS,
    },
  ];

  // Built once, outside the toolbar accessor (see LibraryView): JSX created inside it is rebuilt whenever
  // the subtitle or layout changes, which would replace the search field and drop its focus.
  const trailing = (
    <>
      {/* Filter & sort, then Select, then search (owner 2026-12-04; search keeps its edge). */}
      <FilterSortButton sections={filterSections()} />
      <IconButton
        variant="control"
        label={t("research.selectMode")}
        on={selectMode()}
        icon={<SelectMode size={17} filled={selectMode()} />}
        onClick={toggleSelectMode}
      />
      <LibrarySearch
        value={search()}
        onInput={setSearch}
        placeholder={t("research.searchCitations")}
        width={240}
        inputRef={(el) => (searchInput = el)}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            move(e.key === "ArrowDown" ? 1 : -1);
          } else if (e.key === "Enter") openRow(rows().find((r) => r.citekey === selected()));
        }}
      />
    </>
  );
  useToolbar(() => ({
    title: "Citations",
    subtitle: data.loaded() ? toolbarSubtitle(counts().cited, data.page().library_total) : undefined,
    trailing,
    layout: { side: inspectorShown() ? 360 : undefined },
  }));

  return (
    <div class={s.view}>
      <div class={s.list} ref={listEl} tabIndex={-1}>
        <div ref={tableEl} class={s.table} role="grid" aria-label={t("research.references")} aria-rowcount={shownRows().length}>
          <div class={s.head} role="row">
            <Show when={checksMounted()}>
              <div class={s.cCheck} data-check-col role="columnheader">
                <Checkbox checked={allChecked()} onChange={toggleAll} ariaLabel={t("library.selectAll")} class={s.check} />
              </div>
            </Show>
            <div class={cx(s.cNum, s.label)} role="columnheader">#</div>
            <For each={COLUMNS}>
              {(c) => (
                <div class={c.class} role="columnheader" aria-sort={ariaSort(sort(), c.col)}>
                  <button
                    type="button"
                    class={cx(s.label, s.sortable, sort()?.col === c.col && s.sorted)}
                    onClick={() => setSort(nextSort(sort(), c.col, CITATION_NATURAL[c.col]))}
                  >
                    {c.label}
                    <Show when={sort()?.col === c.col}>
                      <span class={s.sortMark}>{sortArrow(sort()!.dir)}</span>
                    </Show>
                  </button>
                </div>
              )}
            </For>
          </div>
          <For each={shownRows()}>
            {(row) => (
              <Row
                row={row}
                selected={selected() === row.citekey}
                selectMode={checksMounted()}
                checked={checked().has(row.citekey)}
                onClick={(e) => onRowClick(row.citekey, e)}
                onOpen={() => openRow(row)}
                onCheck={(v) => toggleChecked(row.citekey, v)}
                onChip={(c) => openUsage(c)}
                onFixKey={(to) => void applyFixKey(projectId(), row.citekey, to)}
              />
            )}
          </For>
        </div>
        <Show when={data.loaded() && !rows().length}>
          <div class={s.empty} role="status">
            <div class={s.emptyIcon} aria-hidden="true">
              <Show when={!search() && filter() === "cited"} fallback={<BookOpen size={18} />}>
                <Quote size={18} />
              </Show>
            </div>
            <p class={s.emptyText}>{search() ? t("citations.noMatch", { query: search() }) : emptyText(filter())}</p>
            <Show when={!search() && filter() === "cited"}>
              <Button variant="primary" size={30} onClick={() => openManuscript(projectId())}>
                {t("citations.openManuscript")}
              </Button>
            </Show>
            <Show when={!search() && filter() === "all"}>
              <Button variant="primary" size={30} icon={<Plus />} onClick={() => openAddPaper({ projectId: projectId() })}>
                {t("research.addPaper")}
              </Button>
            </Show>
          </div>
        </Show>
        <SelectBar
          label={t("research.selectedReferences")}
          count={selectMode() ? checked().size : 0}
          actions={[
            { id: "keys", label: "Copy cite keys", icon: <LinkCopy size={14} />, run: copyKeys },
            { id: "bibtex", label: "Copy BibTeX", icon: <CopyBib size={13} />, primary: true, run: () => void copyBibtex() },
          ]}
          onClose={leaveSelect}
        />
      </div>
      <Show when={inspector.mounted()}>
        <div ref={inspector.ref} class={s.inspectorWrap}>
          <CitationInspector
            projectId={projectId()}
            citekey={selected()}
            row={rows().find((r) => r.citekey === selected()) ?? null}
            editing={editing()}
            onEdit={setEditing}
            onCloseEdit={() => setEditing(null)}
          />
        </div>
      </Show>
    </div>
  );
}

function emptyText(f: CitationFilter): string {
  switch (f) {
    case "cited":
      return t("citations.nothingCited");
    case "uncited":
      return t("citations.everythingCited");
    case "needs-fix":
      return t("citations.nothingToFix");
    default:
      return t("citations.noReferences");
  }
}

/** 07S "Open Manuscript": the chapter where citations are typed. */
function openManuscript(projectId: string) {
  router.navigate({ kind: "project", projectId, view: "manuscript" });
}

const COLUMNS: Array<{ label: string; col: CitationCol; class: string }> = [
  { label: "Reference", col: "reference", class: s.cRef! },
  { label: "Year", col: "year", class: s.cYear! },
  { label: "Used in", col: "used", class: s.cUsed! },
  { label: "Status", col: "status", class: s.cStatus! },
];

function Row(props: {
  row: CitationRow;
  selected: boolean;
  selectMode: boolean;
  checked: boolean;
  onClick: (e: MouseEvent) => void;
  onOpen: () => void;
  onCheck: (v: boolean) => void;
  onChip: (c: UsageChip) => void;
  onFixKey: (to: string) => void;
}) {
  const broken = () => isBroken(props.row);
  const issue = () => primaryIssue(props.row);
  const suggestion = () => props.row.issues.find((i) => i.kind === "key-not-found")?.suggestion ?? null;
  return (
    <div
      role="row"
      data-key={props.row.citekey}
      data-flip-key={props.row.citekey}
      aria-selected={props.selected}
      class={cx(s.row, props.selected && s.selected)}
      onClick={(e) => props.onClick(e)}
      onDblClick={(e) => !e.metaKey && !e.shiftKey && !e.ctrlKey && props.onOpen()}
    >
      <Show when={props.selectMode}>
        <div class={s.cCheck} data-check-col role="gridcell" onClick={(e) => e.stopPropagation()}>
          <Checkbox
            checked={props.checked}
            onChange={props.onCheck}
            ariaLabel={`Select ${props.row.citekey}`}
            class={s.check}
          />
        </div>
      </Show>
      <div role="gridcell" class={cx(s.cNum, s.num, broken() && s.numBroken, props.selected && !broken() && s.numSelected)}>
        {numberLabel(props.row)}
      </div>
      <div class={s.cRef} role="gridcell">
        <Show
          when={!broken()}
          fallback={
            <>
              <div class={s.missing}>
                {t("research.noEntryWithThisKey")}
                <Show when={suggestion()}>
                  {(to) => (
                    <>
                      {"  "}
                      <button
                        type="button"
                        class={s.didYouMean}
                        onClick={(e) => {
                          e.stopPropagation();
                          props.onFixKey(to());
                        }}
                      >
                        {t("research.didYouMean")} {to()}?
                      </button>
                    </>
                  )}
                </Show>
              </div>
              <div class={s.keyBroken}>@{props.row.citekey}</div>
            </>
          }
        >
          <div class={s.title}>{props.row.title || props.row.citekey}</div>
          <div class={s.meta}>
            <span class={cx(s.key, props.selected && s.keySelected)}>@{props.row.citekey}</span>
            <Show when={rowMeta(props.row)}>
              {"   "}
              {rowMeta(props.row)}
            </Show>
          </div>
        </Show>
      </div>
      <div role="gridcell" class={cx(s.cYear, s.year, props.row.year == null && s.yearNone)}>{props.row.year ?? "—"}</div>
      <div class={cx(s.cUsed, s.chips)} role="gridcell">
        <For each={chips(props.row.used_in)}>
          {(c) => (
            <button
              type="button"
              class={cx(s.chip, c.broken && s.chipBroken, props.selected && !c.broken && s.chipOnSelected)}
              title={`${c.file} · line ${c.line}`}
              onClick={(e) => {
                e.stopPropagation();
                props.onChip(c);
              }}
            >
              {c.broken ? `${c.label} · l. ${c.line}` : c.label}
            </button>
          )}
        </For>
      </div>
      <div class={s.cStatus} role="gridcell">
        <Show
          when={issue()}
          fallback={
            <span class={s.status}>
              <CheckStatus size={14} class={s.okIcon} />
              {t("research.complete")}
            </span>
          }
        >
          {(i) => (
            <span
              class={cx(s.status, s.statusIssue, i().severity === "error" ? s.statusError : s.statusWarning)}
              title={i().message ?? undefined}
            >
              <span class={s.dot} aria-hidden="true" />
              {i().label}
            </span>
          )}
        </Show>
      </div>
    </div>
  );
}

/** One chip per file (broken usages keep their line); at most two (the column is 120 wide), in chapter order. */
export function chips(used: readonly UsageChip[]): UsageChip[] {
  const out: UsageChip[] = [];
  for (const u of used) {
    if (!u.broken && out.some((c) => !c.broken && c.file === u.file)) continue;
    out.push(u);
  }
  return out.slice(0, 2);
}

