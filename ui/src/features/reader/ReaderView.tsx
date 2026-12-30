import { t } from "~/i18n";
import { KEY_LABELS, matchCommand } from "~/shell/shortcuts";
/**
 * The reader (02A Paper / 02B Highlights / 02C zoomed): full window (no app
 * sidebar), a 64 px toolbar with the paper title (popup + "‹ 1 of N ›" when
 * several papers are open), Paper | Highlights, the tool group and zoom.
 * Paper mode = a white reading area with the PDF column across the window; the
 * paper note and the margin notes float above it as cards.
 */
import { createEffect, createMemo, createResource, createSignal, Match, on, onCleanup, onMount, Show, Switch, type JSX } from "solid-js";
import { Button, createPresence, EmptyState, NavArrows, Spinner, toast, ToolbarGroup, type ToolbarGroupItem } from "~/components";
import { move, setInstant } from "~/design/motion";
import { SidebarLeft, ToolArea, ToolComment, ToolHighlight, ToolSelect } from "~/design/icons";
import { citeTarget, quote } from "~/features/research";
import { useReadingTime } from "~/features/reading/tracking";
import { call, commands, type HighlightDto, type PaperDetail, type ReaderDoc } from "~/ipc/client";
import { dispatch, isTextTarget, registerAction } from "~/shell/actions";
import { router, type Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { TitlebarStart } from "~/shell/AppMenu";
import { Sidebar } from "~/shell/Sidebar";
import { bootstrap, projectById } from "~/shell/stores";
import { isMac } from "~/lib/platform";
import { closeCurrentPaper, markMounted, openList, savedView, saveView, setActiveReader, stepPaper, takeReaderTarget, type ReaderTarget } from "./api";
import { FindBar } from "./FindBar";
import { pageOf } from "./format";
import { clampZoom, stepZoom, type Insets } from "./geometry";
import { blockedTarget, plainEvent } from "./keyTarget";
import { HighlightsView } from "./HighlightsView";
import { MarginNotes, MARGIN_WIDTH, MissingMarginNotes } from "./MarginNotes";
import { choosePdfFile, downloadAgain, sourceLabel } from "./missingPdf";
import { OpenPapersMenu } from "./OpenPapers";
import { PaperNotePanel } from "./PaperNotePanel";
import { PdfView } from "./PdfView";
import { createReaderState, type ReaderState, type Tool } from "./state";
import { acquirePaperStore, type PaperStore } from "./store";
import s from "./Reader.module.css";

type ReaderRoute = Extract<Route, { kind: "reader" }>;

/** What the floating cards cover: paper note 12 + 318 + 12 on the left, margin notes on the right (02A). */
const READER_INSETS: Insets = { left: 342, right: MARGIN_WIDTH };

export function ReaderView(props: { route: Route }) {
  const r = () => props.route as ReaderRoute;
  const id = () => `${r().projectId}\u0000${r().citekey}`;
  return (
    <Show when={id()} keyed>
      {(k) => <Reader projectId={k.split("\u0000")[0]!} citekey={k.split("\u0000")[1]!} mode={() => r().mode} />}
    </Show>
  );
}

/** Short toolbar title: the part before a colon ("Tessera"), else the full title. */
export function shortTitle(title: string): string {
  const i = title.indexOf(":");
  return i > 3 && i < 60 ? title.slice(0, i) : title;
}

/** "Abernathy et al. 2020" from the author list. */
export function authorYear(d: Pick<PaperDetail, "authors" | "row">): string {
  const a = d.authors;
  const names = a.length === 0 ? d.row.authors_short : a.length === 1 ? a[0]!.family : a.length === 2 ? `${a[0]!.family} & ${a[1]!.family}` : `${a[0]!.family} et al.`;
  return [names, d.row.year].filter(Boolean).join(" ");
}

function Reader(props: { projectId: string; citekey: string; mode: () => "paper" | "highlights" }) {
  const { store, release } = acquirePaperStore(props.projectId, props.citekey);
  onCleanup(release);
  // Switching between open papers brings each back to its page and zoom.
  const kept = savedView(props.citekey);
  const target: ReaderTarget | undefined = takeReaderTarget(props.projectId, props.citekey) ?? (kept ? { page: kept.page, y: kept.y } : undefined);
  const state = createReaderState({ page: target?.page, zoom: kept?.zoom, tool: "highlight" });
  onCleanup(() => {
    if (openList()?.citekeys.includes(props.citekey)) saveView(props.citekey, { page: state.page(), zoom: state.zoom() });
  });
  if (target?.highlightId) state.setSelected(target.highlightId);
  const [pdfReady, setPdfReady] = createSignal(false);
  const [sidebar, setSidebar] = createSignal(false);
  const [nextTarget, setNextTarget] = createSignal<ReaderTarget | undefined>(target);

  const detail = () => store.detail().data;
  /** LaTeX projects are read-only. */
  const readOnly = () => projectById(props.projectId)?.read_only ?? false;
  const doc = () => store.doc().data;
  /** §8: the paper records a PDF, but its file is not on this Mac. */
  const missingPdf = () => detail()?.attachment_status === "missing";
  const [pdfBusy, setPdfBusy] = createSignal(false);
  const [noticeOpen, setNoticeOpen] = createSignal(true);
  const dismissNotice = () => {
    setNoticeOpen(false);
    void call(commands.libraryDismissVersionNotice(props.projectId, props.citekey)).then((r) => {
      if (r.ok) void store.reload();
    });
  };
  const notFound = () => store.highlights().data?.filter((h) => h.not_found).length ?? 0;

  const refreshAfterPdf = async (ok: boolean, what: string) => {
    setPdfBusy(false);
    if (!ok) {
      toast.show({ title: `Couldn’t ${what}`, tone: "error" });
      return;
    }
    await store.reload();
  };
  const onDownload = async () => {
    setPdfBusy(true);
    const ok = await downloadAgain(props.projectId, props.citekey);
    await refreshAfterPdf(ok, "download the PDF");
  };
  const onChoose = async () => {
    setPdfBusy(true);
    const outcome = await choosePdfFile(props.projectId, props.citekey);
    setPdfBusy(false);
    if (outcome === "cancelled") return;
    if (outcome === "failed") {
      toast.show({ title: "Couldn’t use this PDF", tone: "error" });
      return;
    }
    await store.reload();
  };
  // Without a target the reader opens where the user left off (also for the Highlights subtitle).
  createEffect(on(doc, (d) => d && !target && state.page() === 0 && state.setPage(d.last_page)));
  const loaded = () => !store.doc().loading && !store.detail().loading && !store.highlights().loading;
  useScreenReady(() => loaded() && (props.mode() !== "paper" || !doc() || pdfReady()));
  onMount(() => {
    setActiveReader({ state, citekey: props.citekey, store });
    markMounted("reader");
    onCleanup(() => setActiveReader(null));
  });

  const [chapter] = createResource(() => citeTarget(props.projectId));
  const quoteLabel = () => `Quote in ${chapter()?.label ?? "chapter"}`;

  useReadingTime(props.projectId, props.citekey, state.page, { enabled: () => !bootstrap()?.screen && !!doc() });

  const setMode = (mode: "paper" | "highlights") =>
    router.navigate({ kind: "reader", projectId: props.projectId, citekey: props.citekey, mode }, { replace: true });

  const showInPaper = (h: HighlightDto) => {
    const y = h.rects[0]?.y0 ?? 0;
    setNextTarget({ page: h.page, y, highlightId: h.id });
    state.setPage(h.page);
    state.setSelected(h.id);
    setMode("paper");
  };

  const doQuote = (h: HighlightDto, lastPage?: number) =>
    void quote(props.projectId, { id: h.id, citekey: h.citekey, page: h.page, lastPage, text: h.text });

  const zoomCommand = (id: "view.zoom-in" | "view.zoom-out" | "view.zoom-reset") => {
    state.springNextZoom();
    if (id === "view.zoom-in") state.setZoom((z) => stepZoom(z, 1));
    else if (id === "view.zoom-out") state.setZoom((z) => stepZoom(z, -1));
    else state.setZoom(1);
  };

  // Actions while mounted: find and close paper. Zoom is registered only while
  // the paper shows, so menu, ⌘K and keys never change a hidden paper in Highlights.
  onMount(() => {
    const offs = [
      registerAction("search.contextual", () => {
        if (props.mode() !== "paper") setMode("paper");
        state.setFind((f) => ({ ...f, open: true }));
      }),
      registerAction("window.close", closeCurrentPaper),
    ];
    onCleanup(() => offs.forEach((o) => o()));
  });
  createEffect(() => {
    if (props.mode() !== "paper") return;
    const offs = [
      registerAction("view.zoom-in", () => zoomCommand("view.zoom-in")),
      registerAction("view.zoom-out", () => zoomCommand("view.zoom-out")),
      registerAction("view.zoom-reset", () => zoomCommand("view.zoom-reset")),
    ];
    onCleanup(() => offs.forEach((o) => o()));
  });

  // Next / previous open paper (also from text fields with a modifier key and
  // the Highlights view) and zoom; both ask the command map at each key press.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const id = matchCommand(e, "reader");
      if (id === "reader.next-paper" || id === "reader.previous-paper") {
        if (plainEvent(e) && blockedTarget(e.target)) return;
        if ((openList()?.citekeys.length ?? 0) < 2) return;
        e.preventDefault();
        e.stopPropagation();
        stepPaper(id === "reader.next-paper" ? 1 : -1);
        return;
      }
      if (
        (id === "view.zoom-in" || id === "view.zoom-out" || id === "view.zoom-reset") &&
        props.mode() === "paper" &&
        !blockedTarget(e.target)
      ) {
        e.preventDefault();
        e.stopPropagation();
        // Same path as the menu action: the dedupe in actions.ts stops a key and its menu event from zooming twice.
        dispatch(id, "key");
      }
    };
    window.addEventListener("keydown", onKey, true);
    onCleanup(() => window.removeEventListener("keydown", onKey, true));
  });

  // ⌘Z / ⇧⌘Z (also Ctrl+Y on a PC): undo / redo highlight and paper-note changes. Text fields keep their own undo, and with
  // nothing to undo the key passes on to the Edit menu.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || isTextTarget(e.target) || !(e.metaKey || e.ctrlKey) || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key !== "z" && (isMac || key !== "y")) return;
      const redo = e.shiftKey || key === "y";
      if (!(redo ? store.canRedo() : store.canUndo())) return;
      e.preventDefault();
      void (redo ? store.redo() : store.undo());
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  // Keyboard: fixed page keys and Esc. Zoom and paper switching come from the map.
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || blockedTarget(e.target) || props.mode() !== "paper") return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      if (e.key === "ArrowRight" || e.key === "PageDown") state.goTo(state.page() + 1);
      else if (e.key === "ArrowLeft" || e.key === "PageUp") state.goTo(state.page() - 1);
      else if (e.key === "Escape" && state.find().open) state.setFind((f) => ({ ...f, open: false, hits: [] }));
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  const count = () => store.highlights().data?.length ?? 0;
  const titleText = () => (detail() ? shortTitle(detail()!.row.title) : props.citekey);
  const [papersOpen, setPapersOpen] = createSignal(false);
  let titleBtn: HTMLButtonElement | undefined;

  return (
    <div class={s.reader}>
      <header class={s.toolbar} data-tauri-drag-region>
        <div class={s.toolbarLeft} data-tauri-drag-region>
          <TitlebarStart lights={s.lights!} large />
          <button type="button" class={s.sidebarToggle} aria-label={t("research.showSidebar")} title={t("research.showSidebar")} onClick={() => setSidebar((v) => !v)}>
            <SidebarLeft size={18} />
          </button>
          <NavArrows canBack={router.canBack()} canForward={router.canForward()} onBack={router.back} onForward={router.forward} />
          <div class={s.titleBlock} data-tauri-drag-region>
            {/* The title is the open-papers menu (the "1 of 3" stepper is gone); one paper = plain title. */}
            <Show when={(openList()?.citekeys.length ?? 0) > 1} fallback={<h1 class={s.title}>{titleText()}</h1>}>
              <button
                ref={titleBtn}
                type="button"
                class={s.titleButton}
                aria-haspopup="menu"
                aria-expanded={papersOpen()}
                title={t("research.openPapers")}
                onClick={() => setPapersOpen((v) => !v)}
              >
                <h1 class={s.title}>{titleText()}</h1>
                <svg class={s.titleChevron} width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                  <path d="M2.5 4l2.5 2.5L7.5 4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </button>
              <OpenPapersMenu open={papersOpen()} anchor={titleBtn} current={props.citekey} currentPage={state.page()} onClose={() => setPapersOpen(false)} />
            </Show>
            <div class={s.subtitle}>
              <span class={s.subKey}>@{props.citekey}</span>
              <Show when={detail()}>
                {(d) => (
                  <span class={s.subMeta}>
                    {authorYear(d())} · {pageOf(state.page(), doc()?.page_count ?? d().page_count)}
                  </span>
                )}
              </Show>
            </div>
          </div>
        </div>
        <ModeSwitch mode={props.mode()} count={count()} onChange={setMode} />
        <div class={s.toolbarRight}>
          <ReaderToolGroup tool={state.tool()} onChange={(t) => state.setTool(t)} />
        </div>
      </header>
      <main class={s.mainRole}>
      <Switch>
        <Match when={store.doc().error && store.detail().error}>
          <EmptyState
            title={t("research.thisPaperCanTBeOpened")}
            message={store.detail().error!.message}
            action={<Button variant="secondary" onClick={() => void store.retry()}>{t("research.tryAgain")}</Button>}
          />
        </Match>
        <Match when={props.mode() === "highlights"}>
          <Show when={detail()} fallback={<Loading />}>
            {(d) => (
              <HighlightsView store={store} detail={d()} onShowInPaper={showInPaper} onQuote={doQuote} onBack={() => setMode("paper")} />
            )}
          </Show>
        </Match>
        <Match when={true}>
          <div class={s.body} data-reader-body>
            <Show
              when={doc()}
              fallback={
                <Show when={missingPdf()} fallback={<ColumnFallback store={store} />}>
                  <MissingPdfColumn
                    detail={detail()!}
                    busy={pdfBusy()}
                    onDownload={() => void onDownload()}
                    onChoose={() => void onChoose()}
                  />
                </Show>
              }
            >
              {(dc) => (
                <PaperColumn
                  doc={dc()}
                  store={store}
                  state={state}
                  target={nextTarget()}
                  quoteLabel={quoteLabel()}
                  onQuote={doQuote}
                  onReady={() => setPdfReady(true)}
                  versionChanged={detail()?.version_changed ?? false}
                  initialFit={!kept}
                  notFound={notFound()}
                  noticeOpen={noticeOpen()}
                  onDismissNotice={dismissNotice}
                />
              )}
            </Show>
            {/* Floating cards above the page (02A/02C, 02D without a PDF). */}
            <Show when={detail()}>{(d) => <PaperNotePanel store={store} detail={d()} readOnly={readOnly()} />}</Show>
            <Show when={doc()} fallback={<Show when={missingPdf()}><MissingMarginNotes store={store} /></Show>}>
              {(dc) => <MarginNotes store={store} doc={dc()} state={state} />}
            </Show>
          </div>
        </Match>
      </Switch>
      </main>
      <Show when={sidebar()}>
        <SidebarOverlay onClose={() => setSidebar(false)} />
      </Show>
    </div>
  );
}

