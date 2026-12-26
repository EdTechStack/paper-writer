import { t } from "~/i18n";
import { KEY_LABELS } from "~/shell/keyboardMap";
/**
 * Margin notes (02A right, 330 wide): one card per highlight on the visible
 * pages ± 1, vertically aligned with its highlight; overlaps are pushed down
 * with a 12 px gap and re-layout animates with `spring.default` (except while
 * the page geometry changes: cards then jump, so they stay glued during zoom).
 * Dashed leader lines run from the end of the highlighted text (5 px dot) to
 * the card. The section-note composer (Comment tool / ⌥-drag) is a card too.
 *
 * Cards are laid out in the PDF scroller's content coordinates; one transform
 * on the layer follows the scroll (no per-frame layout).
 */
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { toast } from "~/components";
import { editorNav } from "~/features/write/seams";
import { move, setInstant } from "~/design/motion";
import type { HighlightDto, ReaderDoc } from "~/ipc/client";
import { now } from "~/shell/stores";
import { colorVar, editedLabel, highlightMeta, noteText, usedInLabel } from "./format";
import { leaderAnchor, toBox, withNeighbours } from "./geometry";
import { layoutMargin } from "./marginLayout";
import type { ColumnGeometry, ReaderState, SectionDraft } from "./state";
import type { PaperStore } from "./store";
import s from "./Reader.module.css";

const DRAFT_ID = "__draft__";
/** The card's first text line sits on the highlight's line (02A/02C: card top = line centre − 20, 12 px padding). */
const CARD_LIFT = 20;
/** Width the floating margin covers at the right of the reading area (02A "Margin Notes"). */
export const MARGIN_WIDTH = 330;

type Card = {
  id: string;
  h: HighlightDto | null;
  page: number;
  anchorX: number;
  anchorY: number;
  color: string;
  /** false for "Not found in this PDF": no text to point at, no leader line. */
  leader: boolean;
};

