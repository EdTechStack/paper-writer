/**
 * Export sheet (06A), opened by ⌘⇧E / toolbar "Export PDF" (`export.pdf`) in a
 * project. Export closes the sheet immediately; a toast tracks the job.
 */
import { createEffect, createMemo, createSignal, For, on, onMount, Show, untrack } from "solid-js";
import { createStore } from "solid-js/store";
import { Button, MenuPopover, SegmentedControl, Sheet, toast, Toggle } from "~/components";
import { cx } from "~/components/lib/overlay";
import { ChevronDown, ChevronRightSmall } from "~/design/icons";
import { move, setInstant } from "~/design/motion";
import { t, tn } from "~/i18n";
import { call, commands, inTauri, type AppError, type EmptyField, type ExportFormat, type ExportOverview } from "~/ipc/client";
import { loadSettings, settingsDoc } from "~/features/settings/store";
import { missingLettersOf } from "~/features/write/intel/diagnostics/model";
import { writeSession } from "~/features/write/session";
import { editorNav } from "~/features/write/seams";
import { tildify } from "~/features/settings/panes/General";
import { router } from "~/shell/router";
import { projectById } from "~/shell/stores";
import { primaryKey } from "~/lib/platform";
import {
  defaultStem,
  embedFontsLocked,
  exportEyebrow,
  formatBlocked,
  formatExt,
  formatLabel,
  formatsFor,
  initialSheetState,
  moreOptionsSummary,
  pageRangeError,
  pickPreset,
  presetsFor,
  sheetMeta,
  texLiveVersion,
  toExportOptions,
  cleanFileName,
  type FrontNumbering,
  type LinkColor,
  type SheetState,
} from "./model";
import { loadOverview, overviewEntry, startExport } from "./store";
import s from "./ExportSheet.module.css";

type Session = { projectId: string; overview: ExportOverview; seq: number };

const [session, setSession] = createSignal<Session | null>(null);
const [isOpen, setOpen] = createSignal(false);
const [initialEmptyFields, setInitialEmptyFields] = createSignal<EmptyField[] | null>(null);
let seq = 0;

/** Open 06A for a project (loads the overview first if it isn't cached). `pressExport` runs the check as if Export was pressed (19E). */
export async function openExportSheet(
  projectId: string,
  opts: { moreOptions?: boolean; formatMenu?: boolean; pressExport?: boolean } = {},
): Promise<boolean> {
  const cached = overviewEntry(projectId)?.data;
  const fresh = cached ? null : await loadOverview(projectId);
  const overview = cached ?? fresh;
  if (!overview) {
    const e = overviewEntry(projectId)?.error;
    toast.show({ title: t("export.notAvailable"), meta: e?.message, tone: "error" });
    return false;
  }
  let askedFields: EmptyField[] | null = null;
  if (opts.pressExport) {
    const preset = pickPreset(presetsFor(overview.presets), settingsDoc().export?.default_preset);
    const st = initialSheetState(overview, preset);
    const name = `${cleanFileName(st.fileName) || st.defaultStem}${formatExt(st.format)}`;
    const r = await startExport(projectId, toExportOptions(st, overview.milestones_available), name);
    if (r?.kind === "empty-fields") askedFields = r.fields;
    else return false; // started directly or failed: no question to show
  }
  setInitialMoreOptions(!!opts.moreOptions);
  setInitialFormatMenu(!!opts.formatMenu);
  setInitialEmptyFields(askedFields);
  setSession({ projectId, overview, seq: ++seq });
  setOpen(true);
  if (cached) void loadOverview(projectId); // refresh in the background (pages, size)
  return true;
}

export const exportSheetOpen = isOpen;
export const closeExportSheet = () => setOpen(false);

/** `export.pdf` handler: only meaningful inside a project. */
export function exportAction() {
  const r = router.current();
  const projectId = r.kind === "project" || r.kind === "reader" ? r.projectId : null;
  if (!projectId) {
    toast.show({ title: t("export.openProject"), tone: "info" });
    return;
  }
  if (isOpen()) return;
  void openExportSheet(projectId);
}

