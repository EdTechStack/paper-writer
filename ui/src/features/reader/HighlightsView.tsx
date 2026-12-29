import { t } from "~/i18n";
/**
 * 02B Highlights: a centered 720 column — title, "14 from <paper> · @key",
 * one filter & sort button, groups per page. Items: color bar, serif quote,
 * note (click to edit inline), cite keys, "Used in … · edited …", "p. 2 ↗"
 * (hover: "Show in paper →"). ⌘C on a focused item copies it as a Typst quote;
 * on the Mac it can also be dragged into another window.
 */
import { createMemo, createResource, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Button, FilterSortButton, toast, type FilterSortSection } from "~/components";
import { Pencil } from "~/design/icons";
import { citationsVersion } from "~/features/citations/store";
import {
  citationContextMissingToast,
  citeTarget,
  loadCitationContext,
  pdfPage,
} from "~/features/research/actions";
import { projectTitle, rememberCopiedQuote, shortAuthorYear } from "~/features/research/copiedQuote";
import { citationText, normalizeQuote, pagesFromLabels } from "~/features/research/format";
import { settingsDoc } from "~/features/settings/store";
import { cursorSync, editorNav } from "~/features/write/seams";
import { isMac, primaryKey } from "~/lib/platform";
import { call, commands, events, inTauri, type HighlightColor, type HighlightDto, type PaperDetail } from "~/ipc/client";
import { now } from "~/shell/stores";
import { colorVar, editedLabel, noteText, quoted, usedInLabel } from "./format";
import {
  filterHighlights,
  groupHighlights,
  highlightCounts,
  HIGHLIGHT_SHOWS,
  SHOW_LABEL,
  SORT_LABEL,
  type HighlightShow,
  type HighlightSort,
} from "./highlightsModel";
import type { PaperStore } from "./store";
import s from "./Highlights.module.css";

export type HighlightsViewProps = {
  store: PaperStore;
  detail: PaperDetail;
  onShowInPaper: (h: HighlightDto) => void;
  onQuote: (h: HighlightDto, lastPage?: number) => void;
  /** 07S "Back to the paper" (the reader's Paper mode). */
  onBack: () => void;
};

/** Deep links (07S) set the starting filter before the view mounts. */
export const highlightsScreenState: { color?: HighlightColor | null; withNotes?: boolean } = {};

