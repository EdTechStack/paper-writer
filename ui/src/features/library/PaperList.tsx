import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
/**
 * Library table (01A/01B/01E/01I, 00G): sortable header row (checkbox column in
 * Select mode) + virtualized rows (pending
 * imports on top, papers, the drop-zone row at the end). Row height 52; rows
 * matched through a highlight (01E) grow and are measured.
 */
import { createVirtualizer } from "@tanstack/solid-virtual";
import { createEffect, createMemo, createSignal, For, Match, on, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";
import { cx } from "~/components";
import { CheckBold } from "~/design/icons";
import { flip, insertRow, toggleLane } from "~/design/motion";
import type { PendingImport } from "~/ipc/client";
import { ariaSort, nextSort, sortArrow } from "~/features/tables/sort";
import { CitedCell, highlightColor, Marked, MissingPdfCell, ProjectCell, ReadCell } from "./Cells";
import type { Library } from "./controller";
import { PendingSpinner, Upload } from "./icons";
import { headerCheck, metaLine, NATURAL_DIR, pendingAction, pendingStatus, rowKey, selectAll, type AllPapersRow, type LibraryCol } from "./model";
import { cachedLibraryScroll, isDownloading, rememberLibraryScroll, takeFresh } from "./store";
import { call, commands } from "~/ipc/client";
import s from "./PaperList.module.css";

type Item = { kind: "pending"; p: PendingImport } | { kind: "paper"; row: AllPapersRow; key: string } | { kind: "footer" };

type Slot = { index: number; start: number };

export type PaperListProps = {
  lib: Library;
  /** Drop-zone row at the end (01A; hidden while dropping, in search and on All Papers). */
  footer: boolean;
  onRowClick: (key: string, e: MouseEvent, toggle?: boolean) => void;
  onOpen: (row: AllPapersRow) => void;
  onRowPointerDown?: (key: string, e: PointerEvent) => void;
  scrollRef?: (el: HTMLDivElement) => void;
};

export function RowCheck(props: { state: "off" | "on" | "some"; onToggle: (e: MouseEvent) => void; label: string }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={props.state === "some" ? "mixed" : props.state === "on"}
      aria-label={props.label}
      class={cx(s.check, props.state === "on" && s.checkOn, props.state === "some" && s.checkSome)}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        props.onToggle(e);
      }}
    >
      <Switch>
        <Match when={props.state === "on"}>
          <CheckBold size={10} strokeWidth={1.6} color="#FFFFFF" />
        </Match>
        <Match when={props.state === "some"}>
          <span class={s.dashMark} />
        </Match>
      </Switch>
    </button>
  );
}

const COLUMNS: Array<{ label: string; col: LibraryCol; class: string }> = [
  { label: "Title", col: "title", class: s.colTitle! },
  { label: "Project", col: "project", class: s.colProject! },
  { label: "Year", col: "year", class: s.colYear! },
  { label: "Read", col: "read", class: s.colRead! },
  { label: "Cited in", col: "cited", class: s.colCited! },
];

