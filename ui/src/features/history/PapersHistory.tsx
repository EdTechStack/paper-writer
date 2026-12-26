/**
 * 05G / 05H History — Papers: the Reader-like PDF page with NEW / EDITED /
 * REMOVED marks and margin cards (changed-paper switcher), or the added &
 * removed paper list with "Bring back".
 */
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { Button, Spinner } from "~/components";
import { cx } from "~/components/lib/overlay";
import bottom from "~/components/BottomBar.module.css";
import { ChevronLeftSmall, ChevronRightSmall, PillDown, PillUp, RestoreArrow } from "~/design/icons";
import { PdfPage } from "~/features/reader/PdfPage";
import { bounds, currentPage, layoutPages, scrollTopFor, tileScale, toBox } from "~/features/reader/geometry";
import { CARD_GAP, layoutMargin } from "~/features/reader/marginLayout";
import type { HighlightChangeDto, HistoryEntry, MarginNoteChangeDto, PaperChangeDto, PapersCompareDto, ReaderDoc } from "~/ipc/client";
import { isTextTarget } from "~/shell/actions";
import { t, tn } from "~/i18n";
import { api } from "./api";
import { CompareChips } from "./CompareChips";
import { fmt, paperListSummary, sideLabel, stepChange } from "./model";
import s from "./PapersHistory.module.css";

export type PapersHistoryProps = {
  projectId: string;
  entries: readonly HistoryEntry[];
  base: HistoryEntry | null;
  target: HistoryEntry;
  now: Date;
  onPickBase: (entry: HistoryEntry) => void;
  onRestore: (entry: HistoryEntry, files: string[] | null) => void;
  onSettled?: (settled: boolean) => void;
};