const [initialMoreOptions, setInitialMoreOptions] = createSignal(false);
/** Deep links (06A-tex-menu) open the sheet with the Format menu already open. */
const [initialFormatMenu, setInitialFormatMenu] = createSignal(false);

/** Always mounted (`registerOverlay`). The body stays mounted while the sheet animates out. */
export function ExportSheetHost() {
  let confirm: (() => void) | undefined;
  return (
    <Sheet
      open={isOpen()}
      onClose={() => setOpen(false)}
      onConfirm={() => confirm?.()}
      width={560}
      top="22vh"
      labelledBy="export-sheet-title"
    >
      <Show when={session()} keyed>
        {(sess) => <SheetBody session={sess} setConfirm={(fn) => (confirm = fn)} close={() => setOpen(false)} />}
      </Show>
    </Sheet>
  );
}

function SheetBody(props: { session: Session; setConfirm: (fn: () => void) => void; close: () => void }) {
  const projectId = untrack(() => props.session.projectId);
  // Live overview (background refresh updates pages/size), falling back to the one we opened with.
  const o = () => overviewEntry(projectId)?.data ?? props.session.overview;
  const project = () => projectById(projectId);
  const engine = () => project()?.engine;
  const latex = () => engine() === "latex";
  const pdfaBlocked = () => o().pdfa_blocked;
  const presets = () => presetsFor(o().presets);
  const preset = untrack(() => pickPreset(presets(), settingsDoc().export?.default_preset));
  const [st, setSt] = createStore<SheetState>(untrack(() => initialSheetState(o(), preset)));
  const [more, setMore] = createSignal(untrack(initialMoreOptions));
  const [folderDisplay, setFolderDisplay] = createSignal<string | null>(null);
  const [failure, setFailure] = createSignal<AppError | null>(null);
  /** Empty fields from the Rust check: the sheet shows the Export Anyway question. */
  const [emptyFields, setEmptyFields] = createSignal<EmptyField[] | null>(untrack(initialEmptyFields));
  const rangeError = () => (st.format === "zip" ? null : pageRangeError(st.pageRange));
  // Quiet missing-letter note (19E side frame): never blocks Export.
  const missing = createMemo(() => {
    for (const d of writeSession(projectId).diagnostics()) {
      const m = missingLettersOf(d);
      if (m) return { ...m, fix: d.fixes.find((f) => f.action?.kind === "use-system-fonts") ?? null };
    }
    return null;
  });
  const useSystemFonts = async () => {
    const r = await call(commands.engineUseSystemFonts(projectId));
    if (r.ok) await loadSettings();
  };

  // PDF/A stays in the menu but cannot stay selected (a preset may still ask for it).
  createEffect(() => {
    if (st.format === "pdf-a" && pdfaBlocked()) setSt("format", "pdf");
  });

  // The pattern default follows the overview and the milestone switch until the user renames.
  createEffect(
    on(
      () => defaultStem(o(), st.saveMilestone && o().milestones_available),
      (stem) => {
        if (st.fileName === st.defaultStem) setSt({ fileName: stem, defaultStem: stem });
        else setSt("defaultStem", stem);
      },
      { defer: true },
    ),
  );

  const submit = (confirmEmptyFields = false) => {
    if (rangeError()) {
      setMore(true);
      return;
    }
    setFailure(null);
    const options = toExportOptions(st, o().milestones_available);
    const name = `${cleanFileName(st.fileName) || st.defaultStem}${formatExt(st.format)}`;
    void startExport(projectId, options, name, (e) => setFailure(e), confirmEmptyFields).then((r) => {
      if (!r) return;
      if (r.kind === "empty-fields") {
        setEmptyFields(r.fields);
        return;
      }
      props.close();
    });
  };
  const goToField = (field: EmptyField) => {
    props.close();
    void editorNav.open({
      path: field.path,
      select: { from: field.from, to: field.to },
      center: true,
      flash: true,
    });
  };
  onMount(() =>
    props.setConfirm(() => {
      const fields = emptyFields();
      if (fields?.length) goToField(fields[0]!);
      else submit();
    }),
  );

  const chooseFolder = async () => {
    if (!inTauri) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false, title: t("export.saveToDialog"), defaultPath: st.folder ?? o().folder });
    if (typeof picked !== "string") return;
    setSt("folder", picked);
    const { homeDir } = await import("@tauri-apps/api/path");
    setFolderDisplay(tildify(picked, await homeDir().catch(() => undefined)));
  };

  return (
    <Show
      when={emptyFields()}
      fallback={
    <div
      class={s.body}
      tabIndex={-1}
      data-autofocus
      onKeyDown={(e) => {
        // Return = the default button (Export), unless a control handles it.
        if (e.key === "Enter" && !e.metaKey && !e.ctrlKey && e.target === e.currentTarget) {
          e.preventDefault();
          submit();
        }
      }}
    >
      <div class={s.header}>
        <div class={s.eyebrow}>{exportEyebrow(project()?.kind)}</div>
        <FileTitle
          value={st.fileName}
          ext={formatExt(st.format)}
          onChange={(v) => setSt("fileName", v || st.defaultStem)}
        />
        <div class={s.meta}>{sheetMeta(o(), st.format)}</div>
      </div>

      <div class={s.rows}>
        <div class={cx(s.row, s.formatRow, pdfaBlocked() && s.formatRowTall)}>
          <div class={s.formatRowMain}>
            <span class={s.rowLabel} id="export-format-label">
              {t("export.format")}
            </span>
            <FormatSelect
              value={st.format}
              formats={formatsFor()}
              latex={latex()}
              blocked={pdfaBlocked()}
              initialOpen={untrack(initialFormatMenu)}
              onChange={(f) => setSt("format", f)}
            />
          </div>
          <Show when={pdfaBlocked()}>
            <div class={s.formatHintLine}>
              {pdfaBlocked()} ·{" "}
              <button type="button" class={s.formatHintLink} onClick={() => void openCompiler(projectId, props.close)}>
                {t("export.changeCompiler")}
              </button>
            </div>
          </Show>
        </div>
        <Show when={st.format !== "zip"}>
          <div class={s.row}>
            <span class={s.rowLabel} id="export-embed-label">
              {t("export.embedFonts")}
              <Show when={embedFontsLocked(st.format)}>
                <span class={s.rowHint}>{t("export.requiredPdfA")}</span>
              </Show>
            </span>
            <Toggle
              size="sm"
              class={s.accentToggle}
              labelledBy="export-embed-label"
              checked={embedFontsLocked(st.format) || st.embedFonts}
              disabled={embedFontsLocked(st.format)}
              onChange={(v) => setSt("embedFonts", v)}
            />
          </div>
          <div class={s.row}>
            <span class={s.rowLabel} id="export-bookmarks-label">
              {t("export.bookmarks")}
            </span>
            <Toggle
              size="sm"
              class={s.accentToggle}
              labelledBy="export-bookmarks-label"
              checked={st.bookmarks}
              onChange={(v) => setSt("bookmarks", v)}
            />
          </div>
        </Show>
        <Show when={o().milestones_available}>
          <div class={cx(s.row, s.rowTall)}>
            <span class={s.rowText}>
              <span class={s.rowLabel} id="export-milestone-label">
                {t("export.saveMilestone")}
              </span>
              <span class={s.rowSub}>
                {o().next_version
                  ? t("export.milestoneBecomes", {
                      version: o().next_version ?? "",
                      name: st.milestoneName ?? t("export.milestoneDefault"),
                      kind: st.format === "zip" ? t("export.bundle") : t("export.pdf"),
                    })
                  : t("export.milestoneName", { name: st.milestoneName ?? t("export.milestoneDefault") })}
              </span>
            </span>
            <Toggle
              size="sm"
              class={s.accentToggle}
              labelledBy="export-milestone-label"
              checked={st.saveMilestone}
              onChange={(v) => setSt("saveMilestone", v)}
            />
          </div>
        </Show>
        <MoreOptions
          open={more()}
          onToggle={() => setMore((m) => !m)}
          st={st}
          setSt={setSt}
          rangeError={rangeError()}
          latex={latex()}
        />
      </div>

      <Show when={missing()}>
        {(m) => (
          <div class={s.missingNote}>
            <span class={s.missingDot} />
            <span>
              {t(m().count === 1 ? "export.missingLettersOne" : "export.missingLettersMany", {
                count: m().count,
                letters: m().letters,
              })}
              <Show when={m().fix}>
                {" "}
                <button type="button" class={s.missingLink} onClick={() => void useSystemFonts()}>
                  {t("export.useSystemFonts")}
                </button>
              </Show>
            </span>
          </div>
        )}
      </Show>

      <Show when={failure()}>
        {(e) => (
          <div class={s.failure} role="alert">
            <span class={s.failureDot} />
            <span class={s.failureText}>{e().message}</span>
            <span class={s.failureSep}>·</span>
            <button type="button" class={s.failureAction} onClick={() => submit()}>
              {e().action === "locate" ? t("export.open") : t("export.tryAgain")}
            </button>
          </div>
        )}
      </Show>
      <footer class={s.footer}>
        <div class={s.footerText}>
          <button type="button" class={s.folder} onClick={() => void chooseFolder()} title={t("export.chooseFolder")}>
            {t("export.savesTo", { folder: folderDisplay() ?? o().folder_display })}
          </button>
          <span class={s.compiler}>
            {latex()
              ? t("export.pinnedCompilerLatex", {
                  compiler: (o().latex_compiler ?? "pdfLaTeX"),
                  version: texLiveVersion(o().typst_version),
                })
              : t("export.pinnedCompiler", { version: o().typst_version })}
            <Show when={!latex() && o().compiler_sha}>
              {(sha) => (
                <>
                  {" · "}
                  <span class={s.sha}>{t("export.sha", { sha: sha() })}</span>
                </>
              )}
            </Show>
          </span>
        </div>
        <Button variant="secondary" size={30} onClick={props.close}>
          {t("write.prompt.cancel")}
        </Button>
        <Button size={30} onClick={() => submit()}>
          {t("export.export")}
        </Button>
      </footer>
    </div>
      }
    >
      {(fields) => (
        <EmptyFieldsBody
          fields={fields()}
          onCancel={props.close}
          onAnyway={() => {
            setEmptyFields(null);
            submit(true);
          }}
          onGoFirst={() => goToField(fields()[0]!)}
        />
      )}
    </Show>
  );
}

