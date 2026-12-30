/**
 * Export page (09A / 09B, sidebar › Export): page budget, presets, the export
 * button and Last exports (the fresh row keeps a green tint for 10 s).
 */
import { createEffect, createMemo, createSignal, For, on, onMount, Show, untrack } from "solid-js";
import { Button, EmptyState, MenuPopover, Sheet, Spinner, Toggle } from "~/components";
import { cx } from "~/components/lib/overlay";
import { ChevronUpDown, ExportSmall } from "~/design/icons";
import { DrawnCheck } from "~/features/write/DrawnCheck";
import { dispatch } from "~/shell/actions";
import { move, setInstant } from "~/design/motion";
import {
  call,
  commands,
  type EmptyField,
  type ExportOverview,
  type ExportPresetDto,
  type ExportRecordDto,
} from "~/ipc/client";
import { settingsDoc } from "~/features/settings/store";
import { t, tn } from "~/i18n";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { now, projectById } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { SHORTCUTS, withShortcut } from "~/shell/shortcuts";
import {
  budgetFill,
  budgetMeta,
  budgetRemaining,
  budgetTone,
  DEFAULT_PATTERN,
  exportLabel,
  pickPreset,
  presetDescription,
  defaultStem,
  presetFileName,
  presetOptions,
  presetsFor,
  recordMeta,
  shortDate,
  lastExportSubtitle,
} from "./model";
import { freshRecordId, loadOverview, overviewEntry, reveal, runningCount, startExport } from "./store";
import { EmptyFieldsBody } from "./ExportSheet";
import { editorNav } from "~/features/write/seams";
import s from "./ExportView.module.css";

/** Rows shown before "Show all". */
const RECENT = 3;

export function ExportView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  const entry = () => overviewEntry(projectId());
  const data = () => entry()?.data ?? null;

  createEffect(on(projectId, (id) => id && void loadOverview(id)));
  useScreenReady(() => !!entry() && !entry()!.loading);

  useToolbar(() => ({
    title: t("export.title"),
    subtitle: data() ? lastExportSubtitle(data()!.last_exports, now(), freshRecordId()) : undefined,
  }));

  return (
    <div class={s.page}>
      <Show
        when={data()}
        fallback={
          <Show when={entry()?.error}>
            {(e) => (
              <EmptyState
                class={s.empty}
                title={t("export.notAvailable")}
                message={e().message}
                action={
                  <Button variant="secondary" onClick={() => void loadOverview(projectId())}>
                    {t("export.tryAgain")}
                  </Button>
                }
              />
            )}
          </Show>
        }
      >
        {(o) => <ExportColumn projectId={projectId()} overview={o()} />}
      </Show>
    </div>
  );
}