export function PapersHistory(props: PapersHistoryProps) {
  const [selected, setSelected] = createSignal(0);
  const [markIndex, setMarkIndex] = createSignal(0);
  const pairKey = () => (props.base ? `${props.base.id}>${props.target.id}` : null);
  // Results carry the pair they belong to: a slow answer for the previous point
  // must never paint over the new one (owner review 4c #2).
  const [data] = createResource(pairKey, async (key) => {
    const [base, target] = key.split(">");
    return { key, result: await api().papersCompare(props.projectId, base!, target!) };
  });
  const dto = (): PapersCompareDto | null => {
    const r = data();
    return r && r.key === pairKey() && r.result.ok ? r.result.data : null;
  };
  const compareFailed = () => {
    const r = data();
    return !!r && r.key === pairKey() && !r.result.ok;
  };
  const papers = (): PaperChangeDto[] => dto()?.papers ?? [];
  const modified = () => papers().filter((p) => p.status === "modified");
  const addedRemoved = () => papers().filter((p) => p.status === "added" || p.status === "removed");
  // A point that added or removed papers shows the 05H list ("Bring back"); annotations show the PDF.
  const listView = () => addedRemoved().length > 0;
  const paper = () => modified()[Math.min(selected(), Math.max(0, modified().length - 1))] ?? null;
  const marks = () => (paper() ? changedMarks(paper()!) : []);
  const mark = () => marks()[markIndex()] ?? null;
  const count = (status: string) => marks().filter((h) => h.status === status).length;

  // Same for the PDF: a doc from the previous paper is never shown beside the new one.
  const docKey = () => {
    const p = paper();
    const pair = pairKey();
    return !listView() && p && pair ? `${pair}|${p.citekey}` : null;
  };
  const [doc] = createResource(docKey, async (key) => {
    const citekey = key.slice(key.indexOf("|") + 1);
    const result = await api().readerOpen(props.projectId, citekey).catch(() => ({
      ok: false as const,
      error: { message: t("history.papers.pdfMissing") },
    }));
    return { key, result };
  });
  const readerDoc = (): ReaderDoc | null => {
    const r = doc();
    return r && r.key === docKey() && r.result.ok ? r.result.data : null;
  };
  const docFailed = () => {
    const r = doc();
    return !!r && r.key === docKey() && !r.result.ok;
  };

  createEffect(
    on(pairKey, () => {
      setSelected(0);
      setMarkIndex(0);
    }),
  );
  createEffect(on(modified, () => setMarkIndex(0)));
  createEffect(() => {
    const n = modified().length;
    if (selected() > Math.max(0, n - 1)) setSelected(Math.max(0, n - 1));
  });
  createEffect(() => {
    if (!dto()) props.onSettled?.(false);
    else if (listView()) props.onSettled?.(true);
  });

  const pickPaper = (i: number) => {
    setSelected(Math.min(Math.max(0, i), Math.max(0, modified().length - 1)));
    setMarkIndex(0);
  };
  const restoreFiles = () => (paper() ? [paper()!.file] : null);
  const go = (delta: 1 | -1) => {
    if (listView()) return;
    const n = stepChange(markIndex() + 1, marks().length, delta);
    if (n) setMarkIndex(n - 1);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || isTextTarget(e.target)) return;
    if (document.querySelector("[data-overlay-layer] [role=dialog]")) return;
    if (e.key === "j" || e.key === "J") go(1);
    else if (e.key === "k" || e.key === "K") go(-1);
    else return;
    e.preventDefault();
  };
  document.addEventListener("keydown", onKey);
  onCleanup(() => document.removeEventListener("keydown", onKey));

  const focusPage = () => mark()?.page ?? paper()?.first_change_page ?? 0;
  const location = () => {
    if (listView()) return paperListSummary(dto()?.papers_added ?? 0, dto()?.papers_removed ?? 0, sideLabel(props.base));
    const p = paper();
    if (!p) return "";
    const pages = readerDoc()?.page_count;
    return t("history.papers.location", {
      authors: p.authors,
      year: p.year ? t("history.papers.locationYear", { year: p.year }) : "",
      page: focusPage() + 1,
      pages: pages ? t("history.papers.locationPages", { pages }) : "",
    });
  };

  return (
    <section class={s.pane} aria-label={t("history.papers.label")}>
      <CompareChips
        entries={props.entries}
        base={props.base}
        target={props.target}
        now={props.now}
        location={location()}
        onPickBase={props.onPickBase}
        leading={
          <Show when={!listView() && modified().length}>
            <div class={s.switcher} role="group" aria-label={t("history.papers.changedPapers")}>
              <button
                type="button"
                class={s.switchButton}
                aria-label={t("history.papers.previousPaper")}
                disabled={selected() === 0}
                onClick={() => pickPaper(selected() - 1)}
              >
                <ChevronLeftSmall />
              </button>
              <span class={s.switchLabel}>
                {t("history.papers.switcher", {
                  title: paper() ? shortTitle(paper()!) : "",
                  current: modified().length ? selected() + 1 : 0,
                  total: modified().length,
                })}
              </span>
              <button
                type="button"
                class={s.switchButton}
                aria-label={t("history.papers.nextPaper")}
                disabled={selected() >= modified().length - 1}
                onClick={() => pickPaper(selected() + 1)}
              >
                <ChevronRightSmall />
              </button>
            </div>
          </Show>
        }
        right={
          <Show when={props.base && props.base.id !== "now" ? props.base : null}>
            {(b) => (
              <Button variant="secondary" class={s.restore} onClick={() => props.onRestore(b(), restoreFiles())}>
                {t("history.papers.restore", { label: sideLabel(b()) })}
              </Button>
            )}
          </Show>
        }
      />

      <Show
        when={papers().length}
        fallback={
          <div class={s.empty}>
            <Show when={compareFailed()} fallback={<Show when={data.loading}><Spinner size={18} /></Show>}>
              <span>{t("history.papers.compareFailed")}</span>
            </Show>
          </div>
        }
      >
        <Show
          when={!listView()}
          fallback={
            <PaperList
              papers={papers()}
              onBringBack={(p) => {
                if (props.base) props.onRestore(props.base, [p.file]);
              }}
            />
          }
        >
          <Show when={paper()}>
            {(p) => (
              <Show
                when={readerDoc()}
                fallback={
                  <div class={s.empty}>
                    <Show when={docFailed()} fallback={<Show when={doc.loading}><Spinner size={18} /></Show>}>
                      <span>{t("history.papers.pdfMissing")}</span>
                    </Show>
                  </div>
                }
              >
                {(d) => (
                  <PaperPages
                    projectId={props.projectId}
                    doc={d()}
                    paper={p()}
                    mark={mark()}
                    onSettled={(v) => props.onSettled?.(v)}
                  />
                )}
              </Show>
            )}
          </Show>
        </Show>

        <Show when={!listView()}>
        <div class={cx(bottom.bar, bottom.line, bottom.center, s.pill)} role="toolbar" aria-label={t("history.papers.changes")}>
          <Show when={count("added")}>
            <span class={s.pillAdded}>{tn("history.papers.addedHighlights", count("added"))}</span>
          </Show>
          <Show when={count("modified")}>
            <span class={s.pillText}>{t("history.papers.editedHighlights", { count: fmt(count("modified")) })}</span>
          </Show>
          <Show when={count("removed")}>
            <span class={s.pillRemoved}>{t("history.papers.removedHighlights", { count: fmt(count("removed")) })}</span>
          </Show>
          <Show when={marks().length}>
            <span class={s.pillDivider} />
            <span class={s.pillText}>
              {t("history.papers.changeOf", { current: Math.max(1, markIndex() + 1), total: fmt(marks().length) })}
            </span>
            <span class={s.pillNav}>
              <button type="button" class={s.pillButton} aria-label={t("history.papers.previousChange")} title={t("history.papers.previousChange")} onClick={() => go(-1)}>
                <PillUp />
              </button>
              <button type="button" class={s.pillButton} aria-label={t("history.papers.nextChange")} title={t("history.papers.nextChange")} onClick={() => go(1)}>
                <PillDown />
              </button>
            </span>
          </Show>
        </div>
        </Show>
      </Show>
    </section>
  );
}

