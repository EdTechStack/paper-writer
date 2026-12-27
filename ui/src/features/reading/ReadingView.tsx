import { t } from "~/i18n";
/**
 * 01D Reading queue: In progress (most recently opened first; large rows with
 * a mini page, progress and "Continue ›") and Up next (the To Read collection
 * in queue order; drag to reorder, 1:1 with `spring.momentum` on drop), plus
 * the inspector variant (progress, time read, where you left off; right-aligned
 * "Continue", Issue 3b §B3 — citing happens in the editor).
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { Button, EmptyState, Spinner } from "~/components";
import { ChevronRightTiny, Copy } from "~/design/icons";
import { createVelocityTracker, markZoomSource, move, setInstant } from "~/design/motion";
import { openPaper } from "~/features/reader";
import { markMounted } from "~/features/reader/api";
import { thumbUrl } from "~/features/reader/geometry";
import { blockedTarget } from "~/features/reader/keyTarget";
import { matchCommand } from "~/shell/shortcuts";
import { addedLabel, ago, colorVar, pageOf, quoted, readFor } from "~/features/reader/format";
import { acquirePaperStore, paperStore } from "~/features/reader/store";
import { useNarrowWindow } from "~/features/tables/narrow";
import { Upload } from "~/features/library/icons";
import { call, commands, events, inTauri, type CollectionDto, type ReadingQueue, type ReadingRow } from "~/ipc/client";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { now } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { toast } from "~/components";
import { dragOffset, dropSlot, moveItem, shiftFor, slotAt } from "./reorder";
import { readingSnapshot, rememberReadingCollections, rememberReadingQueue, rememberReadingScroll, rememberReadingView } from "./store";
import s from "./Reading.module.css";

/** Up next rows shown before "Show all". */
export const UP_NEXT_PREVIEW = 5;
const ROW_H = 54;