/** First characters of a list joined as the export question reads them ("⟦A⟧, ⟦B⟧ and ⟦C⟧"). */
export function fieldNamesList(fields: readonly EmptyField[]): string {
  const names = fields.map((f) => `⟦${f.name}⟧`);
  if (names.length <= 1) return names[0] ?? "";
  if (names.length === 2) return `${names[0]} and ${names[1]}`;
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/**
 * 19E: the question that replaces the export sheet's options (and is shown as
 * a sheet over the Export page) before a PDF with empty fields is written.
 * Return = Go to First Field, Esc/Cancel = back out.
 */
export function EmptyFieldsBody(props: {
  fields: readonly EmptyField[];
  onCancel: () => void;
  onAnyway: () => void;
  onGoFirst: () => void;
}) {
  const count = () => props.fields.length;
  const multipleFiles = () => new Set(props.fields.map((f) => f.path)).size > 1;
  const body = () =>
    count() === 1
      ? t("export.emptyFieldsBodyOne", { fields: fieldNamesList(props.fields) })
      : t("export.emptyFieldsBodyMany", { fields: fieldNamesList(props.fields) });
  return (
    <div
      class={s.body}
      tabIndex={-1}
      data-autofocus
      onKeyDown={(e) => {
        if (e.key === "Enter" && !e.metaKey && !e.ctrlKey && e.target === e.currentTarget) {
          e.preventDefault();
          props.onGoFirst();
        }
      }}
    >
      <div class={s.header}>
        <div class={s.eyebrow}>{t("export.emptyEyebrow")}</div>
        <h2 class={s.title} id="export-sheet-title">
          {tn("export.emptyFieldsTitle", count())}
        </h2>
        <div class={s.meta}>{body()}</div>
      </div>
      <div class={s.emptyRows}>
        <div class={s.emptyList} role="list">
          <For each={props.fields}>
            {(f) => (
              <div class={s.emptyRow} role="listitem">
                <span class={s.emptyDot} />
                <span class={s.emptyName}>{f.name}</span>
                <span class={s.emptyLine}>
                  {multipleFiles()
                    ? t("export.fieldFileLine", { file: f.path, line: f.line })
                    : t("export.fieldLine", { line: f.line })}
                </span>
              </div>
            )}
          </For>
        </div>
      </div>
      <footer class={s.footer}>
        <Button variant="secondary" size={30} onClick={props.onCancel}>
          {t("write.prompt.cancel")}
        </Button>
        <div class={s.footerText} />
        <Button variant="secondary" size={30} onClick={props.onAnyway}>
          {t("export.exportAnyway")}
        </Button>
        <Button size={30} onClick={props.onGoFirst}>
          {t("export.goToFirstField")}
        </Button>
      </footer>
    </div>
  );
}

/** 30 px file name; click to rename (Enter/blur commits, Esc reverts). */
function FileTitle(props: { value: string; ext: string; onChange: (v: string) => void }) {
  const [editing, setEditing] = createSignal(false);
  let input: HTMLInputElement | undefined;
  const commit = () => {
    if (!editing()) return;
    props.onChange(cleanFileName(input?.value ?? ""));
    setEditing(false);
  };
  createEffect(() => {
    if (editing() && input) {
      input.focus();
      input.select();
    }
  });
  return (
    <h2 class={s.title} id="export-sheet-title">
      <Show
        when={editing()}
        fallback={
          <button type="button" class={s.titleButton} onClick={() => setEditing(true)} title={t("export.rename")}>
            {props.value}
            <span class={s.ext}>{props.ext}</span>
          </button>
        }
      >
        <span class={s.titleEdit}>
          <input
            ref={input}
            class={s.titleInput}
            value={props.value}
            aria-label={t("export.fileName")}
            spellcheck={false}
            size={Math.max(4, props.value.length)}
            onInput={(e) => (e.currentTarget.size = Math.max(4, e.currentTarget.value.length))}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !primaryKey(e)) {
                e.preventDefault();
                commit();
              } else if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                setEditing(false);
              }
            }}
            onBlur={commit}
          />
          <span class={s.ext}>{props.ext}</span>
        </span>
      </Show>
    </h2>
  );
}