function shortTitle(p: PaperChangeDto): string {
  return p.title.split(":")[0]!.trim();
}

/** Changed marks in change order: NEW, EDITED, REMOVED. */
function changedMarks(p: PaperChangeDto): HighlightChangeDto[] {
  const rank = (s: string) => (s === "added" ? 0 : s === "modified" ? 1 : 2);
  return p.all_highlights
    .filter((h) => h.status !== "unchanged")
    .slice()
    .sort((a, b) => rank(a.status) - rank(b.status) || a.page - b.page);
}

function PaperPages(props: {
  projectId: string;
  doc: ReaderDoc;
  paper: PaperChangeDto;
  mark: HighlightChangeDto | null;
  onSettled: (settled: boolean) => void;
}) {
  // Page + margin-note rail share the content width like the Reader (02A): the
  // page fits the space left of the rail, so nothing is clipped (05G).
  const RAIL_W = 392;
  /** 02A: the card's first text line sits on the highlight's line. */
  const CARD_LIFT = 20;
  const [width, setWidth] = createSignal(964);
  const [viewPage, setViewPage] = createSignal(0);
  const [heights, setHeights] = createSignal<Record<string, number>>({});
  let scroller: HTMLDivElement | undefined;
  onMount(() => {
    if (!scroller || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => setWidth(scroller!.clientWidth || 964));
    ro.observe(scroller);
    onCleanup(() => ro.disconnect());
  });
  const pageWidth = () => Math.max(320, width() - RAIL_W);
  const k = () => pageWidth() / (props.doc.pages[0]?.w ?? 612);
  const layout = () => layoutPages(props.doc.pages, k(), 16, 0);
  const focus = () => props.mark?.page ?? props.paper.first_change_page;
  const pageMarks = (page: number) => props.paper.all_highlights.filter((h) => h.page === page);
  const notes = () => props.paper.margin_notes.filter((n) => n.page === viewPage());
  const noteId = (n: MarginNoteChangeDto, i: number) => `${n.highlight_id}:${n.page}:${n.status}:${i}`;
  const railTop = () => layout().boxes[Math.min(viewPage(), layout().boxes.length - 1)]?.top ?? 0;
  /** Desired y of a card inside the rail: its highlight's first line, like the Reader (02A). */
  const noteTop = (n: MarginNoteChangeDto) => {
    const h = props.paper.all_highlights.find((x) => x.id === n.highlight_id);
    const b = h ? bounds(h.rects) : null;
    return b ? b.y0 * k() - CARD_LIFT : 56 + notes().indexOf(n) * 96;
  };
  const placements = createMemo(() =>
    layoutMargin(
      notes().map((n, i) => ({
        id: noteId(n, i),
        y: noteTop(n),
        height: heights()[noteId(n, i)] ?? 78,
      })),
      undefined,
      CARD_GAP,
      56,
    ),
  );
  const railHeight = () => {
    let end = 56;
    for (const [id, y] of placements()) end = Math.max(end, y + (heights()[id] ?? 78));
    return end + 8;
  };
  const track = (id: string) => (el: HTMLElement) => {
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => setHeights((prev) => ({ ...prev, [id]: el.offsetHeight })));
    ro.observe(el);
    onCleanup(() => ro.disconnect());
  };

  let readyTimer: number | undefined;
  const pageReady = () => {
    if (readyTimer) return;
    readyTimer = window.setTimeout(() => props.onSettled(true), 120);
  };
  onCleanup(() => window.clearTimeout(readyTimer));

  let raf = 0;
  const onScroll = () => {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      if (!scroller) return;
      const page = currentPage(layout().boxes, scroller.scrollTop, scroller.clientHeight);
      if (page !== viewPage()) setViewPage(page);
    });
  };
  onCleanup(() => cancelAnimationFrame(raf));

  createEffect(() => {
    const d = props.doc;
    const mark = props.mark;
    window.clearTimeout(readyTimer);
    readyTimer = undefined;
    let frames = 0;
    let timer: number | undefined;
    // Another paper or a closed view ends this run.
    onCleanup(() => window.clearTimeout(timer));
    const attempt = () => {
      if (!scroller) {
        if (frames++ < 60) timer = window.setTimeout(attempt, 16);
        return;
      }
      if (scroller.scrollHeight <= scroller.clientHeight && frames++ < 60) {
        timer = window.setTimeout(attempt, 16);
        return;
      }
      const page = mark?.page ?? props.paper.first_change_page;
      setViewPage(page);
      const y = mark?.rects.length ? Math.min(...mark.rects.map((r) => Number(r.y0 ?? 0))) : 0;
      // Keep a little of the page above the change so the heading stays visible (05G).
      scroller.scrollTop = Math.max(0, scrollTopFor(layout().boxes, page, k(), y, 0) - 110);
      // Fallback if the bitmap never reports; normally PdfPage's onReady fires first.
      timer = window.setTimeout(() => props.onSettled(true), 4500);
    };
    void d;
    timer = window.setTimeout(attempt, 0);
  });

  const scale = () => tileScale(k(), 2);

  return (
    <div class={s.paperCanvas}>
      <div ref={scroller} class={s.paperScroll} role="region" aria-label={t("history.papers.pagesRegion")} tabIndex={0} onScroll={onScroll}>
        <div class={s.paperColumn} style={{ height: `${layout().height}px`, width: `${width()}px` }}>
          <For each={layout().boxes}>
            {(box) => (
              <div class={s.paperPageWrap} style={{ top: `${box.top}px`, left: "0" }}>
                <PdfPage
                  projectId={props.projectId}
                  sha={props.doc.sha}
                  box={{ ...box, top: 0 }}
                  left={0}
                  k={k()}
                  scale={pageMarks(box.page).length ? scale() : null}
                  text={false}
                  highlights={pageMarks(box.page).map(toHighlightDto)}
                  selected={null}
                  hits={[]}
                  activeHit={null}
                  draft={null}
                  area={null}
                  onReady={box.page === focus() ? pageReady : undefined}
                />
                <div class={s.markLayer}>
                  <For each={pageMarks(box.page).filter((h) => h.status !== "unchanged")}>
                    {(h) => <Mark h={h} k={k()} />}
                  </For>
                </div>
              </div>
            )}
          </For>
          <Show when={notes().length}>
            <div
              class={s.notesRail}
              style={{ top: `${railTop()}px`, left: `${pageWidth()}px` }}
            >
              <div class={s.railHead}>
                <span>{t("history.papers.railHead", { page: viewPage() + 1 })}</span>
                <span>{tn("history.papers.railChanged", notes().length)}</span>
              </div>
              <div class={s.railCards} style={{ height: `${railHeight()}px` }}>
                <For each={notes()}>
                  {(n, i) => (
                    <RailNote
                      n={n}
                      citekey={props.paper.citekey}
                      top={placements().get(noteId(n, i())) ?? 56}
                      track={track(noteId(n, i()))}
                    />
                  )}
                </For>
              </div>
            </div>
          </Show>
        </div>
      </div>
    </div>
  );
}

