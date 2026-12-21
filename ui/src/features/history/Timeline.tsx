/**
 * 05A right timeline column (280 px): day eyebrows, milestone flag rows,
 * autosave rows, collapsed runs of more than three autosaves, infinite scroll.
 * Click selects (compare with the previous point), ⌘-click compares two rows,
 * ↑/↓ move. The loading skeleton appears only after 300 ms (05K).
 */
import { createEffect, createMemo, createSignal, For, Match, on, onCleanup, onMount, Show, Switch } from "solid-js";
import type { AnimationPlaybackControls } from "motion";
import { ChevronDownSmall, MilestoneFlag } from "~/design/icons";
import { cx } from "~/components/lib/overlay";
import { instantMotion, move, reducedMotion, setInstant } from "~/design/motion";
import { t } from "~/i18n";
import type { HistoryEntry } from "~/ipc/client";
import { autosaveMeta, autosaveRunText, buildRows, fmt, showsWords, vLabel, type TimelineRow } from "./model";
import s from "./Timeline.module.css";

export type TimelineProps = {
  entries: readonly HistoryEntry[];
  selected: string | null;
  expanded: readonly string[];
  hasMore: boolean;
  loading: boolean;
  onSelect: (id: string, meta: boolean) => void;
  onToggleRun: (key: string) => void;
  onMove: (delta: 1 | -1, visible: string[]) => void;
  onLoadMore: () => void;
  onOpenPdf?: (entry: HistoryEntry) => void;
};

export function Timeline(props: TimelineProps) {
  let scroller!: HTMLDivElement;
  let listEl!: HTMLDivElement;
  let sentinel!: HTMLDivElement;
  const rows = createMemo(() => buildRows(props.entries, new Set(props.expanded)));
  // 05K/perf: mount the first rows now, then spread the rest over frames so one
  // navigation never blocks on 100 rows of Solid work (bench: 226 ms frame).
  const REVEAL_STEP = 24;
  const [revealed, setRevealed] = createSignal(REVEAL_STEP);
  const visibleRows = createMemo(() => rows().slice(0, revealed()));
  createEffect(
    on(rows, () => setRevealed(REVEAL_STEP), { defer: true }),
  );
  createEffect(() => {
    if (revealed() >= rows().length) return;
    const t = window.setTimeout(() => setRevealed((n) => n + REVEAL_STEP), 0);
    onCleanup(() => window.clearTimeout(t));
  });
  const visibleIds = () => rows().flatMap((r) => (r.type === "entry" ? [r.entry.id] : []));

  // ── Selection marker (C7): one highlight glides between rows ──────────────
  // The new row is marked selected at once; while the marker travels, its own
  // background stays transparent so only the moving highlight is visible (no
  // tint left behind). At rest the marker is gone and the row owns the tint.
  let ghost: HTMLDivElement | undefined;
  let ghostAnim: AnimationPlaybackControls | undefined;
  const rowEl = (id: string) =>
    Array.from(listEl?.querySelectorAll<HTMLElement>("[data-entry]") ?? []).find((el) => el.dataset.entry === id);
  const clearMarker = () => {
    ghostAnim?.stop();
    ghostAnim = undefined;
    ghost?.remove();
    ghost = undefined;
    listEl?.classList.remove(s.markerSlide!);
  };
  createEffect(
    on(
      () => props.selected,
      (id, prev) => {
        clearMarker();
        if (prev === undefined || !id || !prev || reducedMotion() || instantMotion()) return;
        const from = rowEl(prev);
        const to = rowEl(id);
        if (!from || !to) return;
        const top = from.offsetTop;
        const height = from.offsetHeight;
        const end = to.offsetTop;
        const scaleY = height ? to.offsetHeight / height : 1;
        if (Math.abs(end - top) < 0.5 && Math.abs(scaleY - 1) < 0.01) return;
        const el = document.createElement("div");
        el.className = s.markerGhost!;
        el.style.height = `${height}px`;
        el.style.transformOrigin = "top left";
        listEl.append(el);
        listEl.classList.add(s.markerSlide!);
        ghost = el;
        queueMicrotask(() => {
          if (ghost !== el) return;
          setInstant(el, { y: top, scaleY: 1 });
          ghostAnim = move(el, { y: end, scaleY }, "default");
          const done = () => {
            if (ghost === el) clearMarker();
          };
          ghostAnim.finished.then(done, done);
        });
      },
    ),
  );
  onCleanup(clearMarker);

  // 05K: no skeleton flash for fast (cached) lists.
  const [slow, setSlow] = createSignal(false);
  onMount(() => {
    const t = window.setTimeout(() => setSlow(true), 300);
    onCleanup(() => window.clearTimeout(t));
  });
  const showSkeleton = () => props.loading && !props.entries.length && slow();

  onMount(() => {
    if (typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver(
      (list) => {
        if (list.some((e) => e.isIntersecting) && props.hasMore && !props.loading) props.onLoadMore();
      },
      { root: scroller, rootMargin: "400px 0px" },
    );
    io.observe(sentinel);
    onCleanup(() => io.disconnect());
  });

  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    props.onMove(e.key === "ArrowDown" ? 1 : -1, visibleIds());
    requestAnimationFrame(() => scroller.querySelector<HTMLElement>(`[aria-current="true"]`)?.scrollIntoView({ block: "nearest" }));
  };

  return (
    <div ref={scroller} class={s.timeline}>
      <Show
        when={!showSkeleton()}
        fallback={
          <div class={s.skeletonList} aria-label={t("history.timeline.loading")} aria-busy="true">
            <For each={[0, 1, 2, 3, 4, 5]}>
              {() => (
                <div class={s.skeletonRow}>
                  <span class={s.skeletonDot} />
                  <span class={s.skeletonBar} />
                  <span class={s.skeletonBarShort} />
                </div>
              )}
            </For>
          </div>
        }
      >
        <div ref={listEl} class={s.list} role="list" aria-label={t("history.timeline.label")} tabIndex={0} onKeyDown={onKeyDown}>
          <For each={visibleRows()}>
            {(row) => (
              <Switch>
                <Match when={row.type === "day" && row}>{(r) => <DayRow label={r().label} first={r().first} />}</Match>
                <Match when={row.type === "autosaves" && row}>
                  {(r) => <RunRow row={r()} onToggle={() => props.onToggleRun(r().key)} />}
                </Match>
                <Match when={row.type === "entry" && row}>
                  {(r) => (
                    <EntryRow
                      entry={r().entry}
                      selected={props.selected === r().entry.id}
                      onSelect={(meta) => props.onSelect(r().entry.id, meta)}
                      onOpenPdf={props.onOpenPdf}
                    />
                  )}
                </Match>
              </Switch>
            )}
          </For>
        </div>
      </Show>
      <div ref={sentinel} class={s.sentinel} aria-hidden="true" />
    </div>
  );
}