export function HighlightsView(props: HighlightsViewProps) {
  const [show, setShow] = createSignal<HighlightShow>(highlightsScreenState.color ?? (highlightsScreenState.withNotes ? "notes" : "all"));
  highlightsScreenState.color = undefined;
  highlightsScreenState.withNotes = undefined;
  const [sort, setSort] = createSignal<HighlightSort>("page");
  const [selected, setSelected] = createSignal<string | null>(null);
  const [editing, setEditing] = createSignal<string | null>(null);

  const all = () => props.store.highlights().data ?? [];
  const pid = () => props.store.projectId;
  const [docTick, setDocTick] = createSignal(0);
  const contextKey = () =>
    [
      pid(),
      cursorSync()?.projectId === pid() ? (cursorSync()?.path ?? "") : "",
      citationsVersion(pid()),
      docTick(),
      JSON.stringify(settingsDoc().citations ?? {}),
    ].join("\u0000");
  // Refresh when the cursor target, a document/library save or settings can have changed it.
  const [quoteContext] = createResource(contextKey, async (key) => {
    const id = key.split("\u0000")[0]!;
    const cursor = cursorSync();
    const path = cursor && cursor.projectId === id ? cursor.path : ((await citeTarget(id))?.path ?? "");
    const context = await loadCitationContext(id, path);
    return { key, context };
  });
  const currentContext = () => {
    const r = quoteContext();
    return r && r.key === contextKey() ? r.context : null;
  };
  const [printed] = createResource(
    () => [pid(), props.detail.row.citekey, docTick()] as const,
    async ([id, citekey]) => {
      const r = await call(commands.libraryPrintedPages(id, citekey));
      return r.ok ? r.data.labels : null;
    },
  );
  const quoteOf = (h: HighlightDto): string | null => {
    const context = currentContext();
    if (!context) return null;
    const labels = printed();
    return citationText({
      context,
      keys: [h.citekey],
      pages: labels ? pagesFromLabels(labels, h.page) : pdfPage(h.page),
      quote: h.kind === "area" ? null : h.text,
      form: "normal",
    });
  };
  /** ⌘C on a highlight: clean text (or the citation for an area), source in memory. */
  const copyHighlight = async (h: HighlightDto): Promise<boolean> => {
    const area = h.kind === "area";
    const pages = printed() ? pagesFromLabels(printed()!, h.page) : pdfPage(h.page);
    let clipboard: string;
    if (area) {
      const context = currentContext();
      if (!context) {
        citationContextMissingToast();
        return false;
      }
      clipboard = citationText({ context, keys: [h.citekey], pages, quote: null, form: "normal" });
    } else {
      clipboard = normalizeQuote(h.text);
    }
    try {
      await navigator.clipboard.writeText(clipboard);
    } catch {
      return false;
    }
    const d = props.detail;
    rememberCopiedQuote({
      projectId: pid(),
      citekey: h.citekey,
      text: area ? "" : clipboard,
      clipboard,
      page: h.page,
      lastPage: h.page,
      rects: h.rects,
      section: h.section,
      prefix: "",
      suffix: "",
      color: h.color,
      highlightId: h.id,
      area,
      paperTitle: d.row.title,
      paperShort: shortAuthorYear(d.authors, d.row.authors_short, d.row.year),
      sourceProjectTitle: projectTitle(pid()),
    });
    toast.show({ title: t("highlights.copied"), tone: "success" });
    return true;
  };
  if (inTauri) {
    const mine = (projectId: string) => projectId === props.store.projectId;
    const changed = (path: string) => /\.(typ|tex|bib)$/i.test(path);
    const offs = [
      events.docPatched.listen((e) => {
        if (mine(e.payload.project_id) && changed(e.payload.path)) setDocTick((n) => n + 1);
      }),
      events.docSaved.listen((e) => {
        if (mine(e.payload.project_id) && changed(e.payload.path)) setDocTick((n) => n + 1);
      }),
      events.fsChanged.listen((e) => {
        if (mine(e.payload.project_id) && e.payload.paths.some(changed)) setDocTick((n) => n + 1);
      }),
      events.libraryChanged.listen((e) => {
        if (mine(e.payload.project_id)) setDocTick((n) => n + 1);
      }),
    ];
    onCleanup(() => offs.forEach((p) => void p.then((f) => f())));
  }
  const counts = createMemo(() => highlightCounts(all()));
  const filtered = createMemo(() => filterHighlights(all(), show()));
  const groups = createMemo(() => groupHighlights(filtered(), sort()));

  const subtitle = () => {
    const paper = props.detail.row.title;
    if (show() === "all") return `${counts().all} ${t("research.from")} ${paper}`;
    return `${SHOW_LABEL[show()]} · ${filtered().length} ${t("research.of")} ${counts().all} ${t("research.highlights").toLowerCase()} ${t("research.from")} ${paper}`;
  };

  const sections = (): FilterSortSection[] => [
    {
      id: "show",
      label: t("research.filter"),
      value: show(),
      options: HIGHLIGHT_SHOWS.map((v) => ({
        value: v,
        label: SHOW_LABEL[v],
        count: v === "all" ? counts().all : v === "notes" ? counts().notes : counts().by[v],
      })),
      onChange: (v) => setShow(v as HighlightShow),
    },
    {
      id: "sort",
      label: "Sort by",
      value: sort(),
      options: (Object.keys(SORT_LABEL) as HighlightSort[]).map((k) => ({ value: k, label: SORT_LABEL[k] })),
      onChange: (v) => setSort(v as HighlightSort),
    },
  ];

  return (
    <div class={s.scroll}>
      <div class={s.column}>
        <header class={s.header}>
          <div class={s.headText}>
            <h2 class={s.title}>{t("research.highlights")}</h2>
            <div class={s.sub}>
              <span>{subtitle()} ·</span>
              <span class={s.key}>@{props.detail.row.citekey}</span>
              <Show when={show() !== "all"}>
                <span>· {SORT_LABEL[sort()].toLowerCase()}</span>
              </Show>
            </div>
          </div>
          <FilterSortButton sections={sections()} />
        </header>
        <Show
          when={groups().length}
          fallback={
            <div class={s.empty} role="status">
              <div class={s.emptyIcon} aria-hidden="true">
                <Pencil size={18} />
              </div>
              <Show
                when={all().length}
                fallback={
                  <>
                    <p class={s.emptyText}>{t("highlights.empty")}</p>
                    <Button variant="link" onClick={props.onBack}>
                      {t("highlights.backToPaper")}
                    </Button>
                  </>
                }
              >
                <p class={s.emptyText}>{t("highlights.noMatch")}</p>
                <Button variant="link" onClick={() => setShow("all")}>
                  {t("highlights.showAllColors")}
                </Button>
              </Show>
            </div>
          }
        >
          <For each={groups()}>
            {(g, gi) => (
              <section class={s.group} classList={{ [s.groupFirst!]: gi() === 0 }}>
                <div class={s.groupHead}>
                  <div class={s.groupTitle}>
                    <span class={s.groupName}>{g.title}</span>
                    <Show when={g.detail}>
                      <span class={s.groupDetail}>· {g.detail}</span>
                    </Show>
                  </div>
                  <span class={s.groupCount}>{g.items.length}</span>
                </div>
                <For each={g.items}>
                  {(h) => (
                    <Item
                      h={h}
                      selected={selected() === h.id}
                      editing={editing() === h.id}
                      onSelect={() => setSelected(h.id)}
                      onEdit={() => setEditing(h.id)}
                      onSave={(note) => {
                        setEditing(null);
                        if (note !== (h.note ?? "")) void props.store.updateHighlight(h.id, { note });
                      }}
                      onCancel={() => setEditing(null)}
                      onShow={() => props.onShowInPaper(h)}
                      quote={() => quoteOf(h)}
                      onCopy={() => copyHighlight(h)}
                    />
                  )}
                </For>
              </section>
            )}
          </For>
        </Show>
      </div>
    </div>
  );
}