export function MarginNotes(props: { store: PaperStore; doc: ReaderDoc; state: ReaderState }) {
  const st = props.state;
  let layer!: HTMLDivElement;
  let leaders!: SVGSVGElement;
  const [heights, setHeights] = createSignal<Record<string, number>>({});
  const [scrollLeft, setScrollLeft] = createSignal(st.lastScroll().left);
  const els = new Map<string, HTMLElement>();

  // C6: a new margin card grows from its highlight; existing cards (also after
  // a reload) do not replay the entrance.
  let knownIds: Set<string> | undefined;
  const freshIds = createMemo(() => {
    const ids = new Set((props.store.highlights().data ?? []).map((h) => h.id));
    const fresh = new Set<string>();
    if (knownIds) for (const id of ids) if (!knownIds.has(id)) fresh.add(id);
    knownIds = ids;
    return fresh;
  });
  // Keep the seen-id set current even when no card of the changed page is mounted;
  // consume it after the card refs ran so a later mount does not replay the grow.
  createEffect(on(() => props.store.highlights().data, () => {
    const fresh = freshIds();
    queueMicrotask(() => fresh.clear());
  }, { defer: true }));
  const grow = (id: string, el: HTMLElement) => {
    if (!freshIds().has(id) || el.dataset.grown) return;
    el.dataset.grown = "1";
    el.style.transformOrigin = "left center";
    setInstant(el, { opacity: 0, scale: 0.96 });
    queueMicrotask(() => move(el, { opacity: 1, scale: 1 }, "default"));
  };

  const cards = createMemo<Card[]>(() => {
    const g = st.geometry();
    if (!g) return [];
    const pages = new Set(withNeighbours(st.visible(), props.doc.page_count, 1));
    const out: Card[] = [];
    for (const h of props.store.highlights().data ?? []) {
      if (!pages.has(h.page)) continue;
      const a = h.kind === "section" ? sectionAnchor(h) : leaderAnchor(h.rects);
      const box = g.boxes[h.page];
      if (!a || !box) continue;
      out.push({
        id: h.id,
        h,
        page: h.page,
        anchorX: g.offsetLeft + (g.lefts[h.page] ?? 0) + Math.max(a.x, st.textRight()[h.page]?.right ?? a.x) * g.k,
        anchorY: box.top + a.y * g.k,
        color: h.kind === "section" ? "var(--c-accent)" : `var(--c-hl-${h.color}-leader)`,
        leader: true,
      });
    }
    // 02E: quotes the new text layer does not contain stay listed below the placed cards,
    // anchored low on the page the reader is looking at.
    const pageBox = g.boxes[st.page()];
    let y = pageBox ? pageBox.top + pageBox.height * 0.5 : 0;
    for (const h of props.store.highlights().data ?? []) {
      if (!h.not_found) continue;
      out.push({ id: h.id, h, page: h.page, anchorX: 0, anchorY: y, color: colorVar(h.color), leader: false });
      y += 160;
    }
    const d = st.draft();
    if (d) {
      const box = g.boxes[d.page];
      const a = sectionAnchor({ rects: d.rects });
      if (box && a) {
        out.push({
          id: DRAFT_ID,
          h: null,
          page: d.page,
          anchorX: g.offsetLeft + (g.lefts[d.page] ?? 0) + Math.max(a.x, st.textRight()[d.page]?.right ?? a.x) * g.k,
          anchorY: box.top + a.y * g.k,
          color: "var(--c-accent)",
          leader: true,
        });
      }
    }
    return out;
  });

  // Cards are keyed by id: geometry changes (zoom, text edges) update them in place instead of re-creating them.
  const ids = createMemo(
    () => cards().map((c) => c.id),
    [],
    { equals: (a, b) => a.length === b.length && a.every((v, i) => v === b[i]) },
  );
  const byId = createMemo(() => new Map(cards().map((c) => [c.id, c])));

  const positions = createMemo(() =>
    layoutMargin(
      cards().map((c) => ({ id: c.id, y: c.anchorY - CARD_LIFT, height: heights()[c.id] ?? 60 })),
      st.draft() ? DRAFT_ID : (st.editing() ?? st.selected()),
    ),
  );

  // Jump cards to their slots whenever the page geometry changes or a zoom gesture is
  // running (zoom, resize, page widths): a pinch emits dozens of geometry updates and
  // height measurements, and springs restarted on every one of them lag behind the
  // scaling page and read as flicker (owner 4c #8). Content changes (a measured height,
  // the focused card) still animate with `spring.default`.
  // While a pinch runs, the page column is only GPU-transformed; the cards follow that
  // transform (their text keeps its size) and the leader layer scales with it.
  let lastGeometry: ColumnGeometry | null = null;
  createEffect(() => {
    const pos = positions();
    const geometry = st.geometry();
    const pinch = st.pinch();
    const scroll = st.lastScroll();
    const jump = !!pinch || st.zooming() || geometry !== lastGeometry;
    lastGeometry = geometry;
    layer.style.transform = pinch ? "" : `translateY(${-scroll.top}px)`;
    leaders.style.transformOrigin = pinch ? `${pinch.x}px ${pinch.y}px` : "";
    leaders.style.transform = pinch
      ? `translate(${-scroll.left}px, ${-scroll.top}px) scale(${pinch.ratio})`
      : `translate(${-scroll.left}px, ${-scroll.top}px)`;
    for (const [id, y] of pos) {
      const el = els.get(id);
      if (!el) continue;
      const target = pinch ? pinch.y + (y - pinch.y) * pinch.ratio - scroll.top : y;
      if (el.dataset.placed && !jump) move(el, { y: target }, "default");
      else {
        setInstant(el, { y: target });
        el.dataset.placed = "1";
      }
    }
  });

  // Follow the scroll with one transform.
  onMount(() => {
    const off = st.onScroll((f) => {
      layer.style.transform = `translateY(${-f.top}px)`;
      leaders.style.transform = `translate(${-f.left}px, ${-f.top}px)`;
      // Horizontal scrolling (zoomed page under the cards) moves the leader ends; vertical scrolling touches no signal.
      if (f.left !== scrollLeft()) setScrollLeft(f.left);
    });
    onCleanup(off);
  });

  const ro = new ResizeObserver((entries) => {
    setHeights((prev) => {
      const next = { ...prev };
      for (const e of entries) {
        const id = (e.target as HTMLElement).dataset.card;
        if (id) next[id] = (e.target as HTMLElement).offsetHeight;
      }
      return next;
    });
  });
  onCleanup(() => ro.disconnect());
  const track = (id: string) => (el: HTMLElement) => {
    els.set(id, el);
    ro.observe(el);
    onCleanup(() => {
      els.delete(id);
      ro.unobserve(el);
    });
  };

  const pageCount = () =>
    (props.store.highlights().data ?? []).filter((h) => h.page === st.page() || h.not_found).length;

  return (
    <>
      <svg ref={leaders} class={s.leaders} aria-hidden="true">
        <For each={ids()}>
          {(id) => {
            const c = () => byId().get(id)!;
            const x1 = () => leaderEnd();
            const y1 = () => (positions().get(id) ?? c().anchorY - CARD_LIFT) + CARD_LIFT;
            // A highlight scrolled under the card (200 %, 02C) has no leader: the card covers it.
            return (
              <Show when={c().leader && x1() > c().anchorX + 14}>
                <g style={{ color: c().color }}>
                  <circle cx={c().anchorX + 8.5} cy={c().anchorY} r="2.5" fill="currentColor" />
                  <line
                    x1={c().anchorX + 11}
                    y1={c().anchorY}
                    x2={x1()}
                    y2={y1()}
                    stroke="currentColor"
                    stroke-opacity="0.6"
                    stroke-dasharray="3 3"
                    stroke-width="1"
                  />
                </g>
              </Show>
            );
          }}
        </For>
      </svg>
      <aside class={s.margin} aria-label={t("research.marginNotes")}>
        <div class={s.marginHeader}>
          <span>{t("research.marginNotesPage")} {st.page() + 1}</span>
          <span>{pageCount()}</span>
        </div>
        <div class={s.marginViewport}>
          <div ref={layer} class={s.marginLayer}>
            <For each={ids()}>
              {(id) => (
                <div ref={track(id)} data-card={id} class={s.cardSlot}>
                  <Show when={id !== DRAFT_ID} fallback={<Composer draft={st.draft()!} store={props.store} state={st} />}>
                    <Show when={byId().get(id)?.h}>
                      {(h) => <NoteCard h={h()} state={st} store={props.store} elRef={(el) => grow(id, el)} />}
                    </Show>
                  </Show>
                </div>
              )}
            </For>
          </div>
        </div>
      </aside>
    </>
  );

  /** Leaders stop 6 px before the floating card (the margin floats over the column's right edge), in content x. */
  function leaderEnd() {
    const g = st.geometry();
    return g ? g.offsetLeft + g.width - MARGIN_WIDTH - 6 + scrollLeft() : 0;
  }
}