function Mark(props: { h: HighlightChangeDto; k: number }) {
  const box = () => {
    if (!props.h.rects.length) return null;
    const rs = props.h.rects.map(toBox);
    return {
      x0: Math.min(...rs.map((r) => r.x0)),
      y0: Math.min(...rs.map((r) => r.y0)),
      x1: Math.max(...rs.map((r) => r.x1)),
      y1: Math.max(...rs.map((r) => r.y1)),
    };
  };
  return (
    <Show when={box()}>
      {(b) => (
        <>
          <div
            class={s.mark}
            data-status={props.h.status}
            style={{
              left: `${b().x0 * props.k}px`,
              top: `${b().y0 * props.k}px`,
              width: `${(b().x1 - b().x0) * props.k}px`,
              height: `${(b().y1 - b().y0) * props.k}px`,
            }}
          />
          <span
            class={s.markTag}
            data-status={props.h.status}
            style={{ left: `${Math.max(2, b().x0 * props.k - 76)}px`, top: `${b().y0 * props.k}px` }}
          >
            {props.h.status === "added"
              ? t("history.papers.tag.new")
              : props.h.status === "modified"
                ? t("history.papers.tag.edited")
                : t("history.papers.tag.removed")}
          </span>
          <Show when={props.h.status === "removed"}>
            <span
              class={s.markText}
              style={{
                left: `${b().x0 * props.k + 2}px`,
                top: `${b().y0 * props.k}px`,
                width: `${(b().x1 - b().x0) * props.k - 4}px`,
                height: `${(b().y1 - b().y0) * props.k}px`,
              }}
            >
              {props.h.quote}
            </span>
          </Show>
        </>
      )}
    </Show>
  );
}

