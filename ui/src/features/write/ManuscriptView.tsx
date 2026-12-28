/**
 * Manuscript view (03A / 03E / 03F, Issue 2 §2.2 + 2b §B4): document bar, one
 * file at a time (CodeMirror for text files, the registered file viewer for
 * images/PDFs/other files), status bar, split handle and the right pane
 * (Preview | Notes | Paper | Folder | Focus). Lazy chunk (CodeMirror never
 * lands in the main bundle).
 */
import { batch, createEffect, createMemo, createSignal, on, onCleanup, onMount, Show, untrack } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { Dynamic } from "solid-js/web";
import type { EditorView } from "@codemirror/view";
import { Button } from "~/components/Button";
import { toast } from "~/components/Toast";
import { ToolbarGroup, type ToolbarGroupItem } from "~/components/ToolbarGroup";
import { createPresence } from "~/components/lib/presence";
import { BookOpenSmall, ExportSmall, Focus, FolderSmall, NotesDoc, PreviewDoc } from "~/design/icons";
import { move, setInstant, Swap } from "~/design/motion";
import { changedOf } from "~/features/history/store";
import { relativeTime } from "~/features/projects/format";
import { BlockMenu } from "~/features/blocks/BlockMenu";
import { blockFieldsExtension, fieldStatus } from "~/features/blocks/insertFields";
import { insertBlockIntoView } from "~/features/blocks/insert";
import { openBlockSheet } from "~/features/blocks/seams";
import { checkSelection, documentLanguage, refreshBlocks } from "~/features/blocks/store";
import { openProjectSetup } from "~/features/projects/actions";
import { SyncBanners } from "~/features/sync/Banners";
import { call, commands, events, type Block, type DiagnosticDto, type DocExternal } from "~/ipc/client";
import { t, type MessageKey } from "~/i18n";
import { dispatch, registerAction } from "~/shell/actions";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { now, projectById } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { setSidebarCollapsed, sidebarCollapsed } from "~/shell/ui";
import { acquireDoc, releaseDoc, saveAllDocs, peekDoc, type DocModel } from "./docs";
import { DocumentBar } from "./DocumentBar";
import { revealInView } from "./editor/reveal";
import {
  breadcrumb,
  canGoBack,
  canGoForward,
  defaultUiState,
  emptyHistory,
  fileName,
  firstHeading,
  historyCurrent,
  historyPrune,
  historyStep,
  historyVisit,
  initialFile,
  isLatexFile,
  isTextFile,
  isTypFile,
  parseUiState,
  renameUiPaths,
  splitWidth,
  SPLIT,
  topLabel,
  type PaneMode,
  type PaneSelection,
  type WriteUiState,
} from "./model";
import { attachEditorNav } from "./nav";
import { createOutline, OutlineController } from "./OutlineController";
import { previewWindowOpen, openPreviewWindow, refreshPreviewWindowOpen } from "./previewWindow";
import { PromptPopover, type PromptSpec } from "./PromptPopover";
import { diagnosticsUi, fileViewer, registerEditorExtension, rightPanes, setOpenFile, type EditorTarget } from "./seams";
import { writeSession } from "./session";
import { SplitHandle } from "./SplitHandle";
import { StatusBar } from "./StatusBar";
import { TypstEditor, type CursorInfo } from "./TypstEditor";
import { setManuscriptApi } from "./manuscriptApi";
import s from "./ManuscriptView.module.css";

export default function ManuscriptView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  return (
    <Show when={projectId()} keyed>
      {(id) => <Manuscript projectId={id} />}
    </Show>
  );
}

const PANE_SEGMENTS: { value: PaneMode; label: MessageKey; icon: typeof PreviewDoc }[] = [
  { value: "preview", label: "write.pane.preview", icon: PreviewDoc },
  { value: "notes", label: "write.pane.notes", icon: NotesDoc },
  { value: "paper", label: "write.pane.paper", icon: BookOpenSmall },
  { value: "folder", label: "write.pane.folder", icon: FolderSmall },
];