/** 02D: without a PDF the cards are a plain list of every highlight with a note. */
export function MissingMarginNotes(props: { store: PaperStore }) {
  const list = () => (props.store.highlights().data ?? []).filter((h) => h.note || h.not_found);
  return (
    <aside class={s.margin} aria-label={t("research.marginNotes")}>
      <div class={s.marginHeader}>
        <span>{t("research.marginNotesAllPages")}</span>
        <span>{list().length}</span>
      </div>
      <div class={s.missingMarginList}>
        <For each={list()}>
          {(h) => (
            <div class={s.missingMarginCard}>
              <NoteCard h={h} state={null} store={props.store} />
            </div>
          )}
        </For>
      </div>
    </aside>
  );
}

/** Section notes hang off the bracket's top-left; their leader starts at the right end of the first line. */
function sectionAnchor(h: { rects: HighlightDto["rects"] }) {
  const a = leaderAnchor(h.rects);
  if (!a) return null;
  const right = Math.max(...h.rects.map((r) => toBox(r).x1));
  return { x: right, y: a.y };
}

function NoteCard(props: { h: HighlightDto; state: ReaderState | null; store: PaperStore; elRef?: (el: HTMLElement) => void }) {
  const st = () => props.state;
  const editing = () => st()?.editing() === props.h.id;
  const used = () => usedInLabel(props.h.used_in);
  const edited = () => editedLabel(props.h, now());
  const bar = () => (props.h.kind === "section" ? "var(--c-accent)" : colorVar(props.h.color));

  return (
    <div
      ref={(el) => props.elRef?.(el)}
      class={s.card}
      classList={{ [s.cardSelected!]: st()?.selected() === props.h.id }}
      onClick={() => st()?.setSelected(props.h.id)}
    >
      <div class={s.cardBar} style={{ background: bar() }} />
      <div class={s.cardBody}>
        <div class={s.cardMeta}>
          {props.h.not_found ? "Not found in this PDF" : highlightMeta(props.h)}
        </div>
        <Show
          when={!props.h.not_found && editing()}
          fallback={
            <Show
              when={props.h.note || props.h.not_found}
              fallback={
                <button type="button" class={s.cardQuote} onClick={() => st()?.setEditing(props.h.id)}>
                  {props.h.kind === "area" ? "Area highlight" : props.h.text}
                </button>
              }
            >
              <div class={s.cardNote} onDblClick={() => !props.h.not_found && st()?.setEditing(props.h.id)}>
                {props.h.not_found ? `“${props.h.text}”` : noteText(props.h.note, props.h.note_cites)}
              </div>
            </Show>
          }
        >
          <NoteEditor
            initial={props.h.note ?? ""}
            onSave={(text) => {
              st()?.setEditing(null);
              if (text !== (props.h.note ?? "")) void props.store.updateHighlight(props.h.id, { note: text });
            }}
            onCancel={() => st()?.setEditing(null)}
          />
        </Show>
        <Show when={props.h.not_found}>
          <Show when={props.h.note}>
            <div class={s.cardNote}>{noteText(props.h.note, props.h.note_cites)}</div>
          </Show>
          <div class={s.cardActions}>
            <button
              type="button"
              class={s.cardAction}
              onClick={(e) => {
                e.stopPropagation();
                st()?.setSelected(props.h.id);
                st()?.setTool("highlight");
              }}
            >
              {t("research.placeByHand")}
            </button>
            <button
              type="button"
              class={s.cardAction}
              onClick={(e) => {
                e.stopPropagation();
                void props.store.updateHighlight(props.h.id, { note: props.h.note ?? props.h.text });
                toast.show({ title: "Kept as a note", meta: "The highlight stays listed under “Not found in this PDF”." });
              }}
            >
              {t("research.keepAsNote")}
            </button>
          </div>
        </Show>
        <Show when={props.h.note_cites.length && !editing()}>
          <div class={s.cardCite}>@{props.h.note_cites[0]}</div>
        </Show>
        <Show when={used() || edited()}>
          <div class={s.cardFoot}>
            <Show when={used()}>
              <button
                type="button"
                class={s.usedIn}
                onClick={(e) => {
                  e.stopPropagation();
                  const u = props.h.used_in.find((x) => !x.lost);
                  if (u) void editorNav.open({ path: u.file, offset: u.offset, flash: true, center: true });
                }}
              >
                {used()}
              </button>
            </Show>
            <Show when={edited()}>
              <span class={s.cardEdited}>
                {used() ? "· " : ""}
                {edited()}
              </span>
            </Show>
          </div>
        </Show>
      </div>
    </div>
  );
}