function RailNote(props: {
  n: MarginNoteChangeDto;
  citekey: string;
  top: number;
  track: (el: HTMLElement) => void;
}) {
  return (
    <div ref={props.track} class={s.railCard} data-status={props.n.status} style={{ top: `${props.top}px` }}>
      <span class={s.railBar} data-status={props.n.status} />
      <div class={s.railBody}>
        <div class={s.railTop}>
          <span class={s.railPage}>{t("history.papers.markPage", { page: props.n.page + 1 })}</span>
          <Show when={props.n.status === "added"}>
            <span class={s.tag_added}>{t("history.papers.tag.newUpper")}</span>
          </Show>
          <Show when={props.n.status === "modified"}>
            <span class={s.tag_modified}>{t("history.papers.tag.editedUpper")}</span>
          </Show>
          <Show when={props.n.status === "removed"}>
            <span class={s.tag_removed}>{t("history.papers.tag.removedUpper")}</span>
          </Show>
        </div>
        <p class={s.railText}>
          <Spans spans={props.n.spans} />
        </p>
        <span class={s.cite}>@{props.citekey}</span>
      </div>
    </div>
  );
}

function Spans(props: { spans: readonly { kind: string; text: string }[] }) {
  return (
    <For each={props.spans}>
      {(span) => <span class={span.kind === "insert" ? s.ins : span.kind === "delete" ? s.del : undefined}>{span.text}</span>}
    </For>
  );
}

