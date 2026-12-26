/**
 * 05A / 05I History — Writing: the Write-like rendered page with change marks
 * (Rendered | Source), the compare header (v23 → v24, "Chapter 3 · page 23",
 * Restore), the floating change pill and the base picker.
 */
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, Show } from "solid-js";
import { Button, SegmentedControl, Spinner } from "~/components";
import { cx } from "~/components/lib/overlay";
import { PillDown, PillUp } from "~/design/icons";
import bottom from "~/components/BottomBar.module.css";
import { t } from "~/i18n";
import { move, reducedMotion, setInstant } from "~/design/motion";
import { type DiffChangeDto, type DiffFileDto, type HistoryEntry, type RenderedDiffDto } from "~/ipc/client";
import { rewriteSchemeUrl } from "~/ipc/scheme";
import { isTextTarget } from "~/shell/actions";
import { projectById } from "~/shell/stores";
import { peekWriteSession, previewUrl } from "~/features/write/session";
import { changeAt, loadRendered, loadSource, scrollTargetFor } from "./compare";
import { CompareChips } from "./CompareChips";
import { fmt, pillWords, sideLabel, stepChange, unmarkedParts } from "./model";
import { focusUnmarkedOf, holdPreparingOf } from "./store";
import { SourceDiff, type SourceDiffHandle } from "./SourceDiff";
import s from "./WritingCompare.module.css";

/** Rendered page width in the pane (05A "Diff Page": 600). */
export const PAGE_W = 600;
const PAGE_GAP = 16;
const CANVAS_TOP = 8;
/** A4 portrait fallback when the engine did not report a page size. */
const PAGE_W_PT = 595;
const PAGE_H_PT = 842;

export type CompareMode = "rendered" | "source";

export type WritingCompareProps = {
  projectId: string;
  entries: readonly HistoryEntry[];
  base: HistoryEntry | null;
  target: HistoryEntry;
  now: Date;
  onPickBase: (entry: HistoryEntry) => void;
  onRestore: (entry: HistoryEntry, files: string[]) => void;
  /** Rendered (or failed) — gates the snapshot. */
  onSettled?: (settled: boolean) => void;
  initialMode?: CompareMode;
};