export function PaperList(props: PaperListProps) {
  const lib = props.lib;
  let scroller!: HTMLDivElement;

  const items = (): Item[] => {
    const out: Item[] = lib.pending().map((p) => ({ kind: "pending" as const, p }));
    for (const row of lib.rows()) out.push({ kind: "paper", row, key: rowKey(row, lib.across()) });
    if (props.footer) out.push({ kind: "footer" });
    return out;
  };

  const virtualizer = createVirtualizer({
    get count() {
      return items().length;
    },
    getScrollElement: () => scroller,
    estimateSize: (i) => {
      const it = items()[i];
      if (!it) return 52;
      if (it.kind === "footer") return 78;
      if (it.kind === "paper" && it.row.search_match?.highlight) return 75;
      return 52;
    },
    getItemKey: (i) => {
      const it = items()[i];
      return !it ? i : it.kind === "pending" ? `pending:${it.p.id}` : it.kind === "paper" ? it.key : "footer";
    },
    overscan: 8,
    initialRect: { width: 880, height: 760 },
  });

  const slots = createMemo(() => new Map<string | number | bigint, Slot>(virtualizer.getVirtualItems().map((vi) => [vi.key, { index: vi.index, start: vi.start }])));
  const slotKeys = () => [...slots().keys()];

  /** Keep the focused row in view (arrow keys). */
  createEffect(
    on(
      () => lib.selection().focus,
      (f, prev) => {
        if (!f) return;
        const i = items().findIndex((it) => it.kind === "paper" && it.key === f);
        if (i < 0) return;
        if (prev === undefined || prev === null) {
          // The opening selection keeps the list at the top (designs: newest/queue first);
          // only an explicit reveal (07A "Show in Library") scrolls the row into view.
          if (lib.revealed() === f) requestAnimationFrame(() => virtualizer.scrollToIndex(i, { align: "center" }));
          return;
        }
        virtualizer.scrollToIndex(i, { align: "auto" });
      },
      { defer: true },
    ),
  );

  // Coming back from the reader: the list starts where it was (owner review 4).
  onMount(() => {
    const top = cachedLibraryScroll(lib.projectId());
    if (top) queueMicrotask(() => (scroller.scrollTop = top));
    const onScroll = () => rememberLibraryScroll(lib.projectId(), scroller.scrollTop);
    scroller.addEventListener("scroll", onScroll, { passive: true });
    onCleanup(() => scroller.removeEventListener("scroll", onScroll));
  });

  const header = () => headerCheck(lib.selection(), lib.order().length);
  const focus = () => lib.selection().focus;

  // 05b B4: Select mode (owner 2026-12-04). The checkbox lane slides in from
  // the left with a small bounce; only cells that really move (the title) glide,
  // the right columns stay put. Leaving: the checkboxes vanish at once and the title glides back (see `toggleLane`).
  const [lane, setLane] = createSignal(lib.selectMode());
  let wasSelect: boolean | undefined;
  createEffect(
    on(
      () => lib.selectMode(),
      (selecting) => {
        const first = wasSelect === undefined;
        wasSelect = selecting;
        if (first) return;
        toggleLane(selecting, {
          rows: () => Array.from(document.querySelectorAll<HTMLElement>("[data-select-row]")),
          isLane: (cell) => cell.hasAttribute("data-check-cell"),
          ignore: (cell) => cell.classList.contains(s.flash!),
          mount: setLane,
        });
      },
    ),
  );

  return (
    <div class={s.table} role="grid" aria-label={lib.across() ? t("library.allPapersTable") : t("library.table")} aria-rowcount={lib.order().length}>
      <div class={s.header} role="row" data-select-row>
        <Show when={lane()}>
          <span class={s.colCheck} role="columnheader" data-check-cell>
            <RowCheck
              label={header() === "all" ? t("library.deselectAll") : t("library.selectAll")}
              state={header() === "all" ? "on" : header() === "some" ? "some" : "off"}
              onToggle={() =>
                lib.setSelection(
                  header() === "none" ? selectAll(lib.order(), lib.selection()) : { keys: new Set(), anchor: focus(), focus: focus() },
                )
              }
            />
          </span>
        </Show>
        <For each={COLUMNS.filter((c) => lib.across() || c.col !== "project")}>
          {(c) => (
            <span class={c.class} role="columnheader" aria-sort={ariaSort(lib.sort(), c.col)}>
              <button
                type="button"
                class={cx(s.eyebrow, s.sortable, lib.sort()?.col === c.col && s.sorted)}
                onClick={() => void flip(scroller, () => lib.setSort(nextSort(lib.sort(), c.col, NATURAL_DIR[c.col])))}
              >
                {c.label}
                <Show when={lib.sort()?.col === c.col}>
                  <span class={s.sortMark}>{sortArrow(lib.sort()!.dir)}</span>
                </Show>
              </button>
            </span>
          )}
        </For>
      </div>
      <div
        ref={(el) => {
          scroller = el;
          props.scrollRef?.(el);
        }}
        role="rowgroup"
        class={s.scroller}
        tabIndex={0}
        aria-label={lib.across() ? t("library.allPapersTable") : t("library.table")}
      >
        <div class={s.spacer} role="presentation" style={{ height: `${virtualizer.getTotalSize()}px` }}>
          {/* One element per paper, not per position: a reused element keeps being measured for
              the paper it had before, and the rows end up on top of each other. */}
          <For each={slotKeys()}>
            {(key) => {
              const vi = createMemo<Slot>((prev) => slots().get(key) ?? prev, slots().get(key)!);
              const item = () => items()[vi().index];
              return (
                <div
                  role="presentation"
                  class={s.slot}
                  data-index={vi().index}
                  ref={(el) => queueMicrotask(() => el.isConnected && virtualizer.measureElement(el))}
                  style={{ transform: `translateY(${vi().start}px)` }}
                >
                  <Show when={item()}>
                    {(it) => (
                      <Switch>
                        <Match when={it().kind === "pending" && (it() as Extract<Item, { kind: "pending" }>)}>
                          {(p) => <PendingRow p={p().p} across={lib.across()} selectMode={lane()} lib={lib} />}
                        </Match>
                        <Match when={it().kind === "paper" && (it() as Extract<Item, { kind: "paper" }>)}>
                          {(p) => (
                            <PaperRowView
                              row={p().row}
                              rowKey={p().key}
                              across={lib.across()}
                              selectMode={lane()}
                              selected={lib.selectMode() ? lib.selection().keys.has(p().key) : focus() === p().key}
                              checked={lib.selection().keys.has(p().key)}
                              onClick={(e, toggle) => props.onRowClick(p().key, e, toggle)}
                              onOpen={() => props.onOpen(p().row)}
                              onPointerDown={(e) => props.onRowPointerDown?.(p().key, e)}
                            />
                          )}
                        </Match>
                        <Match when={it().kind === "footer"}>
                          <DropZoneRow />
                        </Match>
                      </Switch>
                    )}
                  </Show>
                </div>
              );
            }}
          </For>
        </div>
      </div>
    </div>
  );
}

