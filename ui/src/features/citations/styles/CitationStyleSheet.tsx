/**
 * Citation style sheet (18A/18B/18C): opens over Document Settings and in
 * Settings › New projects. Applies through `citations_set_style` (or the
 * default setting), shows the footer change line, toast with Undo, the places
 * that were left as they were, own `.csl` files and LaTeX install states.
 */
import { createEffect, createSignal, For, on, onCleanup, Show, untrack } from "solid-js";
import { Sheet, toast } from "~/components";
import { Close } from "~/design/icons";
import { t, tn } from "~/i18n";
import {
  call,
  commands,
  events,
  type AppError,
  type CitationKind,
  type CitationStyle,
  type EngineKind,
  type StyleChange,
  type StylePlace,
} from "~/ipc/client";
import { projectById } from "~/shell/stores";
import { updateSettings } from "~/features/settings/store";
import { openInEditor } from "~/features/write/nav";
import { bumpCitations } from "../store";
import { CitationStylePicker } from "./CitationStylePicker";
import {
  changeLabels,
  changeWording,
  cslError,
  CSL_CODE,
  mbLabel,
  shortStyleName,
  TEMPLATE_DEFAULT,
  type CslError,
  type OwnStyleFile,
} from "./model";
import { bumpCitationStyle, closeCitationStyleSheet, citationStyleSheetRequest } from "./request";
import { loadStyleTable, styleTable } from "./table";
import s from "./CitationStyleSheet.module.css";

type PlacesKind = "left" | "failed";

type PlacesView = { kind: PlacesKind; projectId: string | null; title: string; hint: string; places: StylePlace[] };

type InstallError =
  | { kind: "offline" | "other"; title: string; body: string }
  | { kind: "own-tex"; title: string; body: string; command: string }
  | { kind: "error"; title: string; body: string };

type Installing = { projectId: string; name: string; package: string; downloaded: number; total: number | null };

type Source = {
  mode: "document" | "default";
  projectId: string | null;
  engine: EngineKind;
  styles: CitationStyle[];
  current: string | null;
  currentStyle: { id: string; name: string; kind: CitationKind } | null;
  templateDefault: string | null;
  templateName: string | null;
  locked: boolean;
  hintStyle: string | null;
  ownFiles: OwnStyleFile[];
};

type UndoInfo = { oldStyle: string; newStyle: string; oldName: string; newName: string };

/** The apt/dnf command in the backend's message: only the part that runs in a terminal. */
const distroCommand = (message: string) => /sudo (?:apt|dnf) install [\w.-]*\w/.exec(message)?.[0] ?? null;

const splitName = (id: string) => id.split(/[\\/]/).pop() ?? id;
const cslFileName = (path: string) => splitName(path);
const fallbackName = (id: string) => splitName(id).replace(/\.csl$/i, "");

/** Name of a style inside one captured source (never the live one). */
function nameIn(src: Source, id: string): string {
  return (
    src.styles.find((x) => x.id === id)?.name ??
    (src.currentStyle?.id === id ? src.currentStyle.name : undefined) ??
    src.ownFiles.find((x) => x.id === id)?.name ??
    fallbackName(id)
  );
}