export function WritingCompare(props: WritingCompareProps) {
  const [mode, setMode] = createSignal<CompareMode>(props.initialMode ?? "rendered");
  const [current, setCurrent] = createSignal(0);
  const [scrolledLocation, setScrolledLocation] = createSignal<string | null>(null);
  // The snapshot gates on this: the first change must be on screen, not page 1.
  const [scrollSettled, setScrollSettled] = createSignal(false);
  // Page images load after layout; don't capture a blank page (the screenshot gate waits for them).
  const [loadedUrls, setLoadedUrls] = createSignal<ReadonlySet<string>>(new Set<string>());
  const [pageTimeout, setPageTimeout] = createSignal(false);
  const [currentPage, setCurrentPage] = createSignal(0);
  const [spinner, setSpinner] = createSignal(false);
  const [holdSettled, setHoldSettled] = createSignal(false);
  let canvas: HTMLDivElement | undefined;
  let content: HTMLDivElement | undefined;
  let source: SourceDiffHandle | undefined;

  const latex = () => projectById(props.projectId)?.engine === "latex";
  /** 05A-tex-preparing deep link: hold the quiet first-open state. */
  const holdPreparing = () => latex() && holdPreparingOf(props.projectId);
  const focusUnmarked = () => latex() && focusUnmarkedOf(props.projectId);

  const pair = () => (props.base ? { base: props.base.id, target: props.target.id } : null);
  const [render, { refetch: refetchRender }] = createResource(pair, (p) => loadRendered(props.projectId, p.base, p.target));
  const diff = (): RenderedDiffDto | null => {
    const r = render();
    return r?.status === "ready" ? r.diff : null;
  };
  const fallback = () =>
    diff()?.fallback ?? (render()?.status === "error" ? t("history.writing.fallback") : null);
  const effectiveMode = (): CompareMode => (fallback() ? "source" : mode());
  const preparing = () =>
    effectiveMode() === "rendered" && (holdPreparing() || (!diff() && (render.loading || render() == null)));

  /** The last successful build of the current project: the unmarked page while latexdiff runs. */
  const plainPages = () => {
    if (!latex() || (!preparing() && !holdPreparing())) return [];
    const pages = peekWriteSession(props.projectId)?.compile()?.pages ?? [];
    return pages.map((p, index) => ({
      index,
      width_pt: p.width_pt,
      height_pt: p.height_pt,
      url: previewUrl(props.projectId, index, p.hash, true),
    }));
  };
  const shownPages = () => (holdPreparing() ? plainPages() : (diff()?.pages ?? plainPages()));

  // The pill explains the wait immediately; the spinner only after 400 ms.
  createEffect(
    on(preparing, (waiting) => {
      setSpinner(false);
      if (!waiting) return;
      const timer = window.setTimeout(() => setSpinner(true), 400);
      onCleanup(() => window.clearTimeout(timer));
    }),
  );

  // The preparing deep link holds this frame long enough for a screenshot.
  createEffect(() => {
    if (!holdPreparing()) return;
    const timer = window.setTimeout(() => {
      setHoldSettled(true);
      props.onSettled?.(true);
    }, 700);
    onCleanup(() => window.clearTimeout(timer));
  });

  let autoScrolled = false;
  createEffect(
    on(pair, () => {
      autoScrolled = false;
      setScrollSettled(false);
      setCurrent(0);
      setScrolledLocation(null);
      setCurrentPage(0);
      setLoadedUrls(new Set<string>());
      setPageTimeout(false);
      if (canvas) canvas.scrollTop = 0;
      // A broken page must not block the snapshot forever.
      const t = window.setTimeout(() => setPageTimeout(true), 5000);
      onCleanup(() => window.clearTimeout(t));
    }),
  );

  // Open the rendered diff at change 1 (05A: "Chapter 3 · page 23"), not on page 1.
  createEffect(() => {
    const d = diff();
    if (!d || autoScrolled || holdPreparing() || focusUnmarked()) return;
    if (!d.changes.length) {
      setScrollSettled(true);
      props.onSettled?.(true);
      return;
    }
    autoScrolled = true;
    let frames = 0;
    const attempt = () => {
      if (!canvas || effectiveMode() !== "rendered") {
        setScrollSettled(true);
        props.onSettled?.(true);
        return;
      }
      const tops = pageTops();
      const laidOut = tops.length === d.pages.length && canvas.scrollHeight > canvas.clientHeight;
      if (!laidOut && frames++ < 60) {
        window.setTimeout(attempt, 16);
        return;
      }
      const c = d.changes[0]!;
      setCurrent(1);
      setScrolledLocation(c.location);
      const target = scrollTargetFor(c, tops, scale(), canvas.clientHeight);
      canvas.scrollTop = target;
      setCurrentPage(c.page);
      // A popover opening (05C) focuses its field and can reset the page scroll; apply once more.
      window.setTimeout(() => {
        if (canvas && Math.abs(canvas.scrollTop - target) > 2) canvas.scrollTop = target;
        window.setTimeout(() => {
          setScrollSettled(true);
          props.onSettled?.(true);
        }, 32);
      }, 160);
    };
    window.setTimeout(attempt, 0);
  });

  // ── Unmarked parts (6b) ──────────────────────────────────────────────────
  const unmarked = () => (diff()?.unmarked ?? []).map((u) => u.label);
  /** Page ranges of the unmarked parts in the marked PDF (from the backend). */
  const unmarkedRanges = createMemo(() =>
    (diff()?.unmarked ?? []).map((u) => ({ label: u.label, start: u.start_page, end: u.end_page })),
  );
  /** The note shows on the pages of that part. */
  const unmarkedNote = () => {
    if (effectiveMode() !== "rendered" || !unmarked().length) return null;
    const page = currentPage();
    return unmarkedRanges().some((r) => page >= r.start && page < r.end) ? unmarked() : null;
  };

  // 05A-tex-unmarked: open on the part whose changes latexdiff could not mark.
  let unmarkedFocused = false;
  createEffect(() => {
    if (unmarkedFocused || !focusUnmarked()) return;
    const ranges = unmarkedRanges();
    if (!ranges.length) return;
    const start = ranges[0]!.start;
    const attempt = () => {
      const tops = pageTops();
      if (!canvas || tops.length <= start) {
        window.setTimeout(attempt, 16);
        return;
      }
      unmarkedFocused = true;
      setCurrentPage(start);
      setScrolledLocation(ranges[0]!.label);
      canvas.scrollTop = tops[start]!;
      setScrollSettled(true);
      props.onSettled?.(true);
    };
    window.setTimeout(attempt, 0);
  });

  // Snapshot/readiness gate: rendered pages are loaded *and* scrolled to change 1.
  const pagesLoaded = () => {
    const pages = shownPages().filter((p) => Math.abs(p.index - currentPage()) <= 1);
    return !pages.length || pageTimeout() || pages.every((p) => loadedUrls().has(p.url));
  };
  const settled = () => {
    if (holdPreparing()) return holdSettled();
    if (!pair() || render.loading || render() == null) return false;
    if (effectiveMode() !== "rendered") return true;
    return pagesLoaded() && (!diff()?.changes.length || scrollSettled() || unmarkedFocused);
  };
  createEffect(() => props.onSettled?.(settled()));

  // ── Rendered geometry ──────────────────────────────────────────────────────
  const pageW = (p: { width_pt: number | null } | undefined) => p?.width_pt ?? PAGE_W_PT;
  const pageH = (p: { height_pt: number | null } | undefined) => p?.height_pt ?? PAGE_H_PT;
  const scale = () => PAGE_W / pageW(shownPages()[0]);
  const pageTops = createMemo(() => {
    const tops: number[] = [];
    let y = CANVAS_TOP;
    for (const p of shownPages()) {
      tops.push(y);
      y += pageH(p) * scale() + PAGE_GAP;
    }
    return tops;
  });
  const changes = (): DiffChangeDto[] => diff()?.changes ?? [];
  const location = () => {
    if (effectiveMode() === "source") {
      const f = sourceFile();
      if (!f) return diff()?.location ?? "";
      const title = sourceChapterTitle() ?? chapterTitle(f.path);
      return f.label.startsWith("Chapter") && title ? `${f.label} · ${title}` : f.label;
    }
    return scrolledLocation() ?? diff()?.location ?? "";
  };
  const headerLocation = () => {
    const note = unmarkedNote();
    return note ? unmarkedParts(note) : location();
  };

  const pageAt = (tops: readonly number[], line: number) => {
    let hit = 0;
    for (let i = 0; i < tops.length; i++) {
      if (tops[i]! <= line) hit = i;
      else break;
    }
    return hit;
  };

  const onScroll = () => {
    if (!canvas) return;
    const tops = pageTops();
    if (!tops.length) return;
    const line = canvas.scrollTop + canvas.clientHeight / 3;
    setCurrentPage(pageAt(tops, line));
    if (!diff()) return;
    const hit = changeAt(changes(), tops, scale(), line);
    if (hit) setScrolledLocation(hit.location);
  };

  const go = (delta: 1 | -1) => {
    if (effectiveMode() === "source") {
      if (delta > 0) source?.next();
      else source?.prev();
      return;
    }
    const n = stepChange(current(), changes().length, delta);
    if (!n || !canvas) return;
    setCurrent(n);
    const c = changes()[n - 1]!;
    setScrolledLocation(c.location);
    setCurrentPage(c.page);
    scrollToY(scrollTargetFor(c, pageTops(), scale(), canvas.clientHeight));
  };

  /** Spring scroll: jump, then let the content settle from where it was (long jumps cut to 1.5 viewports). */
  function scrollToY(target: number) {
    if (!canvas || !content) return;
    const h = canvas.clientHeight;
    const y = Math.min(Math.max(0, target), Math.max(0, canvas.scrollHeight - h));
    const from = canvas.scrollTop;
    if (Math.abs(y - from) < 1) return;
    canvas.scrollTop = y;
    if (reducedMotion()) return;
    const start = Math.abs(y - from) > 2 * h ? y - Math.sign(y - from) * 1.5 * h : from;
    setInstant(content, { y: y - start });
    move(content, { y: 0 }, "default");
  }

  // J / K (and ⌃⌄ in the pill) while the History view is showing.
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

  // ── Source ─────────────────────────────────────────────────────────────────
  // A milestone captures every area; Writing's source only lists writing files.
  const files = (): DiffFileDto[] =>
    (diff()?.files ?? []).filter(
      (f) => !f.binary && !f.path.startsWith("notes/") && !f.path.startsWith("library/") && f.path !== "refs.bib",
    );
  const [file, setFile] = createSignal<string | null>(null);
  createEffect(on(pair, () => setFile(null)));
  const sourceFile = () => files().find((f) => f.path === file()) ?? files()[0];
  const [sourceData] = createResource(
    () => {
      const p = pair();
      const f = effectiveMode() === "source" ? sourceFile() : undefined;
      return p && f ? { ...p, path: f.path } : null;
    },
    (k) => loadSource(props.projectId, k.base, k.target, k.path),
  );

  /** The source's level-1 heading ("Retrieval Strategies"), when it is loaded. */
  const sourceChapterTitle = (): string | null => {
    const st = sourceData();
    if (!st?.ok) return null;
    const text = (st as { ok: true; dto: { target_text: string | null } }).dto.target_text ?? "";
    const m = /^=\s+(.+?)(?:\s+<[^>]*>)?\s*$/m.exec(text);
    return m?.[1]?.trim() || null;
  };

  const restoreFiles = () => files().map((f) => f.path);

  const words = () => {
    const st = diff()?.stats;
    return st ? pillWords(st.words_added, st.words_removed) : null;
  };

  return (
    <section class={s.pane} aria-label={t("history.writing.label")}>
      <CompareChips
        entries={props.entries}
        base={props.base}
        target={props.target}
        now={props.now}
        location={headerLocation()}
        onPickBase={props.onPickBase}
        right={
          <>
            <SegmentedControl
              label={t("history.writing.compareAs")}
              value={effectiveMode()}
              onChange={setMode}
              options={[
                { value: "rendered", label: t("history.writing.rendered"), disabled: !!fallback() },
                { value: "source", label: t("history.writing.source") },
              ]}
            />
            <Show when={props.base && props.base.id !== "now" ? props.base : null}>
              {(b) => (
                <Button variant="secondary" class={s.restore} onClick={() => props.onRestore(b(), restoreFiles())}>
                  {t("history.writing.restore", { label: sideLabel(b()) })}
                </Button>
              )}
            </Show>
          </>
        }
      />

      <Show when={unmarkedNote()}>
        {(labels) => (
          <div class={s.unmarkedNote} role="status">
            <svg width="14" height="14" viewBox="0 0 20 20" aria-hidden="true" class={s.unmarkedIcon}>
              <circle cx="10" cy="10" r="7.5" fill="none" stroke="currentColor" stroke-width="1.5" />
              <path d="M10 9v4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
              <circle cx="10" cy="6.4" r="1" fill="currentColor" />
            </svg>
            <span class={s.unmarkedText}>
              {t("history.writing.unmarked", { parts: unmarkedParts(labels()) })}
            </span>
            <button type="button" class={s.unmarkedLink} onClick={() => setMode("source")}>
              {t("history.writing.showSource")}
            </button>
          </div>
        )}
      </Show>

      <Show
        when={pair()}
        fallback={<div class={s.note}>{t("history.writing.firstPoint")}</div>}
      >
        <Show when={effectiveMode() === "rendered"} fallback={<SourceBody />}>
          <div
            ref={canvas}
            class={s.canvas}
            role="region"
            aria-label={t("history.writing.pageRegion")}
            tabIndex={0}
            onScroll={onScroll}
          >
            <div ref={content} class={s.pages}>
              <Show when={shownPages().length} fallback={<PageSkeleton loading={preparing() || render.loading} />}>
                <For each={shownPages()}>
                  {(p) => (
                    <div
                      class={s.page}
                      data-page={p.index}
                      style={{ width: `${PAGE_W}px`, height: `${pageH(p) * scale()}px` }}
                    >
                      <Show when={Math.abs(p.index - currentPage()) <= 1}>
                        <PageImage
                          page={p}
                          eager={snapshotMode()}
                          onLoaded={(url) => setLoadedUrls((prev) => new Set(prev).add(url))}
                        />
                      </Show>
                    </div>
                  )}
                </For>
              </Show>
            </div>
          </div>
        </Show>
      </Show>

      <Show when={(preparing() || diff()) && pair()}>
        <div
          class={cx(bottom.bar, bottom.line, bottom.center, s.pill)}
          role="toolbar"
          aria-label={preparing() ? t("history.writing.preparing") : t("history.writing.changes")}
        >
          <Show when={preparing()} fallback={<PillSummary />}>
            <Show when={spinner()}>
              <Spinner size={12} />
            </Show>
            <span class={s.pillText}>{t("history.writing.preparing")}</span>
            <Show when={spinner()}>
              <span class={s.pillDivider} />
              <button type="button" class={s.pillLink} onClick={() => setMode("source")}>
                {t("history.writing.showSource")}
              </button>
            </Show>
          </Show>
        </div>
      </Show>
    </section>
  );

  function PillSummary() {
    return (
      <>
        <Show when={words()}>
          {(w) => (
            <>
              <span class={s.pillAdded}>{w().added}</span>
              <Show when={w().removed}>
                <span class={s.pillRemoved}>{w().removed}</span>
              </Show>
            </>
          )}
        </Show>
        <Show when={diff()?.stats.blocks}>
          <span class={s.pillDivider} />
          <span class={s.pillText}>{diff()!.stats.blocks}</span>
        </Show>
        <Show when={changes().length}>
          <span class={s.pillDivider} />
          <span class={s.pillText}>
            {t("history.writing.changeOf", { current: Math.max(1, current()), total: fmt(changes().length) })}
          </span>
          <span class={s.pillNav}>
            <button type="button" class={s.pillButton} aria-label={t("history.writing.previousChange")} title={t("history.writing.previousChange")} onClick={() => go(-1)}>
              <PillUp />
            </button>
            <button type="button" class={s.pillButton} aria-label={t("history.writing.nextChange")} title={t("history.writing.nextChange")} onClick={() => go(1)}>
              <PillDown />
            </button>
          </span>
        </Show>
      </>
    );
  }

  function SourceBody() {
    const st = () => sourceData();
    const ok = () => (st()?.ok ? (st() as { ok: true; dto: { path: string; base_text: string | null; target_text: string | null } }) : null);
    const failed = () => (st() && !st()!.ok ? (st() as { ok: false; message: string }).message : null);
    return (
      <div class={cx(s.canvas, s.sourceCanvas)}>
        <Show when={fallback()}>
          <div class={s.fallbackNote}>
            <strong>{t("history.writing.noPagesTitle", { label: sideLabel(props.target) })}</strong>
            <span>{t("history.writing.noPagesText")}</span>
          </div>
        </Show>
        <Show when={files().length > 1}>
          <div class={s.fileBar}>
            <div class={s.fileChips} role="group" aria-label={t("history.writing.changedFiles")}>
              <For each={files()}>
                {(f) => (
                  <button
                    type="button"
                    class={s.fileChip}
                    aria-pressed={sourceFile()?.path === f.path}
                    onClick={() => setFile(f.path)}
                  >
                    {f.label}
                  </button>
                )}
              </For>
            </div>
          </div>
        </Show>
        <Show
          when={ok()}
          fallback={
            <Show when={failed()} fallback={<PageSkeleton loading={sourceData.loading || render.loading} />}>
              <div class={s.note}>
                {t("history.writing.loadFailed")} ·{" "}
                <button type="button" class={s.noteLink} onClick={() => void refetchRender()}>
                  {t("history.writing.tryAgainShort")}
                </button>
              </div>
            </Show>
          }
        >
          {(d) => (
            <div class={s.sourceSheet}>
              <SourceDiff
                path={d().dto.path}
                base={d().dto.base_text ?? ""}
                target={d().dto.target_text ?? ""}
                ref={(h) => (source = h)}
              />
            </div>
          )}
        </Show>
      </div>
    );
  }
}