function PaperRowView(props: {
  row: AllPapersRow;
  rowKey: string;
  across: boolean;
  /** Select mode (01I): checkbox column. */
  selectMode: boolean;
  /** Accent-soft background: the selected row (Select mode: every checked row). */
  selected: boolean;
  /** Checkbox on (Select mode). */
  checked: boolean;
  onClick: (e: MouseEvent, toggle?: boolean) => void;
  onOpen: () => void;
  onPointerDown: (e: PointerEvent) => void;
}) {
  let el!: HTMLDivElement;
  let flash!: HTMLSpanElement;
  const m = () => props.row.search_match;
  onMount(() => {
    // Overview §8 rule 7: a new row expands in and flashes accent-soft (1.2 s).
    if (!takeFresh(props.row.project_id, props.row.citekey)) return;
    insertRow(el, flash);
  });
  return (
    <div
      ref={el}
      role="row"
      aria-selected={props.checked}
      class={cx(s.row, props.selected && s.selected, !!m()?.highlight && s.tall)}
      data-row-key={props.rowKey}
      data-flip-key={props.rowKey}
      data-select-row
      onPointerDown={(e) => props.onPointerDown(e)}
      onClick={(e) => props.onClick(e)}
      onDblClick={(e) => !e.metaKey && !e.shiftKey && !e.ctrlKey && props.onOpen()}
    >
      <span ref={flash} class={s.flash} aria-hidden="true" />
      <Show when={props.selectMode}>
        <span class={s.colCheck} role="gridcell" data-check-cell>
          <RowCheck label={`Select ${props.row.title}`} state={props.checked ? "on" : "off"} onToggle={(e) => props.onClick(e, true)} />
        </span>
      </Show>
      <span class={cx(s.colTitle, s.titleCell)} role="gridcell">
        <span class={s.titleLine}>
          <span class={cx(s.title, (props.selected || props.row.is_new) && s.titleStrong)}>
            <Marked text={props.row.title} ranges={m()?.title} />
          </span>
          <Show when={props.row.is_new}>
            <span class={cx(s.newBadge, props.selected && s.newBadgeOnAccent)}>{t("research.nEW")}</span>
          </Show>
        </span>
        <span class={s.meta}>
          <span class={cx(s.key, props.row.is_new && s.keyStrong)}>@{props.row.citekey}</span>
          <Show when={metaLine(props.row)}>
            <span class={s.sep}>·</span>
            <span class={s.metaText}>
              <Marked text={props.row.authors_short} ranges={m()?.authors} />
              {props.row.venue ? ` · ${props.row.venue}` : ""}
            </span>
          </Show>
        </span>
        <Show when={m()?.highlight}>
          {(h) => (
            <span class={s.hlLine}>
              <span class={s.hlBar} style={{ background: h().color === "yellow" ? "var(--c-hl-match)" : highlightColor(h().color) }} />
              <span class={s.hlText}>
                {t("research.highlight")}<Marked text={h().text} ranges={h().ranges} class={s.hlHit} />”<span class={s.hlPage}>{t("research.p")} {h().page + 1}</span>
              </span>
            </span>
          )}
        </Show>
      </span>
      <Show when={props.across}>
        <span class={s.cell} role="gridcell">
          <ProjectCell projectId={props.row.project_id} fallback={props.row.project_title} others={props.row.other_projects} onAccent={props.selected} />
        </span>
      </Show>
      <span class={cx(s.colYear, s.year)} role="gridcell">{props.row.year ?? "—"}</span>
      <Show
        when={props.row.attachment_status === "missing" && !props.across}
        fallback={
          <>
            <span class={s.cell} role="gridcell">
              <ReadCell reading={props.row.reading} percent={props.row.percent} onAccent={props.selected} />
            </span>
            <span class={s.cell} role="gridcell">
              <CitedCell chips={props.row.cited_in} onAccent={props.selected} />
            </span>
          </>
        }
      >
        <span class={s.missingCell} role="gridcell">
          <MissingPdfCell
            downloading={isDownloading(props.row.project_id, props.row.citekey)}
            onAccent={props.selected}
          />
        </span>
      </Show>
    </div>
  );
}