function PaperColumn(props: {
  doc: ReaderDoc;
  store: PaperStore;
  state: ReaderState;
  target: ReaderTarget | undefined;
  quoteLabel: string;
  onQuote: (h: HighlightDto, lastPage?: number) => void;
  onReady: () => void;
  versionChanged: boolean;
  initialFit: boolean;
  notFound: number;
  noticeOpen: boolean;
  onDismissNotice: () => void;
}) {
  // B6: the find bar drops in y 12 → 0 and leaves along the same path.
  const find = createPresence(() => props.state.find().open, {
    appear: false,
    enter: (el) => {
      setInstant(el, { y: 12, opacity: 0 });
      return move(el, { y: 0, opacity: 1 }, "default");
    },
    exit: (el) => move(el, { y: 12, opacity: 0 }, "default"),
  });
  return (
    <div class={s.columnWrap}>
      <Show when={props.versionChanged && props.noticeOpen}>
        <VersionNotice notFound={props.notFound} onDismiss={props.onDismissNotice} />
      </Show>
      <PdfView
        store={props.store}
        doc={props.doc}
        state={props.state}
        variant="reader"
        initialPage={props.target?.page ?? (props.state.page() || props.doc.last_page)}
        initialY={props.target?.y}
        quoteLabel={props.quoteLabel}
        onQuote={props.onQuote}
        onReady={props.onReady}
        insets={READER_INSETS}
        initialFit={props.initialFit}
        pagerZoom={{
          percent: Math.round(props.state.zoom() * 100),
          onOut: () => props.state.setZoom((z) => stepZoom(z, -1)),
          onIn: () => props.state.setZoom((z) => stepZoom(z, 1)),
          onSet: (p) => props.state.setZoom(clampZoom(p / 100)),
          outLabel: KEY_LABELS.zoomOut ? t("research.zoomOut2", { zoomOut: KEY_LABELS.zoomOut }) : t("research.zoomOut"),
          inLabel: KEY_LABELS.zoomIn ? t("research.zoomIn2", { zoomIn: KEY_LABELS.zoomIn }) : t("research.zoomIn"),
        }}
      />
      <Show when={!props.doc.has_text}>
        <div class={s.noText}>{t("research.thisPDFHasNoTextLayer")}</div>
      </Show>
      <Show when={find.mounted()}>
        <FindBar ref={find.ref} doc={props.doc} state={props.state} />
      </Show>
    </div>
  );
}