function ExportColumn(props: { projectId: string; overview: ExportOverview }) {
  const o = () => props.overview;
  const pattern = () => settingsDoc().export?.filename_pattern ?? DEFAULT_PATTERN;
  const project = () => projectById(props.projectId);
  const latex = () => project()?.engine === "latex";
  const engineLine = () =>
    latex()
      ? (o().latex_compiler ?? "pdfLaTeX")
      : t("export.typstVersion", { version: o().typst_version });
  const presets = () => presetsFor(o().presets);
  const blocked = (p: ExportPresetDto | undefined) => (p?.format === "pdf-a" ? o().pdfa_blocked : null);
  const fallback = () => {
    const list = presets();
    const picked = pickPreset(list, settingsDoc().export?.default_preset);
    return picked && !blocked(picked) ? picked : (list.find((p) => !blocked(p)) ?? picked);
  };
  const [selectedId, setSelectedId] = createSignal<string | null>(null);
  const selected = () => presets().find((p) => p.id === selectedId()) ?? fallback();
  const fresh = createMemo(() => o().last_exports.find((r) => r.id === freshRecordId()) ?? null);
  const [saveMilestone, setSaveMilestone] = createSignal(false);
  const savesMilestone = () => saveMilestone() && o().milestones_available;
  const stem = () => defaultStem(o(), savesMilestone());
  const [milestones, setMilestones] = createSignal<string[]>([]);
  const [diffBase, setDiffBase] = createSignal<string | null>(null);
  const [emptyFields, setEmptyFields] = createSignal<EmptyField[] | null>(null);
  const builtFrom = () => o().built_from.replace(/^built from /, "");
  /** The preset's own base, resolved by the backend ("PDF · diff v22" → "v22"). */
  const presetBase = (p: ExportPresetDto | undefined) =>
    p?.tag.startsWith("PDF · diff ") ? p.tag.slice("PDF · diff ".length) : null;
  const reviewPreset = () => presets().find((p) => p.diff_against);
  /** What the supervisor saw last: the newest review export's milestone ("v22"). */
  const lastReviewMilestone = () =>
    o().last_exports.find((r) => r.preset_id === reviewPreset()?.id && r.version)?.version ?? null;
  const base = () =>
    diffBase() ?? lastReviewMilestone() ?? presetBase(reviewPreset()) ?? (builtFrom() || null);

  createEffect(
    on(
      () => o().milestones_available,
      (on) => {
        if (!on) return;
        void call(commands.historyList(props.projectId, "writing", null, 50)).then((r) => {
          if (!r.ok) return;
          const labels = r.data.entries
            .filter((e) => e.kind === "milestone" && e.label)
            .map((e) => e.label!);
          const own = lastReviewMilestone() ?? presetBase(reviewPreset());
          setMilestones(own && !labels.includes(own) ? [own, ...labels] : labels);
          if (!diffBase() && own) setDiffBase(own);
        });
      },
      { defer: true },
    ),
  );

  const exportButtonLabel = () => {
    const format = selected()?.format;
    const base = exportLabel(format);
    return format === "pdf" || format === "pdf-a" ? withShortcut(base, "export.pdf") : base;
  };

  const exportNow = (confirmEmptyFields = false) => {
    const p = selected();
    if (!p || blocked(p)) return;
    void startExport(
      props.projectId,
      presetOptions(p, {
        diffBase: p.diff_against ? base() : null,
        saveMilestone: savesMilestone(),
        milestoneName: null,
      }),
      presetFileName(stem(), p, pattern()),
      undefined,
      confirmEmptyFields,
    ).then((r) => {
      if (r?.kind === "empty-fields") setEmptyFields(r.fields);
    });
  };
  const goToFirst = (field: EmptyField) => {
    setEmptyFields(null);
    void editorNav.open({
      path: field.path,
      select: { from: field.from, to: field.to },
      center: true,
      flash: true,
    });
  };

  return (
    <>
    <div class={s.column}>
      <Budget overview={o()} />

      <section class={s.section} aria-labelledby="export-presets">
        <div class={s.eyebrow} id="export-presets">
          {t("export.preset")}
        </div>
        <PresetList
          presets={presets()}
          selected={selected()?.id ?? null}
          onSelect={setSelectedId}
          onMakeDefault={(id) => void makeDefault(props.projectId, id)}
          blocked={blocked}
          diffBase={base()}
          milestones={milestones()}
          onDiffBase={setDiffBase}
        />
        <Show when={o().milestones_available}>
          <div class={s.milestoneRow}>
            <span class={s.milestoneText}>
              <span class={s.rowLabel} id="export-milestone-label">
                {t("export.saveAsMilestone")}
              </span>
              <span class={s.rowSub}>
                {t("export.milestoneAttached", {
                  version: o().next_version ?? t("export.nextMilestone"),
                  kind: selected()?.format === "zip" ? t("export.bundle") : t("export.pdf"),
                })}
              </span>
            </span>
            <Toggle
              size="sm"
              labelledBy="export-milestone-label"
              checked={saveMilestone()}
              onChange={setSaveMilestone}
            />
          </div>
        </Show>
        <div class={s.action}>
          <span class={s.saves}>
            <Show
              when={fresh()}
              fallback={
                <>
                  {t("export.savesPrefix")} <b>{selected() ? presetFileName(stem(), selected()!, pattern()) : ""}</b>
                  <Show when={o().built_from}> · {o().built_from}</Show> · {engineLine()}
                </>
              }
            >
              {(r) => (
                <>
                  {t("export.savedPrefix")} <b>{r().file_name}</b> {t("export.savedTo", { folder: o().folder_display })} ·{" "}
                  {engineLine()}
                </>
              )}
            </Show>
          </span>
          <Button
            label={exportButtonLabel()}
            icon={runningCount(props.projectId) > 0 ? <Spinner size={12} tone="onAccent" /> : <ExportSmall />}
            disabled={!selected() || !!blocked(selected())}
            onClick={() => exportNow()}
          >
            {exportLabel(selected()?.format)}
          </Button>
        </div>
      </section>

      <Show
        when={o().last_exports.length > 0}
        fallback={
          <EmptyState
            class={s.lastEmpty}
            icon={<ExportSmall />}
            title={t("export.noExports")}
            message={t("states.write.exportEmptyBody")}
            action={
              <span class={s.emptyAction}>
                <Button onClick={() => dispatch("export.pdf")}>{t("states.write.exportPdfEllipsis")}</Button>
                <Show when={SHORTCUTS["export.pdf"]}>{(key) => <span class={s.emptyShortcut}>{key()}</span>}</Show>
              </span>
            }
          />
        }
      >
        <LastExports records={o().last_exports} />
      </Show>
    </div>
    <Sheet
      open={!!emptyFields()}
      onClose={() => setEmptyFields(null)}
      width={560}
      top="22vh"
      labelledBy="export-sheet-title"
    >
      <Show when={emptyFields()}>
        {(fields) => (
          <EmptyFieldsBody
            fields={fields()}
            onCancel={() => setEmptyFields(null)}
            onAnyway={() => {
              setEmptyFields(null);
              exportNow(true);
            }}
            onGoFirst={() => goToFirst(fields()[0]!)}
          />
        )}
      </Show>
    </Sheet>
    </>
  );
}

