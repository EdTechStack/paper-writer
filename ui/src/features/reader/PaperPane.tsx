import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
/**
 * 03H/03K Paper right pane (Manuscript toolbar › Paper, 3b §B6): a compact,
 * read-only view of a paper. Its title opens the picker (Follow cursor, papers
 * cited in this chapter, recently opened); "Search papers…" finds any library
 * paper; picking a note in the Notes pane shows its paper here. Only the page
 * and its highlights are shown; hovering a highlight shows its note. 100 % fits
 * the pane; the page pill, pinch and ⌘-scroll zoom in up to 300 %.
 */
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, Show } from "solid-js";
import { Button, EmptyState, Popover, Spinner } from "~/components";
import { PopOut, Search } from "~/design/icons";
import { quote } from "~/features/research";
import { peekDoc } from "~/features/write/docs";
import { cursorSync, type RightPaneProps } from "~/features/write/seams";
import { call, commands, type CiteCandidate } from "~/ipc/client";
import { now } from "~/shell/stores";
import { openPaper, panePin, pinPanePaper } from "./api";
import { ago } from "./format";
import { citedInChapter, citesNear, recentlyOpened, type CitedPaper, type RecentPaper } from "./paperPicker";
import { PdfView } from "./PdfView";
import { createReaderState } from "./state";
import { acquirePaperStore } from "./store";
import s from "./PaperPane.module.css";

export { citesNear };

const CURSOR_DEBOUNCE_MS = 300;
/** Pane zoom steps, relative to the fitted page width (100 % = the page fills the pane). */
export const PANE_ZOOM_STEPS = [1, 1.25, 1.5, 2, 2.5, 3] as const;

/** Library papers matching `q` in key, title or authors (title/key prefix first), at most `limit`. */
export function searchPapers(cands: readonly CiteCandidate[], q: string, limit = 8): CiteCandidate[] {
  const terms = q.toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return [];
  const hay = (c: CiteCandidate) => `${c.citekey} ${c.title} ${c.authors.join(" ")} ${c.venue ?? ""} ${c.year ?? ""}`.toLowerCase();
  const first = terms[0]!;
  return cands
    .filter((c) => terms.every((t) => hay(c).includes(t)))
    .map((c) => ({ c, rank: c.citekey.startsWith(first) || c.title.toLowerCase().startsWith(first) ? 0 : 1 }))
    .sort((a, b) => a.rank - b.rank)
    .slice(0, limit)
    .map((x) => x.c);
}

type Shown = { citekey: string; why: "cursor" | "pinned" | "recent"; line?: number };

export function PaperPane(props: RightPaneProps) {
  const [cursorPick, setCursorPick] = createSignal<{ citekey: string; line: number } | null>(null);
  const pinned = () => panePin(props.projectId)?.citekey ?? null;
  const setPinned = (citekey: string | null) => pinPanePaper(props.projectId, citekey ? { citekey } : null);
  const [cited, setCited] = createSignal<CitedPaper[]>([]);
  const [candidates] = createResource(
    () => props.projectId,
    async (id) => {
      const r = await call(commands.citeCandidates(id));
      return r.ok ? r.data : [];
    },
  );
  const [queue] = createResource(
    () => props.projectId,
    async (id) => {
      const r = await call(commands.readingQueue(id));
      return r.ok ? r.data : null;
    },
  );
  const fallback = () => queue()?.in_progress[0]?.paper.citekey ?? null;

  // Follow the cursor: the library paper cited nearest to it (debounced; uncited stretches keep the current paper).
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  createEffect(
    on([cursorSync, () => candidates()], ([c, cands]) => {
      clearTimeout(timer);
      if (!c || c.projectId !== props.projectId || !cands) return;
      timer = setTimeout(() => {
        const m = peekDoc(c.projectId, c.path);
        const text = (m?.view?.state.doc ?? m?.state?.doc)?.toString() ?? "";
        const list = citedInChapter(text, c.offset, cands);
        setCited(list);
        if (list[0]) setCursorPick({ citekey: list[0].citekey, line: list[0].line });
      }, CURSOR_DEBOUNCE_MS);
    }),
  );

  const shown = (): Shown | null => {
    const p = pinned();
    if (p) return { citekey: p, why: "pinned" };
    const c = cursorPick();
    if (c) return { citekey: c.citekey, why: "cursor", line: c.line };
    const f = fallback();
    return f ? { citekey: f, why: "recent" } : null;
  };
  const recent = createMemo<RecentPaper[]>(() => {
    const q = queue();
    if (!q) return [];
    return recentlyOpened([...q.in_progress, ...q.up_next], new Set(cited().map((c) => c.citekey)));
  });

  const picker: PickerModel = {
    candidates: () => candidates() ?? [],
    follow: () => !pinned(),
    current: () => shown()?.citekey ?? null,
    cited,
    recent,
    onFollow: () => setPinned(null),
    onPick: (key) => setPinned(key),
  };

  return (
    <div class={s.pane}>
      <Show
        when={shown()?.citekey}
        keyed
        fallback={
          <Show when={!queue.loading} fallback={<Centered />}>
            <EmptyState title={t("research.noPaperHereYet")} message="Cite a paper with @ and it opens here while you write." />
          </Show>
        }
      >
        {(k) => <PaneReader projectId={props.projectId} citekey={k} initialPage={panePin(props.projectId)?.page} picker={picker} />}
      </Show>
    </div>
  );
}