function ColumnFallback(props: { store: PaperStore }) {
  return (
    <div class={s.columnWrap}>
      <Show when={props.store.doc().error} fallback={<Loading />}>
        {(e) => (
          <EmptyState
            title={e().message === "This paper has no PDF" ? "No PDF yet" : "The PDF can't be shown"}
            message={e().message}
            action={<Button variant="secondary" onClick={() => void props.store.retry()}>{t("research.tryAgain")}</Button>}
          />
        )}
      </Show>
    </div>
  );
}

/** 02E: notice above the page after a different PDF version was accepted. */
export function VersionNotice(props: { notFound: number; onDismiss?: () => void }) {
  return (
    <div class={s.versionNotice} role="status">
      <span class={s.versionIcon}>{t("research.i")}</span>
      <span>
        {t("research.thisIsADifferentVersionOf")}
        <Show when={props.notFound > 0}>
          <span class={s.versionCount}> {props.notFound} {t("research.notFound")}</span>
        </Show>
      </span>
      <button type="button" class={s.versionOk} onClick={() => props.onDismiss?.()}>
        {t("research.oK")}
      </button>
    </div>
  );
}

/** 02D: the honest placeholder; highlights and the paper note stay in the side panels. */
export function MissingPdfColumn(props: {
  detail: PaperDetail;
  busy: boolean;
  onDownload: () => void;
  onChoose: () => void;
}) {
  const source = () => sourceLabel(props.detail);
  return (
    <div class={s.columnWrap}>
      <div class={s.missingPdf} data-missing-pdf>
        <svg class={s.missingPdfIcon} width="36" height="40" viewBox="0 0 36 40" aria-hidden="true">
          <path d="M4 3.5h18l10 10v23H4z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" stroke-dasharray="4 3" />
        </svg>
        <h2 class={s.missingPdfTitle}>{t("research.thePDFIsnTOnThis")}</h2>
        <p class={s.missingPdfText}>
          {t("research.your")} {props.detail.highlights.length} {t("research.highlightsMarginNotesAndPaperNote")}
        </p>
        <div class={s.missingPdfActions}>
          <Button icon={<DownloadGlyph />} disabled={props.busy} onClick={props.onDownload}>
            {props.busy ? "Downloading…" : "Download again"}
          </Button>
          <Button variant="secondary" disabled={props.busy} onClick={props.onChoose}>
            {t("research.chooseFile")}
          </Button>
        </div>
        <Show when={source()}>
          <div class={s.missingPdfSource}>{source()}</div>
        </Show>
      </div>
    </div>
  );
}