async function makeDefault(projectId: string, presetId: string) {
  const r = await call(commands.exportSetDefaultPreset(projectId, presetId));
  if (r.ok) await loadOverview(projectId);
}

// ── Page budget ──────────────────────────────────────────────────────────────

function Budget(props: { overview: ExportOverview }) {
  const b = () => props.overview.budget;
  const remaining = () => budgetRemaining(b().pages, b().limit);
  let fill: HTMLDivElement | undefined;
  const width = () => `${(budgetFill(b().pages, b().limit) * 100).toFixed(2)}%`;
  createEffect(on(width, (w) => fill && move(fill, { width: w }), { defer: true }));

  return (
    <section class={s.budget} aria-label={t("export.budget")}>
      <div class={s.budgetHead}>
        <div class={s.budgetCount}>
          <span class={s.pages}>{b().pages}</span>
          <span class={s.ofPages}>{b().limit ? t("export.ofPages", { limit: b().limit! }) : b().pages === 1 ? t("export.pageOne") : t("export.pagesMany")}</span>
        </div>
        <Show when={remaining()}>
          {(r) => <span class={cx(s.remaining, r().over && s.over)}>{r().text}</span>}
        </Show>
      </div>
      <Show when={b().limit}>
        <div
          class={s.track}
          role="meter"
          aria-label={t("export.pagesUsed")}
          aria-valuemin={0}
          aria-valuemax={b().limit ?? 0}
          aria-valuenow={b().pages}
        >
          <div
            ref={(el) => {
              fill = el;
              el.style.width = untrack(width); // first paint at the final width; changes spring
            }}
            class={cx(s.fill, s[budgetTone(b().pages, b().limit)])}
            data-tone={budgetTone(b().pages, b().limit)}
          />
        </div>
      </Show>
      <div class={s.meta}>{budgetMeta(b())}</div>
    </section>
  );
}

// ── Presets ──────────────────────────────────────────────────────────────────

function PresetList(props: {
  presets: readonly ExportPresetDto[];
  selected: string | null;
  onSelect: (id: string) => void;
  onMakeDefault: (id: string) => void;
  blocked: (p: ExportPresetDto | undefined) => string | null;
  diffBase: string | null;
  milestones: readonly string[];
  onDiffBase: (label: string) => void;
}) {
  const rows = new Map<string, HTMLDivElement>();
  const onKeyDown = (e: KeyboardEvent) => {
    const list = props.presets.filter((p) => !props.blocked(p));
    const i = list.findIndex((p) => p.id === props.selected);
    const d = e.key === "ArrowDown" || e.key === "ArrowRight" ? 1 : e.key === "ArrowUp" || e.key === "ArrowLeft" ? -1 : 0;
    if (!d || !list.length) return;
    e.preventDefault();
    const next = list[(i + d + list.length) % list.length]!;
    props.onSelect(next.id);
    rows.get(next.id)?.focus();
  };
  return (
    <div role="radiogroup" aria-label={t("export.presetGroup")} class={s.presets} onKeyDown={onKeyDown}>
      <For each={props.presets}>
        {(p) => {
          const on = () => p.id === props.selected;
          const reason = () => props.blocked(p);
          return (
            <div class={cx(s.preset, on() && s.presetOn, reason() && s.presetDisabled)}>
              <div
                ref={(el) => rows.set(p.id, el)}
                role="radio"
                aria-checked={on()}
                aria-disabled={reason() ? true : undefined}
                tabIndex={on() && !reason() ? 0 : -1}
                class={s.presetMain}
                onClick={() => !reason() && props.onSelect(p.id)}
              >
                <PresetRadio checked={on()} />
                <span class={s.presetText}>
                  <span class={s.presetTitleLine}>
                    <span class={s.presetTitle}>{p.name}</span>
                    <Show when={p.is_default}>
                      <span class={s.defaultTag}>{t("export.default")}</span>
                    </Show>
                  </span>
                  <span class={s.presetDesc}>{reason() ?? presetDescription(p.description, props.diffBase)}</span>
                </span>
              </div>
              <span class={s.presetTrailing}>
                <Show when={!p.is_default && on() && !reason()}>
                  <button type="button" class={s.makeDefault} onClick={() => props.onMakeDefault(p.id)}>
                    {t("export.makeDefault")}
                  </button>
                </Show>
                <Show when={p.diff_against} fallback={<span class={s.presetTag}>{p.tag}</span>}>
                  <Show when={!reason()} fallback={<span class={s.presetTag}>{p.tag}</span>}>
                    <DiffSelect base={props.diffBase} milestones={props.milestones} onSelect={props.onDiffBase} />
                  </Show>
                </Show>
              </span>
            </div>
          );
        }}
      </For>
    </div>
  );
}