/** Slide hint for a pane change: a pane to the right enters from the right (rule 7). */
function paneDirection(prev: unknown, next: unknown): 1 | -1 {
  const a = PANE_SEGMENTS.findIndex((p) => p.value === prev);
  const b = PANE_SEGMENTS.findIndex((p) => p.value === next);
  return b >= a ? 1 : -1;
}

function Manuscript(props: { projectId: string }) {
  const session = writeSession(props.projectId);
  const readOnly = () => session.info()?.read_only ?? false;
  // Direct route to a foreign LaTeX folder (6b): the Set up sheet replaces the
  // read-only editor. The normal path is `openProject` in projects/actions.
  createEffect(
    on(
      () => session.info()?.read_only,
      (ro) => {
        if (!ro) return;
        const info = session.info();
        if (info) void openProjectSetup(info.project_id, info.root);
      },
    ),
  );
  const latex = () => isLatexFile(session.info()?.main);
  const outline = createOutline(() => props.projectId);
  const [ui, setUi] = createStore<WriteUiState>(defaultUiState());
  const [initialized, setInitialized] = createSignal(false);
  const [view, setView] = createSignal<EditorView>();
  const [cursor, setCursor] = createSignal<CursorInfo | null>(null);
  const [heading, setHeading] = createSignal<string | null>(null);
  const [edited, setEdited] = createSignal<Record<string, number>>({});
  const [prompt, setPrompt] = createSignal<PromptSpec | null>(null);
  const [addMenu, setAddMenu] = createSignal<{ focusSearch: boolean } | null>(null);
  const [hasSelection, setHasSelection] = createSignal(false);
  const [addAnchor, setAddAnchor] = createSignal<HTMLElement | null>(null);
  const [available, setAvailable] = createSignal(0);
  let body: HTMLDivElement | undefined;

  // ── Boot: restore history/split/pane from `WriteSession.ui_state` ─────────
  const pendingTargets: EditorTarget[] = [];
  const [outlineTimedOut, setOutlineTimedOut] = createSignal(false);
  const timeout = setTimeout(() => setOutlineTimedOut(true), 800);
  onCleanup(() => clearTimeout(timeout));
  createEffect(() => {
    const info = session.info();
    if (!info || untrack(initialized)) return;
    const o = outline.outline();
    const saved = parseUiState(info.ui_state);
    const known = new Set(info.files.map((f) => f.path));
    known.add(info.main);
    saved.history = historyPrune(saved.history, (p) => known.has(p));
    // Without a saved file (and no navigation waiting), wait briefly for the outline to pick the current chapter.
    const needsInitial = !historyCurrent(saved.history) && !pendingTargets.length;
    if (needsInitial && !o && !outlineTimedOut()) return;
    if (needsInitial) saved.history = historyVisit(saved.history, initialFile(info.files, info.main, o));
    setUi(reconcile(saved));
    setInitialized(true);
    for (const t of pendingTargets.splice(0)) openTarget(t);
  });

  // Persist UI state (debounced).
  let persistTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(
      () => (initialized() ? JSON.stringify(ui) : null),
      (json) => {
        if (!json) return;
        clearTimeout(persistTimer);
        persistTimer = setTimeout(() => void call(commands.writeUiStateSet(props.projectId, json)), 500);
      },
      { defer: true },
    ),
  );
  onCleanup(() => {
    if (persistTimer) {
      clearTimeout(persistTimer);
      if (initialized()) void call(commands.writeUiStateSet(props.projectId, JSON.stringify(ui)));
    }
    void saveAllDocs(props.projectId);
  });

  // ── The open file (one at a time) ───────────────────────────────────────
  const openPath = () => historyCurrent(ui.history);
  /** The file in the text editor (null while a non-text file is shown). */
  const editorFile = () => {
    const p = openPath();
    return p && isTextFile(p) ? p : null;
  };

  createEffect(() => {
    const p = openPath();
    setOpenFile(p ? { projectId: props.projectId, path: p } : null);
  });
  onCleanup(() => setOpenFile(null));

  // Hold the open text file's model (unsaved dot) while it is shown.
  const [docModel, setDocModel] = createSignal<DocModel | null>(null);
  createEffect(
    on(editorFile, (path) => {
      const prev = untrack(docModel);
      if (prev && prev.path === path) return;
      setDocModel(path ? acquireDoc(props.projectId, path) : null);
      if (prev) releaseDoc(prev);
    }),
  );
  onCleanup(() => {
    const m = untrack(docModel);
    if (m) releaseDoc(m);
  });
  const dirty = () => docModel()?.dirty() ?? false;

  const visit = (path: string) => setUi("history", (h) => historyVisit(h, path));
  const step = (dir: 1 | -1) => {
    void docModel()?.save();
    pendingReveal = null;
    setUi("history", (h) => historyStep(h, dir));
  };

  // ── Editor navigation (editorNav, outline, status bar error, Folder pane) ──
  let pendingReveal: EditorTarget | null = null;
  function openTarget(t: EditorTarget) {
    if (!initialized()) {
      pendingTargets.push(t);
      return;
    }
    const v = view();
    if (editorFile() === t.path && v && peekDoc(props.projectId, t.path)?.view === v) {
      revealInView(v, t);
      return;
    }
    pendingReveal = isTextFile(t.path) && (t.offset !== undefined || t.line !== undefined || !!t.select) ? t : null;
    if (openPath() !== t.path) void docModel()?.save();
    visit(t.path);
  }
  onCleanup(attachEditorNav(props.projectId, (_pid, t) => openTarget(t)));

  // ── The open file was renamed or deleted (Folder pane, outline rename) ───
  // `deleted` + a snapshot at another path means the buffer moved: follow it,
  // so the editor, the document bar and Back/Forward never keep a dead path.
  // No snapshot = the file is gone (chapter delete, Folder pane Trash): show the
  // previous file. A snapshot at the same path = deleted on disk while dirty;
  // stay, the conflict bar offers Discard.
  const followDocEvent = (e: DocExternal) => {
    if (e.project_id !== props.projectId || e.kind !== "deleted") return;
    const to = e.snapshot?.path;
    if (to && to !== e.path) {
      setUi(renameUiPaths(ui, e.path, to));
      return;
    }
    if (to) return;
    const files = { ...ui.files };
    delete files[e.path];
    const history = historyPrune(ui.history, (p) => p !== e.path);
    batch(() => {
      setUi("files", files);
      const main = session.info()?.main;
      if (history.entries.length) setUi("history", history);
      else if (main) setUi("history", historyVisit(emptyHistory(), main));
    });
  };
  let docEventsAlive = true;
  const docEvents = events.docExternal
    // eslint-disable-next-line solid/reactivity -- Tauri event handler, runs outside a reactive scope
    .listen((e) => docEventsAlive && followDocEvent(e.payload))
    .catch(() => {
      // Plain browser (no Tauri): no file events.
    });
  onCleanup(() => {
    docEventsAlive = false;
    void docEvents.then((unlisten) => unlisten?.()).catch(() => {});
  });

  const onLoad = (path: string, v: EditorView) => {
    updateHeading(v);
    setHasSelection(false);
    const t = pendingReveal;
    if (t && t.path === path) {
      pendingReveal = null;
      // Wait one frame so CodeMirror has measured the new document.
      requestAnimationFrame(() => revealInView(v, t));
    }
  };

  // ── File history keys (⌘← / ⌘→ outside text, ⌃⌘← / ⌃⌘→ everywhere) ─────
  onMount(() => {
    onCleanup(registerAction("go.file-back", () => step(-1)));
    onCleanup(registerAction("go.file-forward", () => step(1)));
  });

  // ── Toolbar ─────────────────────────────────────────────────────────────
  // Keystrokes must not re-render the toolbar: "edited just now" only needs
  // second granularity and the title only changes when the first heading does.
  const updateHeading = (v: EditorView) => setHeading(firstHeading(v.state.doc.sliceString(0, Math.min(v.state.doc.length, 20000))));
  let headingTimer: ReturnType<typeof setTimeout> | undefined;
  let lastEditedAt = 0;
  const onDocChange = (v: EditorView) => {
    const f = editorFile();
    if (f) {
      const nowMs = Date.now();
      if (nowMs - lastEditedAt >= 1000) {
        lastEditedAt = nowMs;
        setEdited((e) => ({ ...e, [f]: nowMs }));
      }
    }
    clearTimeout(headingTimer);
    headingTimer = setTimeout(() => updateHeading(v), 200);
  };
  onCleanup(() => clearTimeout(headingTimer));
  // Relative "edited …" refreshes every minute.
  const [tick, setTick] = createSignal(0);
  const minute = setInterval(() => setTick((t) => t + 1), 60_000);
  onCleanup(() => clearInterval(minute));

  const chapter = () => outline.chapterFor(openPath());
  const title = () => {
    const p = openPath();
    if (!p) return t("write.toolbar.manuscript");
    if (!isTypFile(p) && !isLatexFile(p)) return fileName(p);
    return heading() ?? chapter()?.title ?? fileName(p);
  };
  const editedLabel = () => {
    tick();
    const f = openPath();
    const at = f ? edited()[f] : undefined;
    const iso = at ? new Date(Math.min(at, now().getTime())).toISOString() : projectById(props.projectId)?.last_edited ?? null;
    return iso ? t("write.toolbar.edited", { when: relativeTime(iso, now()) }) : null;
  };

  // ── Right pane + preview window (§B5) ───────────────────────────────────
  void refreshPreviewWindowOpen(props.projectId);
  /** Set while the pane shows Folder only because the preview window opened. */
  let autoFolder = false;
  createEffect(
    on(
      () => initialized() && previewWindowOpen(props.projectId),
      (open) => {
        if (!initialized()) return;
        if (open && untrack(() => ui.pane) === "preview") {
          autoFolder = true;
          setUi("pane", "folder");
        } else if (!open && autoFolder) {
          autoFolder = false;
          if (untrack(() => ui.pane) === "folder") setUi("pane", "preview");
        }
      },
    ),
  );
  const setPane = (p: PaneMode) => {
    autoFolder = false;
    setUi({ pane: p, focus: false });
  };
  /** Deep-link/API selection: "focus" toggles the pane off, a pane shows it. */
  const selectPane = (p: PaneSelection) => {
    if (p === "focus") {
      autoFolder = false;
      setUi("focus", true);
    } else setPane(p);
  };
  const toggleFocus = () => {
    autoFolder = false;
    setUi("focus", (f) => !f);
  };

  // ── Focus mode: pane + handle leave to the right, sidebar collapses (C4) ──
  // The pane stays mounted through its exit (fade + x 16); the editor width and
  // the shell's sidebar use the same spring. Leaving focus reverses both.
  const panePresence = createPresence(() => !ui.focus, {
    appear: false,
    enter: (el) => move(el, { x: [16, 0], opacity: [0, 1] }, "default"),
    exit: (el) => move(el, { x: 16, opacity: 0 }, "default"),
    reenter: (el) => move(el, { x: 0, opacity: 1 }, "default"),
  });
  let collapsedForFocus = false;
  createEffect(
    on(
      () => ui.focus,
      (focus, prev) => {
        if (focus) {
          if (!sidebarCollapsed()) {
            collapsedForFocus = true;
            setSidebarCollapsed(true);
          }
        } else if (prev !== undefined && collapsedForFocus) {
          collapsedForFocus = false;
          setSidebarCollapsed(false);
        }
      },
    ),
  );
  onCleanup(() => {
    if (collapsedForFocus) setSidebarCollapsed(false);
  });

  const paneItems = (): ToolbarGroupItem[] => [
    ...PANE_SEGMENTS.map((o) => ({
      id: o.value,
      icon: o.icon,
      label: t(o.label),
      // Focus is writing only: while it is on, no pane is selected (one thumb).
      on: !ui.focus && ui.pane === o.value,
      onClick: () => setPane(o.value),
    })),
    { id: "focus", icon: Focus, label: t("write.pane.focus"), on: ui.focus, onClick: toggleFocus },
  ];

  // ⌥-click on the Preview segment opens the preview window instead of the pane.
  const paneGroupRef = (el: HTMLElement) => {
    el.addEventListener(
      "click",
      (e) => {
        if (!e.altKey) return;
        const seg = (e.target as Element | null)?.closest?.("button");
        if (seg?.getAttribute("aria-label") !== t("write.pane.preview")) return;
        e.preventDefault();
        e.stopPropagation();
        void openPreviewWindow(props.projectId);
      },
      true,
    );
  };

  const subtitlePrefix = () => {
    const p = openPath();
    if (!p) return null;
    const ch = chapter();
    const section = topLabel(outline.outline()?.top_level) === "Section";
    return ch
      ? section
        ? t("write.crumb.section", { number: ch.number })
        : t("write.crumb.chapter", { number: ch.number })
      : fileName(p);
  };

  useToolbar(() => ({
    title: title(),
    subtitle: [subtitlePrefix(), editedLabel()].filter(Boolean).join(" · "),
    trailing: (
      <>
        <span ref={paneGroupRef} class={s.paneWrap}>
          <ToolbarGroup label={t("write.pane.label")} class={s.paneGroup} items={paneItems()} />
        </span>
        <Show when={!readOnly()}>
          <Button variant="primary" size={30} icon={<ExportSmall />} class={s.export} onClick={() => dispatch("export.pdf")}>
            {t("write.toolbar.exportPdf")}
          </Button>
        </Show>
      </>
    ),
  }));

  // ── Split view ──────────────────────────────────────────────────────────
  const ratio = () => ui.split ?? SPLIT.defaultRatio;
  // Focus re-centres the editor on the same spring: the whole inner width,
  // including the handle column, becomes `--editor-w`.
  const editorWidth = createMemo(() => (ui.focus ? available() + SPLIT.handle : splitWidth(available(), ratio())));
  let skipApply = false;
  let prevFocus = untrack(() => ui.focus);
  createEffect(() => {
    const w = editorWidth();
    const focus = ui.focus;
    if (!body || !available()) {
      prevFocus = focus;
      return;
    }
    if (skipApply) {
      skipApply = false;
      prevFocus = focus;
      return;
    }
    if (focus !== prevFocus) {
      prevFocus = focus;
      move(body, { "--editor-w": `${w}px` } as never, "default");
    } else {
      setInstant(body, { "--editor-w": `${w}px` } as never);
    }
  });
  onMount(() => {
    if (!body) return;
    const measure = () => setAvailable(Math.max(0, (body?.clientWidth ?? 0) - SPLIT.chrome));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(body);
    onCleanup(() => ro.disconnect());
  });
  const commitSplit = (w: number) => {
    skipApply = true;
    setUi("split", available() ? w / available() : null);
  };
  const resetSplit = () => {
    if (!body) return;
    skipApply = true;
    move(body, { "--editor-w": `${splitWidth(available(), SPLIT.defaultRatio)}px` } as never, "default");
    setUi("split", null);
  };

  // ── Status bar data ─────────────────────────────────────────────────────
  const words = () => ({
    chapter: chapter()?.words ?? null,
    total: outline.outline()?.total_words ?? null,
  });
  const jumpToError = (d: DiagnosticDto) => {
    if (d.path) openTarget({ path: d.path, offset: d.from, flash: true, center: true });
  };

  // ── Document bar actions ────────────────────────────────────────────────
  const newChapter = (anchor: HTMLElement) => {
    const pid = props.projectId;
    const section = topLabel(outline.outline()?.top_level) === "Section";
    setPrompt({
      title: section ? t("write.prompt.newSection") : t("write.prompt.newChapter"),
      placeholder: section ? t("write.prompt.sectionTitle") : t("write.prompt.chapterTitle"),
      confirm: t("write.prompt.create"),
      anchor,
      hint: section
        ? t(latex() ? "write.prompt.newSectionHint" : "write.prompt.newTypstSectionHint")
        : t("write.prompt.newChapterHint"),
      submit: async (title) => {
        if (!title) return t("write.prompt.enterTitle");
        const r = await call(commands.outlineCreateChapter(pid, title));
        if (!r.ok) return r.error.message;
        void outline.refetch();
        openTarget({ path: r.data.file, offset: 0 });
        return null;
      },
    });
  };
  const addFigure = async () => {
    const target = editorFile();
    if (!target || (!isTypFile(target) && !isLatexFile(target))) return;
    let source: string | null;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        multiple: false,
        directory: false,
        title: t("write.dialog.addFigure"),
        filters: [{ name: t("write.dialog.images"), extensions: ["png", "jpg", "jpeg", "gif", "svg", "pdf", "webp"] }],
      });
      source = typeof picked === "string" ? picked : null;
    } catch {
      source = null;
    }
    if (!source) return;
    const r = await call(commands.docAddFigure(props.projectId, source));
    if (!r.ok) {
      toast.show({ title: t("write.failure.addFigure"), meta: r.error.message, tone: "error" });
      return;
    }
    const v = view();
    if (v && editorFile() === target && peekDoc(props.projectId, target!)?.view === v) {
      const at = v.state.selection.main.head;
      v.dispatch({ changes: { from: at, insert: r.data.snippet }, selection: { anchor: at + r.data.snippet.length }, userEvent: "input.figure" });
      v.focus();
    } else {
      toast.show({ title: t("write.figure.added", { path: r.data.path }), meta: t("write.figure.openTyp"), tone: "success" });
    }
  };

  // ── Blocks (Issue 12): the one + menu, Insert Block…, Save as Block… ──────
  const canTarget = () => isTypFile(editorFile()) || isLatexFile(editorFile());
  const documentEngine = () => {
    const e = projectById(props.projectId)?.engine;
    if (e === "latex") return "latex" as const;
    if (e === "typst") return "typst" as const;
    return isLatexFile(editorFile()) ? ("latex" as const) : ("typst" as const);
  };
  const newChapterLabel = () =>
    topLabel(outline.outline()?.top_level) === "Section" ? t("blocks.menu.newSection") : t("blocks.menu.newChapter");

  function openAddMenu(focusSearch: boolean) {
    if (!addAnchor()) return;
    setAddMenu({ focusSearch });
  }

  async function saveSelectionAsBlock() {
    const v = view();
    const file = editorFile();
    const sel = v?.state.selection.main;
    // The Edit menu and ⌘K can't grey this out: say what is missing.
    if (!v || !file || !canTarget() || !sel || sel.empty) {
      toast.show({ title: t(v && file && canTarget() ? "blocks.menu.selectFirst" : "blocks.menu.openFileFirst"), tone: "info" });
      return;
    }
    const check = await checkSelection(props.projectId, file, sel.from, sel.to);
    if (!check) {
      toast.show({ title: t("blocks.action.saveFailed"), tone: "error" });
      return;
    }
    openBlockSheet({
      mode: "new",
      check,
      projectId: props.projectId,
      file,
      language: documentLanguage(projectById(props.projectId)?.language ?? "en"),
    });
  }

  async function insertBlock(_file: string, block: Block): Promise<{ ok: boolean; message?: string }> {
    const v = view();
    const file = editorFile();
    if (!v || !file || !canTarget()) return { ok: false, message: t("blocks.menu.openFileFirst") };
    const res = await insertBlockIntoView(v, props.projectId, file, block.id);
    if (res.ok) v.focus();
    return res;
  }

  onMount(() => {
    onCleanup(registerAction("block.insert", () => openAddMenu(true)));
    onCleanup(registerAction("block.save", () => void saveSelectionAsBlock()));
    onCleanup(registerEditorExtension("blocks.fields", (ctx) => blockFieldsExtension(ctx)));
    void refreshBlocks();
  });

  // Imperative API for deep links/tests.
  setManuscriptApi({
    projectId: props.projectId,
    ready: initialized,
    open: (path) => openTarget({ path }),
    openFile: openPath,
    back: () => step(-1),
    forward: () => step(1),
    setPane: selectPane,
    reveal: (t) => openTarget(t),
    view,
    markEdited: (path, at) => setEdited((e) => ({ ...e, [path]: at })),
    fileLoaded: (path) => !!peekDoc(props.projectId, path)?.loaded(),
    closeFile: () => {
      void docModel()?.save();
      setUi("history", emptyHistory());
      setHasSelection(false);
    },
    openAddMenu: (focusSearch) => {
      if (addAnchor()) setAddMenu({ focusSearch });
    },
  });
  onCleanup(() => setManuscriptApi(null));

  // Snapshot gate: state restored, the editor showing its document and (with the
  // live preview open) the first compile done — never the pre-install placeholder.
  useScreenReady(
    () =>
      initialized() &&
      (!editorFile() || !!peekDoc(props.projectId, editorFile()!)?.loaded()) &&
      (pane() !== "preview" || ui.focus || !session.info()?.engine_installed || !!session.compile() || !!session.error()),
  );

  const pane = () => ui.pane;

  return (
    <div class={s.view}>
      <OutlineController projectId={props.projectId} store={outline} currentFile={openPath} open={openTarget} />
      <PromptPopover spec={prompt()} onClose={() => setPrompt(null)} />
      <BlockMenu
        open={!!addMenu()}
        focusSearch={addMenu()?.focusSearch ?? false}
        anchor={addAnchor()}
        onClose={() => setAddMenu(null)}
        projectId={props.projectId}
        language={projectById(props.projectId)?.language ?? "en"}
        engine={documentEngine()}
        canTarget={canTarget()}
        hasSelection={hasSelection()}
        newChapterLabel={newChapterLabel()}
        figureEnabled={canTarget()}
        onNewChapter={(anchor) => newChapter(anchor)}
        onAddFigure={() => void addFigure()}
        onSaveSelection={() => void saveSelectionAsBlock()}
        onEditBlock={(file, block) => openBlockSheet({ mode: "edit", block, file })}
        onInsertBlock={insertBlock}
      />
      <div ref={body} class={s.body}>
        <section class={s.editorCol} aria-label={t("write.editor.label")}>
          <DocumentBar
            crumb={breadcrumb(openPath(), outline.outline())}
            dirty={dirty()}
            changed={!!openPath() && changedOf(props.projectId).includes(openPath()!)}
            canBack={canGoBack(ui.history)}
            canForward={canGoForward(ui.history)}
            onBack={() => step(-1)}
            onForward={() => step(1)}
            onAdd={(anchor) => {
              setAddAnchor(anchor);
              setAddMenu({ focusSearch: false });
            }}
            onAddReady={setAddAnchor}
            addOpen={!!addMenu()}
            readOnly={readOnly()}
          />
          <SyncBanners projectId={props.projectId} />
          <Show
            when={openPath()}
            fallback={
              <div class={s.empty}>
                <p>{t("write.editor.noFile")}</p>
                <button type="button" class={s.emptyAction} onClick={() => visit(session.info()?.main ?? "main.typ")}>
                  {t("write.editor.openMain")}
                </button>
              </div>
            }
          >
            <Show when={editorFile()} fallback={<NonTextFile projectId={props.projectId} path={openPath()!} />}>
              {(file) => {
                onCleanup(() => setView(undefined));
                return (
                  <TypstEditor
                    projectId={props.projectId}
                    path={file()}
                    ariaLabel={t("write.editor.manuscriptAria")}
                    readOnly={readOnly()}
                    onView={setView}
                    onCursor={(c) => {
                      setCursor(c);
                      const sel = view()?.state.selection.main;
                      setHasSelection(!!sel && sel.from !== sel.to);
                    }}
                    onDocChange={onDocChange}
                    onLoad={onLoad}
                    restore={(p) => ui.files[p]}
                    onLeave={(p, memo) => setUi("files", p, memo)}
                  />
                );
              }}
            </Show>
          </Show>
          <StatusBar
            status={session.status()}
            compile={session.compile()}
            projectWarnings={session.projectWarnings?.() ?? []}
            packages={session.packages()}
            words={words()}
            wordsMode={ui.words}
            onToggleWords={() => setUi("words", (w) => (w === "chapter" ? "total" : "chapter"))}
            cursor={editorFile() ? cursor() : null}
            currentPath={openPath()}
            latex={latex()}
            onJumpToError={jumpToError}
            onOpenDiagnostics={(el) => diagnosticsUi.openList(el, props.projectId)}
            fields={editorFile() ? fieldStatus() : undefined}
          />
        </section>
        <Show when={panePresence.mounted()}>
          <SplitHandle
            target={() => body}
            available={available}
            width={editorWidth}
            onCommit={commitSplit}
            onReset={resetSplit}
          />
          <aside
            ref={panePresence.ref}
            class={s.pane}
            classList={{ [s.paneLeaving!]: panePresence.exiting() }}
            aria-label={t(PANE_SEGMENTS.find((x) => x.value === pane())?.label ?? "write.pane.preview")}
          >
            <Swap key={pane()} from={(prev, next) => ({ x: paneDirection(prev, next) * 8 })} class={s.paneSwap}>
              {(key) => {
                // This entry's own pane, fixed at its key (see Swap's children).
                const id = key as PaneMode;
                const Pane = () => rightPanes()[id] ?? null;
                return (
                  <Show when={Pane()} fallback={<PaneUnavailable pane={id} />}>
                    <Dynamic component={Pane()!} projectId={props.projectId} />
                  </Show>
                );
              }}
            </Swap>
          </aside>
        </Show>
      </div>
    </div>
  );
}

/** Images, PDFs and other binaries: the folder slice's viewer, or a plain fallback until it is registered. */
function NonTextFile(props: { projectId: string; path: string }) {
  return (
    <Show
      when={fileViewer()}
      fallback={
        <div class={s.empty}>
          <p>{t("write.editor.notText", { name: fileName(props.path) })}</p>
          <button
            type="button"
            class={s.emptyAction}
            onClick={() => void call(commands.filesOpenDefault(props.projectId, props.path))}
          >
            {t("write.editor.openDefault")}
          </button>
        </div>
      }
    >
      {(V) => <Dynamic component={V()} projectId={props.projectId} path={props.path} />}
    </Show>
  );
}

function PaneUnavailable(props: { pane: PaneMode }) {
  const label = () => {
    switch (props.pane) {
      case "notes":
      case "paper":
        return t("write.pane.unavailableResearch");
      case "folder":
        return t("write.pane.folderLoading");
      default:
        return t("write.pane.previewStarting");
    }
  };
  return (
    <div class={s.unavailable}>
      <span>{label()}</span>
    </div>
  );
}