type PickerModel = {
  candidates: () => CiteCandidate[];
  follow: () => boolean;
  current: () => string | null;
  cited: () => CitedPaper[];
  recent: () => RecentPaper[];
  onFollow: () => void;
  onPick: (citekey: string) => void;
};

function Centered() {
  return (
    <div class={s.center}>
      <Spinner />
    </div>
  );
}

function PaneReader(props: { projectId: string; citekey: string; initialPage?: number; picker: PickerModel }) {
  const { store, release } = acquirePaperStore(props.projectId, props.citekey);
  onCleanup(release);
  const state = createReaderState({ tool: "highlight" });
  const [open, setOpen] = createSignal(false);
  const [scale, setScale] = createSignal(1);
  let titleBtn: HTMLButtonElement | undefined;
  const title = () => store.detail().data?.row.title ?? props.citekey;
  const MIN = PANE_ZOOM_STEPS[0];
  const MAX = PANE_ZOOM_STEPS[PANE_ZOOM_STEPS.length - 1]!;
  // Pinch and ⌘/⌃-scroll zoom the page through PdfView's GPU-only pinch; one layout per release.
  const step = (dir: 1 | -1) => {
    const z = scale();
    const next = dir > 0 ? PANE_ZOOM_STEPS.find((v) => v > z + 1e-3) : [...PANE_ZOOM_STEPS].reverse().find((v) => v < z - 1e-3);
    setScale(next ?? (dir > 0 ? MAX : MIN));
  };
  return (
    <>
      <header class={s.header}>
        <div class={s.headText}>
          <button
            ref={titleBtn}
            type="button"
            class={s.titleButton}
            aria-haspopup="menu"
            aria-expanded={open()}
            title={t("research.chooseThePaper")}
            onClick={() => setOpen((v) => !v)}
          >
            <span class={s.title}>{title()}</span>
            <svg class={s.chevron} width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
              <path d="M2.5 4l2.5 2.5L7.5 4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          </button>
        </div>
        <button
          type="button"
          class={s.popOut}
          aria-label={t("research.openInTheReader")}
          title={t("research.openInTheReader")}
          onClick={() => openPaper(props.projectId, props.citekey, { page: state.page() })}
        >
          <PopOut />
        </button>
      </header>
      <PaperPicker open={open()} anchor={titleBtn} model={props.picker} onClose={() => setOpen(false)} />
      <PaperSearch model={props.picker} />
      <div class={s.body}>
        <Show
          when={store.doc().data}
          fallback={
            <Show when={store.doc().error} fallback={<Centered />}>
              {(e) => (
                <EmptyState
                  title={t("research.thePDFCanTBeShown")}
                  message={e().message}
                  action={<Button variant="secondary" onClick={() => void store.retry()}>{t("research.tryAgain")}</Button>}
                />
              )}
            </Show>
          }
        >
          {(doc) => (
            <div class={s.pageArea}>
              <PdfView
                store={store}
                doc={doc()}
                state={state}
                variant="pane"
                readOnly
                initialPage={props.initialPage}
                fit
                fitScale={scale()}
                onFitScale={setScale}
                fitScaleRange={[MIN, MAX]}
                quoteLabel="Quote here"
                onQuote={(h, lastPage) => void quote(props.projectId, { id: h.id, citekey: h.citekey, page: h.page, lastPage, text: h.text })}
                pagerZoom={{
                  percent: Math.round(scale() * 100),
                  onOut: () => step(-1),
                  onIn: () => step(1),
                  onSet: (p) => setScale(Math.min(MAX, Math.max(MIN, p / 100))),
                  outDisabled: scale() <= MIN + 1e-3,
                  inDisabled: scale() >= MAX - 1e-3,
                  outLabel: t("research.zoomOut"),
                  inLabel: t("research.zoomIn"),
                }}
              />
            </div>
          )}
        </Show>
      </div>
    </>
  );
}