function Item(props: {
  h: HighlightDto;
  selected: boolean;
  editing: boolean;
  onSelect: () => void;
  onEdit: () => void;
  onSave: (note: string) => void;
  onCancel: () => void;
  onShow: () => void;
  quote: () => string | null;
  onCopy: () => Promise<boolean>;
}) {
  const used = () => usedInLabel(props.h.used_in);
  const edited = () => editedLabel(props.h, now());
  return (
    <article
      class={s.item}
      classList={{ [s.itemSelected!]: props.selected }}
      tabIndex={0}
      draggable={isMac && !props.editing /* WebView2 has no drags out of the page */}
      onClick={props.onSelect}
      onFocus={props.onSelect}
      onDragStart={(e) => {
        const text = props.quote();
        if (!text) {
          e.preventDefault();
          citationContextMissingToast();
          return;
        }
        e.dataTransfer?.setData("text/plain", text);
      }}
      onKeyDown={(e) => {
        if (e.target !== e.currentTarget) return;
        if (e.key === "Enter") props.onShow();
        else if (primaryKey(e) && e.key.toLowerCase() === "c" && !getSelection()?.toString()) {
          e.preventDefault();
          void props.onCopy();
        }
      }}
    >
      <div class={s.bar} style={{ background: props.h.kind === "section" ? "var(--c-accent)" : colorVar(props.h.color) }} />
      <div class={s.body}>
        <Show when={props.h.kind !== "area"} fallback={<div class={s.quote}>{t("research.areaHighlight")}</div>}>
          <div class={s.quote}>{quoted(props.h.text)}</div>
        </Show>
        <Show
          when={props.editing}
          fallback={
            <Show
              when={props.h.note || props.h.note_cites.length}
              fallback={
                <Show when={props.selected}>
                  <button type="button" class={s.addNote} onClick={props.onEdit}>
                    {t("research.addANote")}
                  </button>
                </Show>
              }
            >
              <div class={s.noteRow}>
                <button type="button" class={s.note} title={t("research.editNote")} onClick={props.onEdit}>
                  {noteText(props.h.note, props.h.note_cites)}
                </button>
                <For each={props.h.note_cites}>{(k) => <span class={s.cite}>@{k}</span>}</For>
              </div>
            </Show>
          }
        >
          <InlineNote initial={props.h.note ?? ""} onSave={props.onSave} onCancel={props.onCancel} />
        </Show>
        <Show when={used() || (props.selected && edited())}>
          <div class={s.foot}>
            <Show when={used()}>
              <button
                type="button"
                class={s.used}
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
              <span class={s.edited}>· {edited()}</span>
            </Show>
          </div>
        </Show>
      </div>
      <div class={s.trail}>
        <Show
          when={props.selected}
          fallback={
            <button type="button" class={s.pageLink} onClick={props.onShow} title={t("research.showInPaper")}>
              {t("research.p")} {props.h.page + 1} ↗
            </button>
          }
        >
          <button type="button" class={s.show} onClick={props.onShow}>
            {t("research.showInPaper2")}
          </button>
        </Show>
      </div>
    </article>
  );
}

function InlineNote(props: { initial: string; onSave: (v: string) => void; onCancel: () => void }) {
  let ta!: HTMLTextAreaElement;
  let done = false;
  const fit = () => {
    ta.style.height = "auto";
    ta.style.height = `${ta.scrollHeight}px`;
  };
  onMount(() => {
    fit();
    ta.focus();
  });
  const end = (save: boolean) => {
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
      placeholder={t("research.addANote")}
      onInput={fit}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter" && !e.shiftKey) {
          e.preventDefault();
          end(true);
        } else if (e.key === "Escape") end(false);
      }}
      onBlur={() => end(true)}
    />
  );
}