export function ReadingView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  // Coming back from the reader: the last queue is on screen from frame one
  // (owner review 4); `load` then refreshes it quietly in place.
  const kept = readingSnapshot(projectId());
  const [queue, setQueue] = createSignal<ReadingQueue | null>(kept?.queue ?? null);
  const [error, setError] = createSignal<string | null>(null);
  const [collections, setCollections] = createSignal<CollectionDto[]>(kept?.collections ?? []);
  const [selected, setSelected] = createSignal<string | null>(kept?.selected ?? null);
  const narrow = useNarrowWindow();
  const [showAll, setShowAll] = createSignal(kept?.showAll ?? false);

  const load = async (id: string) => {
    const [q, c] = await Promise.all([call(commands.readingQueue(id)), call(commands.libraryCollections(id))]);
    if (q.ok) {
      setQueue(q.data);
      setError(null);
      rememberReadingQueue(id, q.data, c.ok ? c.data : []);
    } else setError(q.error.message);
    if (c.ok) {
      setCollections(c.data);
      rememberReadingCollections(id, c.data);
    }
  };
  createEffect(() => rememberReadingView(projectId(), { selected: selected(), showAll: showAll() }));

  let scroller: HTMLDivElement | undefined;
  onMount(() => {
    if (!scroller) return;
    const top = kept?.scrollTop ?? 0;
    if (top) queueMicrotask(() => (scroller!.scrollTop = top));
    const onScroll = () => rememberReadingScroll(projectId(), scroller!.scrollTop);
    scroller.addEventListener("scroll", onScroll, { passive: true });
    onCleanup(() => scroller?.removeEventListener("scroll", onScroll));
  });
  createEffect(on(projectId, (id) => id && void load(id)));
  onMount(() => {
    if (!inTauri) return;
    let un: (() => void) | undefined;
    void events.libraryChanged
      .listen((e) => {
        if (e.payload.project_id === projectId() && e.payload.kind !== "highlights") void load(projectId());
      })
      .then((u) => (un = u));
    onCleanup(() => un?.());
  });
  onMount(() => markMounted("reading"));

  const moveSelected = (delta: 1 | -1, rowKey: string | null): boolean => {
    const q = queue();
    if (!q) return false;
    const rows = showAll() ? q.up_next : q.up_next.slice(0, UP_NEXT_PREVIEW);
    const key = rowKey ?? selected();
    const from = rows.findIndex((r) => r.paper.citekey === key);
    if (from < 0) return false;
    const to = from + delta;
    if (to < 0 || to >= rows.length) return true;
    void reorder(from, to);
    return true;
  };

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (blockedTarget(e.target)) return;
      const id = matchCommand(e, "reader");
      if (id !== "reading.move-up" && id !== "reading.move-down") return;
      const target = e.target as Element | null;
      const rowKey =
        target?.closest?.("[data-next-key]")?.getAttribute("data-next-key") ??
        document.activeElement?.closest?.("[data-next-key]")?.getAttribute("data-next-key") ??
        null;
      if (moveSelected(id === "reading.move-up" ? -1 : 1, rowKey)) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const current = createMemo(() => {
    const q = queue();
    if (!q) return null;
    const all = [...q.in_progress, ...q.up_next];
    return all.find((r) => r.paper.citekey === selected()) ?? all[0] ?? null;
  });

  // The inspector's paper detail reads PDF metadata on first open; wait for it,
  // otherwise the capture races a cold PDFium call.
  useScreenReady(
    () =>
      (!!queue() || !!error()) &&
      (!current() || !paperStore(projectId(), current()!.paper.citekey).detail().loading),
  );

  useToolbar(() => ({
    title: "Reading",
    subtitle: queue() ? `${queue()!.in_progress.length} in progress · ${queue()!.to_read_total} to read` : undefined,
  }));

  const reorder = async (from: number, to: number) => {
    const q = queue();
    if (!q || from === to) return;
    const prev = q;
    const up = moveItem(q.up_next, from, to);
    setQueue({ ...q, up_next: up });
    rememberReadingQueue(projectId(), { ...q, up_next: up }, collections());
    const r = await call(commands.readingReorder(projectId(), up.map((x) => x.paper.citekey)));
    if (!r.ok) {
      setQueue(prev);
      toast.show({ title: "Couldn't reorder", meta: r.error.message, tone: "error" });
    }
  };

  return (
    <div class={s.page}>
      <div ref={scroller} class={s.queue}>
        <Show
          when={queue()}
          fallback={
            <Show when={error()} fallback={<div class={s.center}><Spinner /></div>}>
              {(e) => <EmptyState title={t("research.theReadingQueueIsnTAvailable")} message={e()} />}
            </Show>
          }
        >
          {(q) => (
            <>
              <div class={s.section} style={{ "padding-top": "8px" }}>
                <div class={s.sectionTitle}>
                  <span class={s.sectionName}>{t("research.inProgress")}</span>
                  <span class={s.sectionCount}>{q().in_progress.length}</span>
                </div>
                <span class={s.sectionHint}>{t("research.mostRecentlyOpenedFirst")}</span>
              </div>
              <Show when={q().in_progress.length} fallback={<div class={s.emptyRow}>{t("research.nothingInProgressOpenAPaper")}</div>}>
                <For each={q().in_progress}>
                  {(row) => (
                    <ProgressRow
                      row={row}
                      selected={current()?.paper.citekey === row.paper.citekey}
                      onSelect={() => setSelected(row.paper.citekey)}
                      onContinue={() => openPaper(projectId(), row.paper.citekey, { page: row.reading.page })}
                    />
                  )}
                </For>
              </Show>
              <div class={s.section} style={{ "padding-top": "40px" }}>
                <div class={s.sectionTitle}>
                  <span class={s.sectionName}>{t("research.upNext")}</span>
                  <span class={s.sectionCount}>
                    {t("research.from2")} <span class={s.sectionStrong}>{t("research.toRead")}</span> · {q().to_read_total}
                  </span>
                </div>
                <span class={s.sectionHint}>{t("research.dragToReorder")}</span>
              </div>
              <UpNext
                rows={showAll() ? q().up_next : q().up_next.slice(0, UP_NEXT_PREVIEW)}
                selected={current()?.paper.citekey ?? null}
                onSelect={setSelected}
                onOpen={(row) => openPaper(projectId(), row.paper.citekey, { page: row.reading.page })}
                onReorder={(a, b) => void reorder(a, b)}
              />
              <Show when={!showAll() && q().to_read_total > UP_NEXT_PREVIEW}>
                <button type="button" class={s.showAll} onClick={() => setShowAll(true)}>
                  {t("research.showAll")} {q().to_read_total}
                  <ChevronRightTiny strokeWidth={1.4} />
                </button>
              </Show>
            </>
          )}
        </Show>
      </div>
      <Show when={!narrow() && current()}>
        {(row) => <Inspector projectId={projectId()} row={row()} collections={collections()} />}
      </Show>
    </div>
  );
}