/** 01B: spinner + "Fetching metadata…" + file name (mono) + shimmering placeholder bars. */
function PendingRow(props: { p: PendingImport; across: boolean; selectMode: boolean; lib: Library }) {
  const failed = () => props.p.state === "failed" || props.p.state === "offline";
  const action = () => pendingAction(props.p);
  const retry = () => {
    const pid = props.lib.projectId();
    if (pid) void call(commands.importRetry(pid));
  };
  const show = () => props.p.citekey && props.lib.reveal(props.p.citekey);
  return (
    <div class={cx(s.row, s.pending)} role="row" aria-busy={!failed()} data-flip-key={`pending:${props.p.id}`} data-select-row>
      <Show when={props.selectMode}>
        <span class={cx(s.colCheck, s.center)} role="gridcell" data-check-cell>
          <Show when={!failed()} fallback={<span class={s.warnDot} />}>
            <PendingSpinner class={s.spin} />
          </Show>
        </span>
      </Show>
      <span class={cx(s.colTitle, s.pendingCell)} role="gridcell">
        <span class={s.pendingTop}>
          <Show when={failed() && !props.selectMode}>
            <span class={s.warnDot} />
          </Show>
          <span class={s.pendingTitle}>{pendingStatus(props.p)}</span>
          <Show when={action()}>
            {" · "}
            <button
              type="button"
              class={s.pendingAction}
              onClick={(e) => {
                e.stopPropagation();
                if (action() === "retry") retry();
                else if (action() === "show") show();
                else props.lib.reveal(props.p.label);
              }}
            >
              {action() === "retry"
                ? t("library.retry")
                : action() === "show"
                  ? t("research.show")
                  : t("library.addDetails")}
            </button>
          </Show>
          <span class={s.fileName}>{props.p.label}</span>
        </span>
        <Show when={!failed() && props.p.state !== "duplicate"}>
          <span class={s.bars}>
            <span class={cx(s.shimmer, s.shimmerAccent)} style={{ width: "132px" }} />
            <span class={cx(s.shimmer, s.shimmerGrey)} style={{ width: "220px" }} />
          </span>
        </Show>
      </span>
      <Show when={props.across}>
        <span class={s.colProject} role="gridcell" />
      </Show>
      <span class={s.colYear} role="gridcell">
        <span class={s.yearBar} />
      </span>
      <span class={s.colRead} role="gridcell">
        <span class={s.readBar} />
      </span>
      <span class={s.colCited} role="gridcell" />
    </div>
  );
}

/** 01A: "Drop PDFs anywhere, or paste a DOI / arXiv link" + "⌘V TO PASTE". */
function DropZoneRow(): JSX.Element {
  return (
    <div class={s.footerWrap} role="row" data-flip-key="footer">
      <div class={s.dropRow} role="gridcell">
        <span class={s.dropIcon}>
          <Upload color="var(--c-accent)" />
        </span>
        <span class={s.dropText}>
          <span class={s.dropTitle}>{t("research.dropPDFsAnywhereOrPasteA")}</span>
          <span class={s.dropSub}>{t("research.metadataCiteKeyAndBibTeXAre2")}</span>
        </span>
        <span class={s.pasteHint}>{t("research.vToPaste", { paste: KEY_LABELS.paste })}</span>
      </div>
    </div>
  );
}