export function CitationStyleSheetHost() {
  const [open, setOpen] = createSignal(false);
  const [source, setSource] = createSignal<Source | null>(null);
  const [loading, setLoading] = createSignal(false);
  const [pointed, setPointed] = createSignal<string | null>(null);
  const [view, setView] = createSignal<"picker" | "places">("picker");
  const [places, setPlaces] = createSignal<PlacesView | null>(null);
  const [addError, setAddError] = createSignal<CslError | null>(null);
  const [installing, setInstalling] = createSignal<Installing | null>(null);
  const [installError, setInstallError] = createSignal<InstallError | null>(null);
  const [copied, setCopied] = createSignal(false);
  const [currentAttempt, setCurrentAttempt] = createSignal<number | null>(null);
  const [defaultBusy, setDefaultBusy] = createSignal(false);
  let attemptSeq = 0;
  let activeAttempt: number | null = null;
  let loadSeq = 0;
  let retryChoice: { projectId: string; styleId: string } | null = null;
  const undoInfo = new Map<string, UndoInfo>();
  let unlistenProgress: (() => void) | undefined;

  createEffect(
    on(citationStyleSheetRequest, (r) => {
      if (!r) return;
      attemptSeq += 1;
      activeAttempt = null;
      setCurrentAttempt(null);
      setInstalling(null);
      setView("picker");
      setPlaces(null);
      setAddError(null);
      setInstallError(null);
      setCopied(false);
      retryChoice = null;
      setPointed(r.kind === "document" ? (r.previewId ?? null) : null);
      void loadSource(r);
    }),
  );

  onCleanup(() => {
    try {
      const stop = unlistenProgress?.() as unknown;
      if (stop && typeof (stop as Promise<void>).catch === "function") void (stop as Promise<void>).catch(() => {});
    } catch {
      // Test event mocks may not provide unregisterListener.
    }
  });

  const listenProgress = async () => {
    if (unlistenProgress) return;
    try {
      unlistenProgress = await events.enginePackageProgress.listen((e) => {
        const p = e.payload;
        setInstalling((cur) =>
          cur && cur.package === p.spec && cur.projectId === p.project_id
            ? { ...cur, downloaded: p.downloaded, total: p.total }
            : cur,
        );
      });
    } catch {
      // No Tauri runtime (tests): progress text stays at zero.
    }
  };

  const loadSource = async (r: NonNullable<ReturnType<typeof citationStyleSheetRequest>>) => {
    const seq = ++loadSeq;
    setOpen(true);
    setLoading(true);
    setSource(null);
    retryChoice = null;
    await loadStyleTable(true);
    if (seq !== loadSeq) return;
    const table = untrack(styleTable);
    if (r.kind === "default") {
      setSource({
        mode: "default",
        projectId: null,
        engine: "typst",
        styles: table,
        current: r.current ?? null,
        currentStyle: null,
        templateDefault: null,
        templateName: null,
        locked: false,
        hintStyle: null,
        ownFiles: [],
      });
      setLoading(false);
      return;
    }
    let project = projectById(r.projectId);
    const [form, picker] = await Promise.all([
      call(commands.frontmatterGet(r.projectId)),
      call(commands.citationsPicker(r.projectId)),
    ]);
    if (seq !== loadSeq) return;
    if (!project) {
      const list = await call(commands.projectsList("all", "recent"));
      if (seq !== loadSeq) return;
      if (list.ok) project = list.data.projects.find((p) => p.id === r.projectId);
    }
    let hintStyle: string | null = null;
    if (project?.field) {
      try {
        const hint = await commands.citationsHint(project.field);
        if (seq !== loadSeq) return;
        hintStyle = typeof hint === "string" ? hint : null;
      } catch {
        hintStyle = null;
      }
    }
    const picked = picker.ok ? picker.data : null;
    let current: string | null = picked?.current ?? (form.ok ? form.data.typography.citation_style : null);
    if (!current || !current.length) current = null;
    const templateLocked = picked?.set_by_template ?? (form.ok ? form.data.typography.set_by_template : false);
    let currentStyle: Source["currentStyle"] = null;
    if (picked && current) {
      const row = picked.styles.find((x) => x.id === current);
      if (row) currentStyle = { id: row.id, name: row.name, kind: row.kind };
    }
    const ownFiles: OwnStyleFile[] = picked
      ? picked.own_files.map((f) => ({
          id: f.id,
          name: f.name,
          path: f.path,
          kind: picked.styles.find((x) => x.id === f.id)?.kind,
        }))
      : current && current.startsWith("styles/") && current !== "mla" && !table.some((x) => x.id === current)
        ? [{ id: current, name: fallbackName(current), path: current }]
        : [];
    const templateName =
      templateLocked && currentStyle
        ? currentStyle.name
        : form.ok
          ? form.data.template.name
          : null;
    setSource({
      mode: "document",
      projectId: r.projectId,
      engine: project?.engine ?? "typst",
      styles: table,
      current,
      currentStyle,
      templateDefault: null,
      templateName,
      locked: templateLocked,
      hintStyle,
      ownFiles,
    });
    setLoading(false);
  };

  const close = () => {
    // Invalidate any in-flight attempt: its late result is undone quietly.
    if (activeAttempt !== null || currentAttempt() !== null) {
      attemptSeq += 1;
      activeAttempt = null;
      setCurrentAttempt(null);
      setInstalling(null);
    }
    retryChoice = null;
    setInstallError(null);
    setCopied(false);
    setOpen(false);
    closeCitationStyleSheet();
  };

  const openPlaces = (kind: PlacesKind, list: StylePlace[], styleName: string, pid: string | null) => {
    const title =
      kind === "left"
        ? tn("citations.picker.placesTitle", list.length)
        : tn("citations.picker.placesFailedTitle", list.length);
    const hint =
      kind === "left"
        ? t("citations.picker.placesHint", { name: shortStyleName(styleName) })
        : t("citations.picker.placesFailedHint");
    setPlaces({ kind, projectId: pid, title, hint, places: list });
    setView("places");
    setOpen(true);
  };

  const undoStyle = async (token: string, pid: string) => {
    const info = undoInfo.get(token);
    const r = await call(commands.citationsUndoStyle(pid, token));
    if (!r.ok) {
      toast.show({ title: t("citations.picker.toastUndoFailed"), meta: r.error.message, tone: "error" });
      return;
    }
    bumpCitations(pid);
    bumpCitationStyle();
    const restored = r.data.restored;
    const failed = r.data.failed;
    const meta = failed.length
      ? t("citations.picker.toastUndonePartial", { restored, failed: failed.length })
      : restored > 0
        ? tn("citations.picker.pagesRestoredToast", restored)
        : t("citations.picker.noPagesToast");
    const oldName = info?.oldName ?? "";
    const newName = info?.newName ?? oldName;
    const labels = changeLabels(oldName, newName);
    const actions = failed.length
      ? [
          {
            label: tn("citations.picker.showLeft", failed.length),
            onClick: () => openPlaces("failed", failed, oldName, pid),
          },
        ]
      : undefined;
    toast.show({ title: t("citations.picker.toastUndone", { name: labels.oldLabel }), meta, actions, duration: 8000 });
  };

  const failApply = (error: AppError, next: CitationStyle | undefined, src: Source, id: string) => {
    const name = shortStyleName(next?.name ?? nameIn(src, id));
    const currentName = nameIn(src, src.current ?? "");
    const packageName = next?.biblatex?.package ?? "";
    if (error.detail === CSL_CODE.offline || error.detail === CSL_CODE.ownTex || error.detail === CSL_CODE.installFailed) {
      const title = t("citations.picker.installFailed", { name });
      retryChoice = { projectId: src.projectId ?? "", styleId: id };
      if (error.detail === CSL_CODE.offline) {
        setInstallError({
          kind: "offline",
          title,
          body: t("citations.picker.installFailedOffline", { current: currentName }),
        });
      } else if (error.detail === CSL_CODE.ownTex) {
        const command = distroCommand(error.message) ?? t("citations.picker.installCommand", { package: packageName });
        setInstallError({
          kind: "own-tex",
          title,
          body: t("citations.picker.installFailedOwnTex", { name, command }),
          command,
        });
      } else {
        setInstallError({
          kind: "other",
          title,
          body: t("citations.picker.installFailedOther", { detail: error.message, current: currentName }),
        });
      }
      return;
    }
    setInstallError({ kind: "error", title: t("citations.picker.actionFailed"), body: error.message });
  };

  const showAppliedToast = (change: StyleChange, oldName: string, newName: string, pid: string) => {
    const labels = changeLabels(oldName, newName);
    const meta =
      change.adjusted > 0
        ? tn("citations.picker.pagesAdjustedToast", change.adjusted)
        : t("citations.picker.noPagesToast");
    const actions = [
      { label: t("citations.picker.undo"), onClick: () => void undoStyle(change.undo_token, pid) },
      ...(change.unrecognised.length
        ? [
            {
              label: tn("citations.picker.showLeft", change.unrecognised.length),
              onClick: () => openPlaces("left", change.unrecognised, newName, pid),
            },
          ]
        : []),
    ];
    toast.show({
      title: t("citations.picker.toastNow", { name: labels.newLabel }),
      meta,
      actions,
      duration: 9000,
    });
  };

  const applyStyle = async (id: string) => {
    const src = source();
    if (!src || src.mode !== "document" || !src.projectId || src.locked || currentAttempt() !== null) return;
    if (id === src.current) {
      close();
      return;
    }
    const attempt = ++attemptSeq;
    activeAttempt = attempt;
    setCurrentAttempt(attempt);
    setAddError(null);
    setInstallError(null);
    setCopied(false);
    const pid = src.projectId;
    const next = src.styles.find((x) => x.id === id);
    const nextName = next?.name ?? nameIn(src, id);
    const pkg = src.engine === "latex" ? (next?.biblatex?.package ?? null) : null;
    if (pkg) {
      await listenProgress();
      if (attempt !== activeAttempt) return;
      setInstalling({ projectId: pid, name: shortStyleName(nextName), package: pkg, downloaded: 0, total: null });
    }
    const r = await call(commands.citationsSetStyle(pid, id));
    if (attempt !== activeAttempt) {
      // A canceled or superseded attempt: undo quietly, never touch the sheet.
      if (r.ok) {
        const undone = await call(commands.citationsUndoStyle(pid, r.data.undo_token));
        if (undone.ok) bumpCitationStyle();
      }
      return;
    }
    activeAttempt = null;
    setCurrentAttempt(null);
    setInstalling(null);
    if (!r.ok) {
      failApply(r.error, next, src, id);
      return;
    }
    bumpCitations(pid);
    bumpCitationStyle();
    const change = r.data;
    const oldName = nameIn(src, change.old_style);
    const newName = next?.name ?? nameIn(src, change.new_style);
    undoInfo.set(change.undo_token, {
      oldStyle: change.old_style,
      newStyle: change.new_style,
      oldName,
      newName,
    });
    close();
    showAppliedToast(change, oldName, newName, pid);
  };

  const chooseFile = async () => {
    const src = source();
    if (!src || !src.projectId || currentAttempt() !== null || defaultBusy()) return;
    const pid = src.projectId;
    setAddError(null);
    setInstallError(null);
    let picked: string | string[] | null;
    try {
      const { open: openDialog } = await import("@tauri-apps/plugin-dialog");
      picked = await openDialog({
        multiple: false,
        directory: false,
        title: t("citations.picker.addFile"),
        filters: [{ name: "CSL", extensions: ["csl"] }],
      });
    } catch {
      return;
    }
    const path = Array.isArray(picked) ? picked[0] : picked;
    if (!path) return;
    const r = await call(commands.citationsAddStyleFile(pid, path));
    if (!r.ok) {
      setAddError(cslError(r.error, cslFileName(String(path))));
      return;
    }
    const file = r.data;
    setSource((cur) => {
      if (!cur || cur.projectId !== pid) return cur;
      return {
        ...cur,
        ownFiles: [
          ...cur.ownFiles.filter((f) => f.id !== file.id && f.name !== file.name),
          { id: file.id, name: file.name, path: file.path },
        ],
      };
    });
    await applyStyle(file.id);
  };

  const applyDefault = async (id: string) => {
    if (defaultBusy()) return;
    setInstallError(null);
    const next = id === TEMPLATE_DEFAULT ? null : id;
    setDefaultBusy(true);
    const r = await updateSettings((doc) => ({
      ...doc,
      citations: { ...doc.citations, default_style: next },
    }));
    setDefaultBusy(false);
    if (!r.ok) {
      setInstallError({ kind: "error", title: t("citations.picker.actionFailed"), body: r.error.message });
      return;
    }
    close();
  };

  const select = (id: string) => {
    const src = source();
    if (!src) return;
    if (src.mode === "default") void applyDefault(id);
    else void applyStyle(id);
  };

  const retry = () => {
    const rc = retryChoice;
    if (!rc) return;
    if (source()?.projectId !== rc.projectId) return;
    setInstallError(null);
    void applyStyle(rc.styleId);
  };

  const copyCommand = async (command: string) => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  // Offline retry runs by itself when the computer is online again (cleared on close).
  createEffect(() => {
    const err = installError();
    if (!err || err.kind !== "offline" || typeof window === "undefined") return;
    const onOnline = () => retry();
    window.addEventListener("online", onOnline);
    onCleanup(() => window.removeEventListener("online", onOnline));
  });

  const footerTarget = () => {
    const src = source();
    if (!src || src.mode !== "document") return null;
    const id = pointed() ?? src.current;
    if (!id) return null;
    if (id === src.current) {
      const next = src.styles.find((x) => x.id === id);
      if (next) return changeWording(next, next, src.engine);
      if (src.currentStyle) {
        return {
          lead: t("citations.picker.currentStyle", { name: src.currentStyle.name }),
          detail: t("citations.picker.currentHint"),
        };
      }
    }
    const next = src.styles.find((x) => x.id === id);
    if (!next) return null;
    const old = src.styles.find((x) => x.id === src.current);
    return changeWording(old, next, src.engine);
  };

  const sheetSubtitle = () => {
    const src = source();
    if (!src) return "";
    if (src.mode === "default") return t("citations.picker.subtitleDefault");
    if (src.locked) return t("citations.picker.subtitleTemplate", { template: src.templateName ?? "" });
    return t("citations.picker.subtitle");
  };

  /** A locked list and the list of places have nothing to say below. */
  const hasFooter = () => !!installing() || !!installError() || (view() === "picker" && !source()?.locked);

  return (
    <Sheet
      open={open()}
      onClose={close}
      closeOnScrim
      width={1200}
      top="24px"
      class={s.sheet}
      label={t("citations.picker.title")}
    >
      <div class={s.header}>
        <div class={s.title}>{t("citations.picker.title")}</div>
        <div class={s.subtitle}>{sheetSubtitle()}</div>
      </div>

      <Show
        when={view() === "picker"}
        fallback={
          <div class={s.placesBody}>
            <Show when={places()}>
              {(pv) => (
                <div class={s.placesCard}>
                  <div class={s.placesHead}>
                    <div class={s.placesTitle}>{pv().title}</div>
                    <div class={s.placesHint}>{pv().hint}</div>
                  </div>
                  <For each={pv().places}>
                    {(p) => (
                      <button
                        type="button"
                        class={s.place}
                        onClick={() => {
                          const target = {
                            path: p.file,
                            line: Math.max(0, p.line - 1),
                            flash: true,
                            center: true,
                          };
                          openInEditor(target, pv().projectId ?? undefined);
                          close();
                        }}
                      >
                        <span class={s.placeChapter}>{p.chapter}</span>
                        <span class={s.placeBody}>
                          <span class={s.placeText}>{p.text}</span>
                          <span class={s.placeMeta}>
                            {t("citations.picker.chapterLine", { chapter: p.chapter, line: p.line })}
                          </span>
                        </span>
                        <span class={s.placeOpen}>{t("citations.picker.open")}</span>
                      </button>
                    )}
                  </For>
                </div>
              )}
            </Show>
          </div>
        }
      >
        <div class={s.body}>
          <Show
            when={source()}
            fallback={<div class={s.loading}>{loading() ? t("common.working") : ""}</div>}
          >
            {(src) => (
              <CitationStylePicker
                engine={src().engine}
                styles={src().styles}
                current={src().current}
                currentStyle={src().currentStyle}
                templateDefault={src().templateDefault}
                locked={src().locked}
                hintStyle={src().hintStyle}
                ownFiles={src().ownFiles}
                mode={src().mode}
                pointAt={pointed()}
                onPoint={setPointed}
                onSelect={select}
                onAddFile={() => void chooseFile()}
                addError={addError()}
                onChooseAnother={() => void chooseFile()}
                label={t("citations.picker.title")}
                class={s.picker}
              />
            )}
          </Show>
        </div>
      </Show>

      <Show when={hasFooter()}>
        <div class={s.footer}>
          <div class={s.footerText}>
            <Show when={installing()}>
              {(inst) => (
                <div class={s.progress}>
                  <span class={s.spinner} aria-hidden="true" />
                  <span class={s.progressBody}>
                    <span class={s.lead}>{t("citations.picker.installing", { name: inst().name })}</span>
                    <span class={s.detail}>
                      {t("citations.picker.installingMeta", {
                        package: inst().package,
                        progress: mbLabel(inst().downloaded, inst().total),
                      })}
                    </span>
                  </span>
                </div>
              )}
            </Show>
            <Show when={!installing() && installError()}>
              {(err) => (
                <div class={s.errorCard} role="alert">
                  <div class={s.errorTitle}>{err().title}</div>
                  <div class={s.errorBody}>{err().body}</div>
                  <Show when={err().kind === "offline" || err().kind === "other"}>
                    <button type="button" class={s.errorAction} onClick={() => retry()}>
                      {t("citations.picker.tryAgain")}
                    </button>
                  </Show>
                  <Show when={err().kind === "own-tex"}>
                    <button
                      type="button"
                      class={s.errorAction}
                      onClick={() => {
                        const e = err();
                        if (e.kind === "own-tex") void copyCommand(e.command);
                      }}
                    >
                      {copied() ? t("citations.picker.copied") : t("citations.picker.copyCommand")}
                    </button>
                  </Show>
                </div>
              )}
            </Show>
            <Show when={!installing() && !installError()}>
              <Show
                when={source()?.mode === "document" && !source()?.locked}
                fallback={
                  <Show when={source()?.mode === "default"}>
                    <div class={s.detail}>{t("citations.picker.defaultHint")}</div>
                  </Show>
                }
              >
                <Show
                  when={footerTarget()}
                  fallback={<div class={s.lead}>{t("citations.picker.pickOne")}</div>}
                >
                  {(line) => (
                    <>
                      <div class={s.lead}>{line().lead}</div>
                      <div class={s.detail}>{line().detail}</div>
                    </>
                  )}
                </Show>
              </Show>
            </Show>
          </div>
        </div>
      </Show>
      {/* Last in the order, so the keyboard starts in the list. */}
      <button type="button" class={s.close} aria-label={t("common.close")} title={t("common.close")} onClick={close}>
        <Close size={12} />
      </button>
    </Sheet>
  );
}
