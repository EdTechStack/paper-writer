/**
 * Citation style sheet (18A/18B/18C): opens over Document Settings and in
 * Settings › New projects. Applies through `citations_set_style` (or the
 * default setting), shows the footer change line, toast with Undo, the places
 * that were left as they were, own `.csl` files and LaTeX install states.
 */
import { createEffect, createSignal, For, on, onCleanup, Show, untrack } from "solid-js";
import { Button, Sheet, toast } from "~/components";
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
import { openUsage } from "../fixes";
import { bumpCitations } from "../store";
import { CitationStylePicker } from "./CitationStylePicker";
import {
  changeWording,
  cslError,
  shortStyleName,
  TEMPLATE_DEFAULT,
  type CslError,
  type OwnStyleFile,
} from "./model";
import { closeCitationStyleSheet, citationStyleSheetRequest } from "./request";
import { loadStyleTable, styleTable } from "./table";
import s from "./CitationStyleSheet.module.css";

type PlacesKind = "left" | "failed";

type PlacesView = { kind: PlacesKind; title: string; hint: string; places: StylePlace[] };

type InstallError =
  | { kind: "offline" | "other"; title: string; body: string }
  | { kind: "own-tex"; title: string; body: string; command: string }
  | { kind: "error"; title: string; body: string };

type Installing = { name: string; package: string; downloaded: number; total: number | null };