function FormatSelect(props: {
  value: ExportFormat;
  formats: ExportFormat[];
  latex: boolean;
  blocked: string | null;
  initialOpen?: boolean;
  onChange: (f: ExportFormat) => void;
}) {
  const [open, setOpen] = createSignal(!!props.initialOpen);
  let trigger!: HTMLButtonElement;
  const label = () => formatLabel(props.value, props.latex);
  return (
    <>
      <button
        ref={trigger}
        type="button"
        class={s.format}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={`${t("export.format")} ${label().value} ${label().hint}`}
        aria-describedby="export-format-value"
        onClick={() => setOpen((v) => !v)}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setOpen(true);
          }
        }}
      >
        <span id="export-format-value" class={s.formatValue}>
          {label().value}
        </span>
        {" "}
        <span class={s.formatHint}>{label().hint}</span>
        <ChevronDown class={s.chevron} />
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        width={320}
        label={t("export.format")}
        items={props.formats.map((f) => {
          const info = formatLabel(f, props.latex);
          const blocked = formatBlocked(f, props.blocked);
          return {
            id: f,
            label: info.value,
            subtitle: blocked ?? (f === "zip" ? info.hint : info.hint.replace(/^for /, "For ")),
            checked: f === props.value,
            disabled: !!blocked,
          };
        })}
        onSelect={(id) => props.onChange(id as ExportFormat)}
      />
    </>
  );
}