/** Inline note field: ⌘↩ or blur saves, Esc cancels. */
function NoteEditor(props: { initial: string; onSave: (text: string) => void; onCancel: () => void; placeholder?: string }) {
  let ta!: HTMLTextAreaElement;
  let done = false;
  const fit = () => {
    ta.style.height = "auto";
    ta.style.height = `${ta.scrollHeight}px`;
  };
  onMount(() => {
    fit();
    ta.focus();
    ta.setSelectionRange(ta.value.length, ta.value.length);
  });
  const finish = (save: boolean) => {
    if (done) return;
    done = true;
    if (save) props.onSave(ta.value.trim());
    else props.onCancel();
  };
  return (
    <textarea
      ref={ta}
      class={s.noteField}
      rows={1}
      value={props.initial}
      placeholder={props.placeholder ?? "Add a note…"}
      onInput={fit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
          e.preventDefault();
          finish(true);
        } else if (e.key === "Escape") {
          e.preventDefault();
          finish(false);
        }
      }}
      onBlur={() => finish(true)}
      onClick={(e) => e.stopPropagation()}
    />
  );
}

/** "New note · p. 4 · §2.1 Lattice-Token" composer (02A). */
function Composer(props: { draft: SectionDraft; store: PaperStore; state: ReaderState }) {
  let ta!: HTMLTextAreaElement;
  const fit = () => {
    ta.style.height = "auto";
    ta.style.height = `${ta.scrollHeight}px`;
  };
  onMount(() => ta.focus());
  createEffect(on(() => props.draft, () => ta?.focus(), { defer: true }));
  const save = async () => {
    const text = ta.value.trim();
    const d = props.draft;
    props.state.setDraft(null);
    if (!text) return;
    const h = await props.store.createHighlight({
      page: d.page,
      color: "blue",
      kind: "section",
      text: d.text,
      rects: d.rects,
      prefix: "",
      suffix: "",
      section: d.section,
      note: text,
    });
    if (h) props.state.setSelected(h.id);
  };
  const meta = () => {
    const d = props.draft;
    return d.section ? `New note · p. ${d.page + 1} · ${d.section}` : `New note · p. ${d.page + 1}`;
  };
  return (
    <div class={s.card}>
      <div class={s.cardBar} style={{ background: "var(--c-accent)" }} />
      <div class={s.composer}>
        <div class={s.composerMeta}>{meta()}</div>
        <div class={s.composerBox}>
          <textarea
            ref={ta}
            class={s.composerField}
            rows={1}
            placeholder={t("research.addANoteToThisSection")}
            onInput={fit}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
                e.preventDefault();
                void save();
              } else if (e.key === "Escape") {
                e.preventDefault();
                props.state.setDraft(null);
              }
            }}
          />
          <div class={s.composerFoot}>
            <span class={s.composerHints}>{t("research.citeLink")}</span>
            <span class={s.composerSave}>{t("research.toSave", { create: KEY_LABELS.modEnter })}</span>
          </div>
        </div>
      </div>
    </div>
  );
}