type Source = {
  mode: "document" | "default";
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

const bytes = (n: number, total: number | null) => {
  const mb = (x: number) => `${(x / 1048576).toFixed(1)}`;
  return total == null ? `${mb(n)} MB` : `${mb(n)} of ${mb(total)} MB`;
};

const splitName = (id: string) => id.split(/[\\/]/).pop() ?? id;
const cslFileName = (path: string) => splitName(path);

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
  const [busy, setBusy] = createSignal(false);
  let projectId: string | null = null;
  let cancelled = false;
  let lastChoice: string | null = null;
  const undoInfo = new Map<string, { oldStyle: string; newStyle: string }>();
  let unlistenProgress: (() => void) | undefined;

  createEffect(
    on(citationStyleSheetRequest, (r) => {
      if (!r) return;
      cancelled = false;
      setView("picker");
      setPlaces(null);
      setAddError(null);
      setInstalling(null);
      setInstallError(null);
      setCopied(false);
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
        if (!projectId || p.project_id !== projectId) return;
        setInstalling((cur) => (cur && cur.package === p.spec ? { ...cur, downloaded: p.downloaded, total: p.total } : cur));
      });
    } catch {
      // No Tauri runtime (tests): progress text stays at zero.
    }
  };

  const loadSource = async (r: NonNullable<ReturnType<typeof citationStyleSheetRequest>>) => {
    setOpen(true);
    setLoading(true);
    setSource(null);
    await loadStyleTable(true);
    const table = untrack(styleTable);
    if (r.kind === "default") {
      projectId = null;
      setSource({
        mode: "default",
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
    projectId = r.projectId;
    let project = projectById(r.projectId);
    const [form, picker] = await Promise.all([
      call(commands.frontmatterGet(r.projectId)),
      call(commands.citationsPicker(r.projectId)),
    ]);
    if (!project) {
      const list = await call(commands.projectsList("all", "recent"));
      if (list.ok) project = list.data.projects.find((p) => p.id === r.projectId);
    }
    let hintStyle: string | null = null;
    if (project?.field) {
      try {
        const hint = await commands.citationsHint(project.field);
        hintStyle = typeof hint === "string" ? hint : null;
      } catch {
        hintStyle = null;
      }
    }
    const picked = picker.ok ? picker.data : null;
    const templateId = project?.template_id ?? (form.ok ? form.data.template.id : null);
    let current: string | null = picked?.current ?? (form.ok ? form.data.typography.citation_style : null);
    if (!current || !current.length) current = null;
    const templateLocked = picked?.set_by_template ?? (form.ok ? form.data.typography.set_by_template : false);
    let currentStyle: Source["currentStyle"] = null;
    if (picked && current) {
      const row = picked.styles.find((x) => x.id === current);
      if (row) {
        const fixedName = templateId === "acl-paper" ? "ACL" : templateId === "ieee-conference" ? "IEEE" : row.name;
        currentStyle = { id: row.id, name: templateLocked ? fixedName : row.name, kind: row.kind };
      }
    }
    const ownFiles: OwnStyleFile[] = picked
      ? picked.own_files.map((f) => ({
          id: f.id,
          name: f.name,
          path: f.path,
          kind: picked.styles.find((x) => x.id === f.id)?.kind,
        }))
      : current && current.startsWith("styles/") && current !== "mla" && !table.some((x) => x.id === current)
        ? [{ id: current, name: current.split("/").pop()?.replace(/\.csl$/i, "") ?? current, path: current }]
        : [];
    const templateName =
      r.templateName ??
      (templateId === "acl-paper"
        ? "ACL"
        : templateId === "ieee-conference"
          ? "IEEE Conference"
          : form.ok
            ? form.data.template.name
            : null);
    setSource({
      mode: "document",
      engine: project?.engine ?? "typst",
      styles: table,
      current,
      currentStyle,
      templateDefault: null,
      templateName,
      locked: r.locked ?? templateLocked,
      hintStyle,
      ownFiles,
    });
    setLoading(false);
  };

  const close = () => {
    if (installing()) cancelled = true;
    setOpen(false);
    closeCitationStyleSheet();
  };

  const styleName = (id: string) => {
    const src = source();
    return src?.styles.find((x) => x.id === id)?.name ?? id.split("/").pop()?.replace(/\.csl$/i, "") ?? id;
  };

  const openPlaces = (kind: PlacesKind, list: StylePlace[], styleId: string) => {
    const name = shortStyleName(styleName(styleId));
    const title = kind === "left"
      ? tn("citations.picker.placesTitle", list.length)
      : tn("citations.picker.placesFailedTitle", list.length);
    const hint = kind === "left"
      ? t("citations.picker.placesHint", { name })
      : t("citations.picker.placesFailedHint");
    setPlaces({ kind, title, hint, places: list });
    setView("places");
    setOpen(true);
  };

  const undoStyle = async (token: string) => {
    if (!projectId) return;
    const info = undoInfo.get(token);
    const r = await call(commands.citationsUndoStyle(projectId, token));
    if (!r.ok) {
      toast.show({ title: t("citations.picker.toastUndoFailed"), meta: r.error.message, tone: "error" });
      return;
    }
    bumpCitations(projectId);
    const oldStyle = info?.oldStyle ?? "";
    const oldName = shortStyleName(styleName(oldStyle));
    const restored = r.data.restored;
    const failed = r.data.failed;
    const meta = failed.length
      ? t("citations.picker.toastUndonePartial", { restored, failed: failed.length })
      : restored > 0
        ? tn("citations.picker.pagesRestoredToast", restored)
        : t("citations.picker.noPagesToast");
    const actions = failed.length
      ? [{ label: tn("citations.picker.showLeft", failed.length), onClick: () => openPlaces("failed", failed, oldStyle) }]
      : undefined;
    toast.show({ title: t("citations.picker.toastUndone", { name: oldName }), meta, actions, duration: 8000 });
  };

  const applyStyle = async (id: string) => {
    const src = source();
    if (!src || src.mode !== "document" || !projectId || src.locked || busy()) return;
    if (id === src.current) {
      close();
      return;
    }
    lastChoice = id;
    cancelled = false;
    setAddError(null);
    setInstallError(null);
    setCopied(false);
    const next = src.styles.find((x) => x.id === id);
    const nextName = next?.name ?? styleName(id);
    const pkg = src.engine === "latex" ? (next?.biblatex?.package ?? null) : null;
    if (pkg) {
      await listenProgress();
      setInstalling({ name: shortStyleName(nextName), package: pkg, downloaded: 0, total: null });
    }
    setBusy(true);
    const r = await call(commands.citationsSetStyle(projectId, id));
    setBusy(false);
    setInstalling(null);
    if (cancelled) {
      if (r.ok) {
        await call(commands.citationsUndoStyle(projectId, r.data.undo_token));
      }
      return;
    }
    if (!r.ok) {
      failApply(r.error, next, src);
      return;
    }
    bumpCitations(projectId);
    const change = r.data;
    undoInfo.set(change.undo_token, { oldStyle: change.old_style, newStyle: change.new_style });
    close();
    showAppliedToast(change, next);
  };

  const failApply = (error: AppError, next: CitationStyle | undefined, src: Source) => {
    const name = shortStyleName(next?.name ?? styleName(lastChoice ?? ""));
    const currentName = styleName(src.current ?? "");
    const packageName = next?.biblatex?.package ?? "";
    const isInstall =
      src.engine === "latex" &&
      !!packageName &&
      (error.kind === "Network" || /could not be installed|offline|internet|TeX installation|tlmgr/i.test(error.message + " " + (error.detail ?? "")));
    if (isInstall) {
      const title = t("citations.picker.installFailed", { name });
      if (error.detail === "offline" || /offline|internet|connect/i.test(error.message)) {
        setInstallError({
          kind: "offline",
          title,
          body: t("citations.picker.installFailedOffline", { current: currentName }),
        });
      } else if (/TeX installation|tlmgr/i.test(error.message)) {
        setInstallError({
          kind: "own-tex",
          title,
          body: t("citations.picker.installFailedOwnTex", {
            name,
            command: t("citations.picker.installCommand", { package: packageName }),
          }),
          command: t("citations.picker.installCommand", { package: packageName }),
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

  const showAppliedToast = (change: StyleChange, next: CitationStyle | undefined) => {
    const name = shortStyleName(next?.name ?? styleName(change.new_style));
    const meta =
      change.adjusted > 0
        ? tn("citations.picker.pagesAdjustedToast", change.adjusted)
        : t("citations.picker.noPagesToast");
    const actions = [
      { label: t("citations.picker.undo"), onClick: () => void undoStyle(change.undo_token) },
      ...(change.unrecognised.length
        ? [{
            label: tn("citations.picker.showLeft", change.unrecognised.length),
            onClick: () => openPlaces("left", change.unrecognised, change.new_style),
          }]
        : []),
    ];
    toast.show({
      title: t("citations.picker.toastNow", { name }),
      meta,
      actions,
      duration: 9000,
    });
  };

  const chooseFile = async () => {
    if (!projectId || busy()) return;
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
    setBusy(true);
    const r = await call(commands.citationsAddStyleFile(projectId, path));
    setBusy(false);
    if (!r.ok) {
      setAddError(cslError(r.error, cslFileName(String(path))));
      return;
    }
    const file = r.data;
    setSource((cur) => {
      if (!cur) return cur;
      return { ...cur, ownFiles: [...cur.ownFiles.filter((f) => f.id !== file.id && f.name !== file.name), { id: file.id, name: file.name, path: file.path }] };
    });
    await applyStyle(file.id);
  };

  const applyDefault = async (id: string) => {
    if (busy()) return;
    setInstallError(null);
    const next = id === TEMPLATE_DEFAULT ? null : id;
    setBusy(true);
    const r = await updateSettings((doc) => ({
      ...doc,
      citations: { ...doc.citations, default_style: next },
    }));
    setBusy(false);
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
    const id = lastChoice;
    setInstallError(null);
    if (id) void applyStyle(id);
  };

  const copyCommand = async (command: string) => {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  // Offline retry runs by itself when the computer is online again.
  createEffect(() => {
    const err = installError();
    if (!err || err.kind !== "offline" || typeof window === "undefined") return;
    const onOnline = () => retry();
    window.addEventListener("online", onOnline);
    onCleanup(() => window.removeEventListener("online", onOnline));
  });

  const pickerSource = () => source();
  const footerTarget = () => {
    const src = source();
    if (!src || src.mode !== "document") return null;
    const id = pointed() ?? src.current;
    if (!id) return null;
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

  const closeLabel = () => {
    const src = source();
    if (src?.locked || src?.mode === "default" || view() === "places" || installError()) return t("common.close");
    return t("common.cancel");
  };

  return (
    <Sheet
      open={open()}
      onClose={close}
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
                          openUsage(p);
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
            when={pickerSource()}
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
                      progress: bytes(inst().downloaded, inst().total),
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
        <Button variant="secondary" size={30} onClick={close}>
          {closeLabel()}
        </Button>
      </div>
    </Sheet>
  );
}