function DownloadGlyph() {
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path d="M6 1.5v6.5M3.2 5.4L6 8.2l2.8-2.8M2 10.5h8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  );
}

function Loading() {
  return (
    <div class={s.loading}>
      <Spinner />
    </div>
  );
}

function ModeSwitch(props: { mode: "paper" | "highlights"; count: number; onChange: (m: "paper" | "highlights") => void }) {
  let thumb!: HTMLDivElement;
  const btns: Record<string, HTMLButtonElement> = {};
  const place = (animate: boolean) => {
    const b = btns[props.mode];
    if (!b || !thumb) return;
    const to = { x: b.offsetLeft - 2, width: `${b.offsetWidth}px` };
    if (animate) move(thumb, to);
    else setInstant(thumb, to);
  };
  onMount(() => {
    place(false);
    const ro = new ResizeObserver(() => place(false));
    ro.observe(thumb.parentElement!);
    onCleanup(() => ro.disconnect());
  });
  createMemo((prev) => {
    const m = props.mode;
    if (prev !== undefined && prev !== m) place(true);
    return m;
  });
  const seg = (m: "paper" | "highlights", label: JSX.Element) => (
    <button
      ref={(el) => (btns[m] = el)}
      type="button"
      role="radio"
      aria-checked={props.mode === m}
      class={s.seg}
      classList={{ [s.segOn!]: props.mode === m }}
      onClick={() => props.onChange(m)}
    >
      {label}
    </button>
  );
  return (
    <div class={s.modeSwitch} role="radiogroup" aria-label={t("research.readerView")}>
      <div ref={thumb} class={s.segThumb} />
      {seg("paper", "Paper")}
      {seg(
        "highlights",
        <>
          {t("research.highlights")} <span class={s.segCount}>{props.count}</span>
        </>,
      )}
    </div>
  );
}