/** "Search papers…" (like the Notes pane's search): any library paper; picking one pins it. */
function PaperSearch(props: { model: PickerModel }) {
  const [q, setQ] = createSignal("");
  const [active, setActive] = createSignal(0);
  let field: HTMLLabelElement | undefined;
  let input: HTMLInputElement | undefined;
  const results = createMemo(() => searchPapers(props.model.candidates(), q()));
  const pick = (key: string) => {
    setQ("");
    input?.blur();
    props.model.onPick(key);
  };
  return (
    <div class={s.searchRow}>
      <label ref={field} class={s.search}>
        <Search size={13} class={s.searchIcon} />
        <input
          ref={input}
          class={s.searchInput}
          type="search"
          placeholder={t("research.searchPapers")}
          value={q()}
          onInput={(e) => {
            setQ(e.currentTarget.value);
            setActive(0);
          }}
          onKeyDown={(e) => {
            const n = results().length;
            if (e.key === "Escape") {
              e.preventDefault();
              setQ("");
            } else if (e.key === "ArrowDown" && n) {
              e.preventDefault();
              setActive((i) => (i + 1) % n);
            } else if (e.key === "ArrowUp" && n) {
              e.preventDefault();
              setActive((i) => (i - 1 + n) % n);
            } else if (e.key === "Enter" && results()[active()]) {
              e.preventDefault();
              pick(results()[active()]!.citekey);
            }
          }}
          spellcheck={false}
          autocomplete="off"
          aria-label={t("research.searchPapers2")}
        />
        <Show when={SHORTCUTS["search.contextual"]}>{(find) => <span class={s.searchKbd}>{t("research.f", { find: find() })}</span>}</Show>
      </label>
      <Popover
        open={q().trim().length > 0}
        onClose={() => setQ("")}
        anchor={field!}
        autoFocus={false}
        placement="bottom-start"
        material="glass"
        width={372}
        role="listbox"
        label={t("research.papers2")}
      >
        <div class={s.picker}>
          <Show when={results().length} fallback={<div class={s.pickerFooter}>{t("research.noPaperMatches")}{q().trim()}”</div>}>
            <For each={results()}>
              {(c, i) => (
                <PickRow
                  citekey={c.citekey}
                  title={c.title}
                  meta={[c.authors_short, c.year].filter(Boolean).join(" ")}
                  on={i() === active() || props.model.current() === c.citekey}
                  onPick={() => pick(c.citekey)}
                />
              )}
            </For>
          </Show>
        </div>
      </Popover>
    </div>
  );
}

/** 03K picker: Follow cursor · Cited in this chapter · Recently opened. */
function PaperPicker(props: { open: boolean; anchor: HTMLElement | undefined; model: PickerModel; onClose: () => void }) {
  const pick = (key: string) => {
    props.onClose();
    props.model.onPick(key);
  };
  return (
    <Popover open={props.open} onClose={props.onClose} anchor={props.anchor!} placement="bottom-start" material="glass" width={372} role="menu" label={t("research.chooseThePaper")}>
      <div class={s.picker}>
        <button
          type="button"
          role="menuitemradio"
          aria-checked={props.model.follow()}
          class={s.follow}
          onClick={() => {
            props.onClose();
            props.model.onFollow();
          }}
        >
          <span class={s.followCheck}>
            <Show when={props.model.follow()}>
              <Check />
            </Show>
          </span>
          <span class={s.rowText}>
            <span class={s.followTitle}>{t("research.followCursor")}</span>
            <span class={s.followMeta}>{t("research.showThePaperCitedNearestYour")}</span>
          </span>
        </button>
        <Show when={props.model.cited().length}>
          <div class={s.section}>
            <div class={s.sectionLabel}>{t("research.citedInThisChapter")}</div>
            <For each={props.model.cited()}>
              {(c) => (
                <PickRow
                  citekey={c.citekey}
                  title={c.title}
                  meta={`line ${c.line}${c.nearest ? " · nearest" : ""}`}
                  on={props.model.current() === c.citekey}
                  onPick={() => pick(c.citekey)}
                />
              )}
            </For>
          </div>
        </Show>
        <Show when={props.model.recent().length}>
          <div class={s.section}>
            <div class={s.sectionLabel}>{t("research.recentlyOpened")}</div>
            <For each={props.model.recent()}>
              {(r) => <PickRow citekey={r.citekey} title={r.title} meta={openedLabel(r.lastOpened)} on={props.model.current() === r.citekey} onPick={() => pick(r.citekey)} />}
            </For>
          </div>
        </Show>
        <div class={s.pickerFooter}>{t("research.pickingAPaperPinsItUntil")}</div>
      </div>
    </Popover>
  );
}

/** "opened 1h ago" / "yesterday". */
function openedLabel(iso: string): string {
  const a = ago(iso, now());
  return a.endsWith(" ago") ? `opened ${a}` : a;
}

function PickRow(props: { citekey: string; title: string; meta: string; on: boolean; onPick: () => void }) {
  return (
    <button type="button" role="menuitemradio" aria-checked={props.on} class={s.pickRow} classList={{ [s.pickRowOn!]: props.on }} onClick={() => props.onPick()}>
      <span class={s.thumb} aria-hidden="true">
        <i />
        <i />
        <i classList={{ [s.thumbHl!]: props.on }} />
        <i />
      </span>
      <span class={s.rowText}>
        <span class={s.rowTitle}>{props.title}</span>
        <span class={s.rowMeta}>
          <span class={s.rowKey}>@{props.citekey}</span> · {props.meta}
        </span>
      </span>
    </button>
  );
}

function Check() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <path d="M3 7.3l2.6 2.6L11 4.3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}