/** Snapshot mode: lazy images below the fold never load in an occluded window. */
const snapshotMode = () =>
  typeof document !== "undefined" && document.documentElement.dataset.snapshot === "1";

/** A page keeps the old image until the new one has decoded: marks appear in place, no dip. */
function PageImage(props: {
  page: { index: number; url: string };
  eager: boolean;
  onLoaded: (url: string) => void;
}) {
  const [src, setSrc] = createSignal(props.page.url);
  createEffect(
    on(
      () => [props.page.url, props.eager] as const,
      ([url, eager]) => {
        if (url === src()) return;
        if (!eager) {
          setSrc(url);
          return;
        }
        const img = new Image();
        img.src = rewriteSchemeUrl(url);
        const swap = () => {
          setSrc(url);
          props.onLoaded(url);
        };
        if (img.decode) img.decode().then(swap, swap);
        else swap();
      },
      { defer: true },
    ),
  );
  return (
    <img
      class={s.pageImg}
      src={rewriteSchemeUrl(src())}
      alt={t("history.writing.page", { count: props.page.index + 1 })}
      draggable={false}
      decoding="async"
      loading={props.eager ? "eager" : "lazy"}
      onLoad={() => props.onLoaded(src())}
      onError={() => undefined}
    />
  );
}

/** "chapters/03-retrieval.typ" → "Retrieval Strategies" (the source header reads like Write). */
function chapterTitle(path: string): string {
  const name = (path.split("/").pop() ?? "").replace(/\.typ$/, "");
  const slug = name.replace(/^\d+[-_]/, "").replace(/[-_]+/g, " ").trim();
  return slug ? slug.replace(/\b\w/g, (c) => c.toUpperCase()) : "";
}

function PageSkeleton(props: { loading: boolean }) {
  return (
    <div class={s.skeleton} style={{ width: `${PAGE_W}px` }}>
      <Show when={props.loading}>
        <Spinner size={16} />
      </Show>
    </div>
  );
}