function PaperList(props: {
  papers: readonly PaperChangeDto[];
  onBringBack: (p: PaperChangeDto) => void;
}) {
  const added = () => props.papers.filter((p) => p.status === "added");
  const removed = () => props.papers.filter((p) => p.status === "removed");
  return (
    <div class={s.listCanvas}>
      <div class={s.listSheet} role="table" aria-label={t("history.papers.listLabel")}>
        <div class={s.tableHead} role="row">
          <span role="columnheader">{t("history.papers.columnTitle")}</span>
          <span role="columnheader" class={s.colYear}>{t("history.papers.columnYear")}</span>
          <span role="columnheader" class={s.colCollection}>{t("history.papers.columnCollection")}</span>
          <span role="columnheader" class={s.colAction} />
        </div>
        <Show when={added().length}>
          <div class={s.sectionHead}>
            <span class={s.sectionTitle}>{t("history.papers.added")}</span>
            <span class={s.sectionMeta}>· {added().length}</span>
          </div>
          <For each={added()}>{(p) => <PaperRow p={p} onBringBack={props.onBringBack} />}</For>
        </Show>
        <Show when={removed().length}>
          <div class={s.sectionHead}>
            <span class={s.sectionTitle}>{t("history.papers.removed")}</span>
            <span class={s.sectionMeta}>· {removed().length}</span>
          </div>
          <For each={removed()}>{(p) => <PaperRow p={p} onBringBack={props.onBringBack} />}</For>
        </Show>
        <p class={s.note}>
          {t("history.papers.bringBackNote", {
            count: props.papers.find((p) => p.status === "removed")?.highlight_count ?? 0,
          })}
        </p>
      </div>
    </div>
  );
}

function PaperRow(props: { p: PaperChangeDto; onBringBack: (p: PaperChangeDto) => void }) {
  const p = () => props.p;
  return (
    <div class={s.paperRow} role="row" data-status={p().status}>
      <span class={s.rowBar} />
      <span class={s.rowBody}>
        <span class={s.rowTitle}>{p().title}</span>
        <span class={s.rowMeta}>
          <span class={s.cite}>@{p().citekey}</span>
          <span class={s.rowDot}>·</span>
          <span>{p().authors}</span>
          <Show when={p().venue}>
            {(v) => (
              <>
                <span class={s.rowDot}>·</span>
                <span>{v()}</span>
              </>
            )}
          </Show>
        </span>
      </span>
      <span class={s.colYear}>{p().year ?? ""}</span>
      <span class={s.colCollection}>
        <Show when={p().collections.length}>
          <span class={s.collection}>
            <span class={s.collectionDot} />
            {p().collections[0]}
          </span>
        </Show>
      </span>
      <span class={s.colAction}>
        <Show when={p().status === "removed"}>
          <button type="button" class={s.bringBack} onClick={() => props.onBringBack(p())}>
            <RestoreArrow size={12} /> {t("history.papers.bringBack")}
          </button>
        </Show>
      </span>
    </div>
  );
}

function toHighlightDto(h: HighlightChangeDto) {
  return {
    id: h.id,
    citekey: "",
    page: h.page,
    color: h.color,
    kind: h.kind,
    text: h.quote,
    rects: h.rects,
    section: h.section,
    note: h.note,
    note_cites: [],
    used_in: [],
    created: new Date().toISOString(),
    edited: null,
  };
}