const TOOLS: ToolbarGroupItem[] = [
  { id: "select", label: "Select", icon: ToolSelect },
  { id: "highlight", label: "Highlight", icon: ToolHighlight },
  { id: "comment", label: "Comment", icon: ToolComment },
  { id: "area", label: "Draw", icon: ToolArea },
];

/** Reader tools (02A): icon-only toggle group, on = white segment + filled glyph. */
export function ReaderToolGroup(props: { tool: Tool; onChange: (t: Tool) => void }) {
  return (
    <ToolbarGroup
      label={t("research.tool")}
      items={TOOLS.map((item) => ({ ...item, on: props.tool === item.id, onClick: () => props.onChange(item.id as Tool) }))}
    />
  );
}

/** The app sidebar as an overlay over the full-window reader (toolbar toggle). */
function SidebarOverlay(props: { onClose: () => void }) {
  let el!: HTMLDivElement;
  onMount(() => {
    setInstant(el, { x: -24, opacity: 0 });
    move(el, { x: 0, opacity: 1 });
    const onDown = (e: PointerEvent) => {
      if (!el.contains(e.target as Node)) props.onClose();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose();
    // Delay the outside-click listener so the pointer-up that opened the overlay
    // does not close it again; the timer is cleared on unmount (a fast close must
    // not leave a listener on a disposed component).
    const timer = setTimeout(() => window.addEventListener("pointerdown", onDown), 0);
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      clearTimeout(timer);
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onKey);
    });
  });
  // Navigating from the sidebar closes it (the route changes away from the reader anyway).
  return (
    <div ref={el} class={s.sidebarOverlay} onClick={(e) => (e.target as HTMLElement).closest("button,a") && props.onClose()}>
      <Sidebar overlay />
    </div>
  );
}