/** 54×70 mini page with the paper's highlight colors as hint lines (01D). */
function MiniPage(props: { hints: readonly ReadingRow["highlight_hints"][number][] }) {
  const line = (i: number) => (i === 4 ? props.hints[0] : undefined);
  return (
    <div class={s.mini} aria-hidden="true">
      <div class={s.miniHead} />
      <div class={s.miniHead} style={{ width: "70%", "align-self": "center" }} />
      <For each={[2, 3, 4, 5, 6, 7]}>
        {(i) => (
          <div
            class={line(i) ? s.miniHint : s.miniLine}
            style={{
              ...(line(i) ? { background: `var(--c-hl-${line(i)}-hint)` } : {}),
              ...(i === 2 ? { "margin-top": "4px" } : {}),
              ...(i === 6 ? { width: "86%" } : {}),
            }}
          />
        )}
      </For>
    </div>
  );
}

function ProgressRow(props: { row: ReadingRow; selected: boolean; onSelect: () => void; onContinue: () => void }) {
  const r = () => props.row;
  const meta = () => [r().paper.authors_short, [r().paper.venue, r().paper.year].filter(Boolean).join(" ")].filter(Boolean).join(" · ");
  let rowEl!: HTMLDivElement;
  const open = () => {
    markZoomSource(rowEl);
    props.onContinue();
  };
  return (
    <div
      ref={rowEl}
      class={s.progressRow}
      classList={{ [s.progressSelected!]: props.selected }}
      tabIndex={0}
      onClick={props.onSelect}
      onDblClick={open}
      onKeyDown={(e) => e.key === "Enter" && open()}
    >
      <MiniPage hints={r().highlight_hints} />
      <div class={s.rowMain}>
        <div class={s.rowTitle}>{r().paper.title}</div>
        <div class={s.rowKey}>@{r().paper.citekey}</div>
        <div class={s.rowMeta}>{meta()}</div>
        <div class={s.progress}>
          <div class={s.track} classList={{ [s.trackSelected!]: props.selected }}>
            <div class={s.fill} style={{ width: `${Math.min(100, r().reading.percent)}%` }} />
          </div>
          <span class={s.progressText}>
            {pageOf(r().reading.page, r().page_count)} <span class={s.muted}>· {r().reading.percent}%</span>
          </span>
        </div>
      </div>
      <div class={s.when}>{ago(r().reading.last_opened, now())}</div>
      <button
        type="button"
        class={s.continue}
        onClick={(e) => {
          e.stopPropagation();
          open();
        }}
      >
        {t("research.continue")}
        <ChevronRightTiny />
      </button>
    </div>
  );
}