/** "changes since v22" (09A Supervisor review): a compact dropdown of milestones. */
function DiffSelect(props: { base: string | null; milestones: readonly string[]; onSelect: (label: string) => void }) {
  const [open, setOpen] = createSignal(false);
  let trigger!: HTMLButtonElement;
  return (
    <>
      <button
        ref={trigger}
        type="button"
        class={s.diff}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-label={t("export.changesSinceLabel", { base: props.base ?? t("export.milestoneDefault") })}
        onClick={() => setOpen((v) => !v)}
      >
        <span class={s.diffText}>
          {t("export.changesSincePhrase")} <span class={s.diffLabel}>{props.base ?? "…"}</span>
        </span>
        <ChevronUpDown size={10} />
      </button>
      <MenuPopover
        open={open()}
        onClose={() => setOpen(false)}
        anchor={trigger}
        placement="bottom-end"
        width={220}
        label={t("export.changesSince")}
        items={(props.milestones.length ? props.milestones : props.base ? [props.base] : []).map((label) => ({
          id: label,
          label,
          checked: label === props.base,
        }))}
        onSelect={(id) => {
          props.onSelect(id);
          setOpen(false);
        }}
      />
    </>
  );
}

/** 18 px radio (09A): 1 px ring, accent fill with a 6 px white dot that pops in. */
function PresetRadio(props: { checked: boolean }) {
  let dot!: HTMLSpanElement;
  onMount(() => setInstant(dot, { scale: props.checked ? 1 : 0 }));
  createEffect(on(() => props.checked, (c) => move(dot, { scale: c ? 1 : 0 }, "snappy"), { defer: true }));
  return (
    <span class={cx(s.radio, props.checked && s.radioOn)} aria-hidden="true">
      <span ref={dot} class={s.radioDot} />
    </span>
  );
}

// ── Last exports ─────────────────────────────────────────────────────────────

function LastExports(props: { records: readonly ExportRecordDto[] }) {
  const [all, setAll] = createSignal(false);
  const shown = () => (all() ? props.records : props.records.slice(0, RECENT));
  return (
    <section class={s.section} aria-labelledby="export-last">
      <div class={s.eyebrow} id="export-last">
        {t("export.lastExports")}
      </div>
      <div class={s.records}>
        <For each={shown()}>{(r) => <RecordRow record={r} />}</For>
      </div>
      <Show when={!all() && props.records.length > RECENT}>
        <Button variant="link" tone="muted" class={s.showAll} onClick={() => setAll(true)}>
          {tn("export.showAll", props.records.length)}
        </Button>
      </Show>
    </section>
  );
}

function RecordRow(props: { record: ExportRecordDto }) {
  const r = () => props.record;
  const fresh = () => freshRecordId() === r().id;
  return (
    <div class={cx(s.record, fresh() && s.fresh)} data-fresh={fresh() || undefined}>
      <span class={s.recordText}>
        <span class={s.recordName}>{r().file_name}</span>
        <span class={s.recordMeta}>{recordMeta(r())}</span>
      </span>
      <span class={s.recordVersion}>{r().version ?? ""}</span>
      <span class={s.recordDate}>
        <Show when={fresh()} fallback={shortDate(r().created_at, now())}>
          <span class={s.justNow}>
            <DrawnCheck size={13} />
            {t("export.justNow")}
          </span>
        </Show>
      </span>
      <span class={s.recordAction}>
        <Show when={r().exists} fallback={<span class={s.missing}>{t("export.movedOrDeleted")}</span>}>
          <button type="button" class={s.finder} onClick={() => reveal(r().path)}>
            {t("export.showInFinder")}
          </button>
        </Show>
      </span>
    </div>
  );
}