/** "Change compiler…": closes the sheet and opens Document Settings › Compiler. */
export async function openCompiler(projectId: string, close?: () => void) {
  close?.();
  router.navigate({ kind: "project", projectId, view: "frontmatter" });
  const start = performance.now();
  while (!document.getElementById("fm-compiler") && performance.now() - start < 8000) {
    await new Promise((r) => setTimeout(r, 30));
  }
  document.getElementById("fm-compiler")?.scrollIntoView({ block: "start" });
}

function MoreOptions(props: {
  open: boolean;
  onToggle: () => void;
  st: SheetState;
  setSt: (k: keyof SheetState, v: SheetState[keyof SheetState]) => void;
  rangeError: string | null;
  latex: boolean;
}) {
  let panel!: HTMLDivElement;
  let chevron!: HTMLSpanElement;

  onMount(() => {
    setInstant(chevron, { rotate: props.open ? 90 : 0 });
    panel.style.height = props.open ? "auto" : "0px";
    panel.style.opacity = props.open ? "1" : "0";
  });
  createEffect(
    on(
      () => props.open,
      (open) => {
        move(chevron, { rotate: open ? 90 : 0 }, "snappy");
        const from = panel.offsetHeight;
        panel.style.height = "auto";
        const to = open ? panel.scrollHeight : 0;
        panel.style.height = `${from}px`;
        void move(panel, { height: `${to}px`, opacity: open ? 1 : 0 }, "default").finished.then(() => {
          if (props.open) panel.style.height = "auto";
        });
      },
      { defer: true },
    ),
  );

  const zip = () => props.st.format === "zip";
  return (
    <div class={s.more}>
      <button type="button" class={s.moreHead} aria-expanded={props.open} aria-controls="export-more" onClick={() => props.onToggle()}>
        <span ref={chevron} class={s.moreChevron}>
          <ChevronRightSmall size={10} />
        </span>
        <span class={s.moreLabel}>{t("export.moreOptions")}</span>
        <span class={s.moreSummary}>{props.open ? "" : moreOptionsSummary(props.st, props.latex)}</span>
      </button>
      <div ref={panel} id="export-more" class={s.morePanel} inert={!props.open}>
        <div class={s.moreInner}>
          <Show when={!zip()}>
            <div class={s.subRow}>
              <label class={s.subLabel} for="export-range">
                {t("export.pageRange")}
              </label>
              <span class={s.rangeWrap}>
                <input
                  id="export-range"
                  class={cx(s.range, props.rangeError && s.rangeInvalid)}
                  placeholder={t("export.allPages")}
                  value={props.st.pageRange}
                  spellcheck={false}
                  aria-invalid={!!props.rangeError}
                  aria-describedby={props.rangeError ? "export-range-error" : undefined}
                  onInput={(e) => props.setSt("pageRange", e.currentTarget.value)}
                />
                <Show when={props.rangeError}>
                  <span id="export-range-error" class={s.rangeError} role="alert">
                    {props.rangeError}
                  </span>
                </Show>
              </span>
            </div>
            <Show when={!props.latex}>
              <div class={s.subRow}>
                <span class={s.subLabel}>{t("export.frontNumbering")}</span>
                <SegmentedControl
                  variant="settings"
                  label={t("export.frontNumbering")}
                  value={props.st.frontNumbering}
                  onChange={(v: FrontNumbering) => props.setSt("frontNumbering", v)}
                  options={[
                    { value: "roman", label: t("export.roman") },
                    { value: "arabic", label: t("export.arabic") },
                  ]}
                />
              </div>
            </Show>
            <div class={s.subRow}>
              <span class={s.subLabel}>{t("export.linkColor")}</span>
              <SegmentedControl
                variant="settings"
                label={t("export.linkColor")}
                value={props.st.linkColor}
                onChange={(v: LinkColor) => props.setSt("linkColor", v)}
                options={[
                  { value: "print", label: t("export.linkPrint") },
                  { value: "screen", label: t("export.linkScreen") },
                ]}
              />
            </div>
          </Show>
          <div class={s.subRow}>
            <span class={s.subLabel} id="export-drafts-label">
              {t("export.includeDrafts")}
            </span>
            <Toggle
              size="sm"
              class={s.accentToggle}
              labelledBy="export-drafts-label"
              checked={props.st.includeDrafts}
              onChange={(v) => props.setSt("includeDrafts", v)}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