/** Up next rows with 1:1 drag reorder. */
function UpNext(props: {
  rows: ReadingRow[];
  selected: string | null;
  onSelect: (key: string) => void;
  onOpen: (row: ReadingRow) => void;
  onReorder: (from: number, to: number) => void;
}) {
  const els: HTMLElement[] = [];
  const [dragging, setDragging] = createSignal<number | null>(null);
  let drag: { from: number; y0: number; id: number; slot: number; moved: boolean } | null = null;
  const vel = createVelocityTracker();

  const onDown = (i: number) => (e: PointerEvent) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    drag = { from: i, y0: e.clientY, id: e.pointerId, slot: i, moved: false };
    vel.reset();
    vel.push(e.clientY);
  };
  const onMove = (e: PointerEvent) => {
    if (!drag || e.pointerId !== drag.id) return;
    const dy = e.clientY - drag.y0;
    if (!drag.moved) {
      if (Math.abs(dy) < 4) return;
      drag.moved = true;
      setDragging(drag.from);
      els[drag.from]?.setPointerCapture?.(e.pointerId);
    }
    vel.push(e.clientY);
    const n = props.rows.length;
    setInstant(els[drag.from]!, { y: dragOffset(dy, drag.from, n, ROW_H) });
    const slot = slotAt(dy, drag.from, n, ROW_H);
    if (slot !== drag.slot) {
      drag.slot = slot;
      els.forEach((el, i) => i !== drag!.from && move(el, { y: shiftFor(i, drag!.from, slot, ROW_H) }));
    }
  };
  const onUp = (e: PointerEvent) => {
    const d = drag;
    drag = null;
    if (!d || !d.moved) return;
    const n = props.rows.length;
    const v = vel.velocity();
    const slot = dropSlot(e.clientY - d.y0, v, d.from, n, ROW_H);
    els.forEach((el, i) => i !== d.from && move(el, { y: shiftFor(i, d.from, slot, ROW_H) }));
    const el = els[d.from]!;
    void move(el, { y: (slot - d.from) * ROW_H }, "momentum", v).finished.then(() => {
      setDragging(null);
      // Commit: the DOM reorders to the same visual positions, then transforms reset.
      els.forEach((x) => setInstant(x, { y: 0 }));
      props.onReorder(d.from, slot);
    });
  };

  return (
    <div class={s.upNext} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
      <Show
        when={props.rows.length}
        fallback={
          <div class={s.toReadEmpty}>
            <div class={s.toReadEmptyIcon} aria-hidden="true">
              <Upload />
            </div>
            <p class={s.toReadEmptyTitle}>{t("reading.toReadEmptyTitle")}</p>
            <p class={s.toReadEmptyMeta}>{t("reading.toReadEmptyMeta")}</p>
          </div>
        }
      >
        <For each={props.rows}>
          {(row, i) => (
            <div
              ref={(el) => (els[i()] = el)}
              class={s.nextRow}
              classList={{ [s.nextSelected!]: props.selected === row.paper.citekey, [s.lifted!]: dragging() === i() }}
              data-next-key={row.paper.citekey}
              tabIndex={0}
              onPointerDown={onDown(i())}
              onClick={() => props.onSelect(row.paper.citekey)}
              onDblClick={() => {
                markZoomSource(els[i()]!);
                props.onOpen(row);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  markZoomSource(els[i()]!);
                  props.onOpen(row);
                }
              }}
            >
              <div class={s.num}>{i() + 1}</div>
              <div class={s.rowMain}>
                <div class={s.nextTitle}>{row.paper.title}</div>
                <div class={s.nextMeta}>
                  <span class={s.nextKey}>@{row.paper.citekey}</span>
                  {"  ·  "}
                  {[row.paper.authors_short, [row.paper.venue, row.paper.year].filter(Boolean).join(" ")].filter(Boolean).join(" · ")}
                </div>
              </div>
              <div class={s.pages}>{row.page_count ? `${row.page_count} pages` : ""}</div>
              <div class={s.added}>{addedLabel(row.paper.added, now())}</div>
            </div>
          )}
        </For>
      </Show>
    </div>
  );
}