function DayRow(props: { label: string; first: boolean }) {
  return (
    <div class={cx(s.day, props.first && s.dayFirst)} role="listitem">
      <span class={s.eyebrow}>{props.label}</span>
    </div>
  );
}

function RunRow(props: { row: Extract<TimelineRow, { type: "autosaves" }>; onToggle: () => void }) {
  return (
    <div role="listitem">
      <button type="button" class={cx(s.row, s.run)} aria-expanded={props.row.expanded} onClick={() => props.onToggle()}>
        <span class={s.slot}>
          <span class={s.nodeAutosave} />
        </span>
        <span class={s.runBody}>
          <span class={s.runText}>{autosaveRunText(props.row.entries)}</span>
        </span>
        <ChevronDownSmall class={cx(s.chevron, props.row.expanded && s.chevronOpen)} size={10} />
      </button>
    </div>
  );
}

function EntryRow(props: {
  entry: HistoryEntry;
  selected: boolean;
  onSelect: (meta: boolean) => void;
  onOpenPdf?: (entry: HistoryEntry) => void;
}) {
  const e = () => props.entry;
  const select = (ev: MouseEvent) => props.onSelect(ev.metaKey || ev.ctrlKey);
  return (
    <Show
      when={e().kind !== "autosave"}
      fallback={
        <div
          class={cx(s.row, s.autosave, props.selected && s.selected)}
          role="listitem"
          aria-current={props.selected ? "true" : undefined}
          data-entry={e().id}
          onClick={select}
        >
          <span class={s.slot}>
            <span class={s.nodeAutosave} />
          </span>
          <span class={s.autosaveBody}>
            <span class={s.head}>
              <span class={s.autosaveTitle}>{e().title}</span>
              <span class={s.time}>{e().time_label}</span>
            </span>
            <span class={s.meta}>
              <span class={s.version}>{autosaveMeta(e())}</span>
            </span>
          </span>
        </div>
      }
    >
      <div
        class={cx(s.row, s.entry, props.selected && s.selected)}
        role="listitem"
        aria-current={props.selected ? "true" : undefined}
        data-entry={e().id}
        data-kind={e().kind}
        onClick={select}
      >
        <span class={cx(s.slot, e().milestone && s.slotMilestone)}>
          <Node entry={e()} />
        </span>
        <span class={s.body}>
          <span class={s.head}>
            <span class={cx(s.title, e().kind === "milestone" && s.titleStrong)}>{e().title}</span>
            <span class={s.time}>{e().time_label}</span>
          </span>
          <span class={s.meta}>
            <Show when={vLabel(e())}>
              <span class={cx(s.version, props.selected && s.versionSelected)}>{vLabel(e())}</span>
            </Show>
            <Show when={showsWords(e()) && (e().words_added || e().words_removed)}>
              <Show when={e().words_added}>
                <span class={s.added}>
                  {e().words_removed
                    ? `+${fmt(e().words_added)}`
                    : t("history.timeline.addedWords", { count: fmt(e().words_added) })}
                </span>
              </Show>
              <Show when={e().words_removed}>
                <span class={s.removed}>{t("history.timeline.removedWords", { count: fmt(e().words_removed) })}</span>
              </Show>
            </Show>
            <Show when={!showsWords(e()) && e().meta}>
              <span class={s.detail}>{e().meta}</span>
            </Show>
            <Show when={e().milestone?.pill}>
              {(pill) => (
                <button
                  type="button"
                  class={s.pill}
                  title={
                    e().milestone?.export_file
                      ? t("history.timeline.openPdf")
                      : e().label
                        ? t("history.timeline.reexport", { label: e().label ?? "" })
                        : t("history.timeline.pdfGone")
                  }
                  onClick={(ev) => {
                    ev.stopPropagation();
                    props.onOpenPdf?.(e());
                  }}
                >
                  {pill()}
                </button>
              )}
            </Show>
          </span>
        </span>
      </div>
    </Show>
  );
}

function Node(props: { entry: HistoryEntry }) {
  return (
    <Switch>
      <Match when={props.entry.kind === "milestone"}>
        <span class={s.nodeMilestone}>
          <MilestoneFlag color="var(--c-bg)" />
        </span>
      </Match>
      <Match when={props.entry.kind === "autosave"}>
        <span class={s.nodeAutosave} />
      </Match>
      <Match when={true}>
        <span class={s.nodeVersion} />
      </Match>
    </Switch>
  );
}