function Inspector(props: { projectId: string; row: ReadingRow; collections: CollectionDto[] }) {
  const { store: paper, release } = acquirePaperStore(props.projectId, props.row.paper.citekey);
  onCleanup(release);
  const store = () => paper;
  const detail = () => store().detail().data;
  const reading = () => detail()?.reading ?? props.row.reading;

  const collection = () => {
    const ids = detail()?.collections ?? [];
    return props.collections.find((c) => ids.includes(c.id) && !c.queue) ?? props.collections.find((c) => ids.includes(c.id));
  };
  const authors = () => {
    const d = detail();
    if (!d) return props.row.paper.authors_short;
    const names = d.authors.map((a) => [a.given, a.family].filter(Boolean).join(" "));
    const list = names.length > 3 ? `${names.slice(0, 3).join(", ")}, et al.` : names.join(", ");
    const venue = [d.row.venue, d.row.year].filter(Boolean).join(" ");
    return venue ? `${list} — ${venue}` : list;
  };
  const opened = () => [ago(reading().last_opened, now()), readFor(reading().seconds_read)].filter(Boolean).join(" · ") || "Not opened yet";
  const started = () => reading().state !== "unread" || reading().page > 0;
  const copyKey = () => void navigator.clipboard?.writeText(`@${props.row.paper.citekey}`).then(() => toast.show({ title: "Copied cite key" }));
  let asideEl!: HTMLElement;

  return (
    <aside ref={asideEl} class={s.inspector} aria-label={t("research.paper")}>
      <div class={s.hero}>
        <Show when={detail()?.pdf_sha} fallback={<div class={s.heroPage} />}>
          {(sha) => <img class={s.heroPage} src={thumbUrl(props.projectId, sha())} alt="" draggable={false} />}
        </Show>
      </div>
      <div class={s.inspTitleBlock}>
        <div class={s.inspTitle}>{props.row.paper.title}</div>
        <div class={s.inspKey}>@{props.row.paper.citekey}</div>
        <div class={s.inspAuthors}>{authors()}</div>
      </div>
      <div class={s.kv}>
        <div class={s.kvRow}>
          <span class={s.kvKey}>{t("research.citeKey")}</span>
          <span class={s.kvCite}>@{props.row.paper.citekey}</span>
          <button type="button" class={s.copy} aria-label={t("research.copyCiteKey")} onClick={copyKey}>
            <Copy size={14} />
          </button>
        </div>
        <Show when={collection()}>
          {(c) => (
            <div class={s.kvRow}>
              <span class={s.kvKey}>{t("research.collection")}</span>
              <span class={s.kvValue}>
                <span class={s.collDot} classList={{ [s.collRing!]: !c().color }} style={c().color ? { background: c().color! } : {}} />
                {c().name}
              </span>
            </div>
          )}
        </Show>
        <div class={s.kvRow}>
          <span class={s.kvKey}>{t("research.progress")}</span>
          <span class={s.kvValue}>
            {pageOf(reading().page, props.row.page_count)} · {reading().percent}%
          </span>
        </div>
        <div class={s.kvRow}>
          <span class={s.kvKey}>{t("research.opened")}</span>
          <span class={s.kvValue}>{opened()}</span>
        </div>
      </div>
      <div class={s.left}>
        <div class={s.leftHead}>
          <span class={s.leftTitle}>{started() ? "Where you left off" : "Highlights"}</span>
          <span class={s.leftMeta}>
            {t("research.p")} {reading().page + 1} · {props.row.paper.highlight_count} {t("research.highlights2")}
          </span>
        </div>
        <For each={(detail()?.highlights ?? []).slice(0, 2)}>
          {(h) => (
            <div class={s.hlRow}>
              <div class={s.hlBar} style={{ background: colorVar(h.color) }} />
              <div class={s.hlBody}>
                <div class={s.hlQuote}>{quoted(h.text)}</div>
                <Show when={h.note}>
                  <div class={s.hlNote}>{t("research.note2")} {h.note}</div>
                </Show>
              </div>
            </div>
          )}
        </For>
      </div>
      <div class={s.actions}>
        <Button
          variant="primary"
          onClick={() => {
            markZoomSource(asideEl);
            openPaper(props.projectId, props.row.paper.citekey, { page: reading().page });
          }}
        >
          {started() ? "Continue" : "Start reading"}
        </Button>
      </div>
    </aside>
  );
}
