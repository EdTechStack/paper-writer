/**
 * 05A History: toolbar (title + "24 milestones · backed up …" + Writing | Notes |
 * Papers + "Save Milestone…"), the area content that looks like its home screen
 * and the slim right timeline (05A/05F/05G/05H). 05B/05J/05L live in
 * RestoreSheet; 05C in SaveVersion.
 */
import { createEffect, createSignal, Match, on, Show, Switch } from "solid-js";
import { Button, EmptyState, SegmentedControl } from "~/components";
import { toast } from "~/components/Toast";
import { Clock, MilestoneFlag } from "~/design/icons";
import { t } from "~/i18n";
import { SHORTCUTS } from "~/shell/shortcuts";
import { call, commands, type HistoryEntry } from "~/ipc/client";
import { settings } from "~/shell/slots";
import type { Route } from "~/shell/router";
import { useScreenReady } from "~/shell/screens";
import { now } from "~/shell/stores";
import { useToolbar } from "~/shell/toolbarStore";
import { openRestore, openSaveVersion } from "./dialogs";
import { FILTERS, backupAction, defaultBase, historySubtitle } from "./model";
import { NotesHistory } from "./NotesHistory";
import { PapersHistory } from "./PapersHistory";
import { RestoreSheet } from "./RestoreSheet";
import {
  backupOf,
  historyState,
  invalidate,
  listOf,
  loadBadge,
  loadBackup,
  loadHistory,
  loadMore,
  moveSelection,
  selectEntry,
  setArea,
  setBase,
  setBaseEntry,
  toggleRun,
  writingModeOf,
} from "./store";
import { Timeline } from "./Timeline";
import { WritingCompare } from "./WritingCompare";
import s from "./HistoryView.module.css";

const startText = () => {
  const save = SHORTCUTS["version.save"];
  return save ? t("history.start.text", { save }) : t("history.start.textPlain");
};

export function HistoryView(props: { route: Route }) {
  const projectId = () => (props.route.kind === "project" ? props.route.projectId : "");
  const [settled, setSettled] = createSignal(false);
  let saveButton: HTMLButtonElement | undefined;

  createEffect(
    on(
      projectId,
      (id) => {
        if (!id) return;
        void loadHistory(id);
        void loadBadge(id);
        void loadBackup(id);
      },
      { defer: false },
    ),
  );

  const state = () => historyState(projectId());
  const list = () => listOf(projectId());
  const area = () => state()?.area ?? "writing";
  const entries = () => list()?.entries ?? [];
  const target = () => state()?.selected ?? null;
  const cmp = () => {
    const p = state();
    if (!p?.selected) return null;
    const t = entries().find((e) => e.id === p.selected);
    if (!t) return null;
    const base = p.baseEntry ?? (p.base ? (entries().find((e) => e.id === p.base) ?? null) : defaultBase(entries(), t.id));
    return { base, target: t };
  };

  useToolbar(() => {
    const backup = backupOf(projectId());
    const action = backupAction(backup);
    return {
      title: t("history.title"),
      // Text types out in the shell toolbar once the list is known; the
      // Retry / Set up link follows as is.
      subtitle: list() ? historySubtitle(list()!.versions ?? null, backup, now()) : undefined,
      subtitleAfter: (
        <Show when={list() && action}>
          <span class={s.subAfter}>
            <span class={s.subDot}>·</span>
            <button type="button" class={s.subLink} onClick={() => (action === "retry" ? void retryBackup() : settings.open("project-backup"))}>
              {action === "retry" ? t("history.retry") : t("history.setUp")}
            </button>
          </span>
        </Show>
      ),
      trailing: (
        <div class={s.toolbar}>
          <SegmentedControl
            label={t("history.areaLabel")}
            variant="toolbar"
            value={area()}
            onChange={(f) => {
              setSettled(false);
              setArea(projectId(), f);
            }}
            options={FILTERS}
          />
          <Button
            size={30}
            class={s.save}
            icon={<MilestoneFlag size={13} />}
            ref={(el: HTMLButtonElement) => (saveButton = el)}
            onClick={() => openSaveVersion({ projectId: projectId(), anchor: saveButton })}
          >
            {t("history.saveMilestone")}
          </Button>
        </div>
      ),
    };
  });

  useScreenReady(() => (!!list()?.loaded && (!cmp() || settled())) || !!state()?.skeleton);

  const retryBackup = async () => {
    const r = await call(commands.backupNow(projectId()));
    if (!r.ok) toast.show({ title: t("history.backupFailedTitle"), meta: r.error.message, tone: "error" });
    else void loadBackup(projectId());
  };

  const pickBase = (entry: HistoryEntry) => {
    setSettled(false);
    if (entry.id === "now") setBaseEntry(projectId(), entry);
    else setBase(projectId(), entry.id);
  };

  const restore = (entry: HistoryEntry, files: string[] | null) =>
    openRestore({ projectId: projectId(), entry, files, area: area() });

  const openPdf = async (entry: HistoryEntry) => {
    const m = entry.milestone;
    if (!m) return;
    if (m.export_file && m.export_path) {
      const r = await call(commands.filesOpenDefault(projectId(), m.export_path));
      if (!r.ok) toast.show({ title: t("history.pdf.openFailed"), meta: r.error.message, tone: "error" });
      return;
    }
    const version = entry.label?.startsWith("v") ? Number(entry.label.slice(1).split(".")[0]) : NaN;
    if (!Number.isFinite(version)) {
      toast.show({
        title: t("history.pdf.goneTitle"),
        meta: t("history.pdf.goneMeta", { label: entry.label ?? "This milestone" }),
        tone: "info",
      });
      return;
    }
    const label = entry.label ?? `v${version}`;
    const id = toast.show({
      title: t("history.pdf.reexporting", { label }),
      meta: t("history.pdf.reexportingMeta"),
      tone: "info",
      duration: null,
    });
    const r = await call(commands.exportReexportVersion(projectId(), version));
    if (!r.ok) {
      toast.update(id, { title: t("history.pdf.reexportFailed", { label }), meta: r.error.message, tone: "error", duration: null });
      return;
    }
    toast.dismiss(id);
    invalidate(projectId());
    const opened = await call(commands.exportOpen(r.data.path));
    if (!opened.ok) toast.show({ title: t("history.pdf.openFailed"), meta: opened.error.message, tone: "error" });
  };

  return (
    <div class={s.page}>
      <div class={s.content}>
        <Show
          when={list()?.error == null || entries().length}
          fallback={
            <EmptyState
              class={s.empty}
              title={t("history.unavailable")}
              message={list()?.error ?? ""}
              action={
                <Button variant="secondary" onClick={() => invalidate(projectId())}>
                  {t("history.tryAgain")}
                </Button>
              }
            />
          }
        >
          <Show
            when={cmp()}
            fallback={
              <div class={s.start}>
                <Show
                  when={list()?.loaded}
                  fallback={<div class={s.blank} />}
                >
                  <span class={s.startIcon}>
                    <Clock />
                  </span>
                  <h2 class={s.startTitle}>{t("history.start.title")}</h2>
                  <p class={s.startText}>{startText()}</p>
                </Show>
              </div>
            }
          >
            {(c) => (
              <Show
                when={c().base}
                fallback={
                  <div class={s.start}>
                    <span class={s.startIcon}>
                      <Clock />
                    </span>
                    <h2 class={s.startTitle}>{t("history.start.title")}</h2>
                    <p class={s.startText}>{startText()}</p>
                  </div>
                }
              >
                {(base) => (
                  <Switch>
                    <Match when={area() === "notes"}>
                      <NotesHistory
                        projectId={projectId()}
                        entries={entries()}
                        base={base()}
                        target={c().target}
                        now={now()}
                        onPickBase={pickBase}
                        onRestore={restore}
                        onSettled={setSettled}
                      />
                    </Match>
                    <Match when={area() === "papers"}>
                      <PapersHistory
                        projectId={projectId()}
                        entries={entries()}
                        base={base()}
                        target={c().target}
                        now={now()}
                        onPickBase={pickBase}
                        onRestore={restore}
                        onSettled={setSettled}
                      />
                    </Match>
                    <Match when={true}>
                      <WritingCompare
                        projectId={projectId()}
                        entries={entries()}
                        base={base()}
                        target={c().target}
                        now={now()}
                        onPickBase={pickBase}
                        onRestore={restore}
                        onSettled={setSettled}
                        initialMode={writingModeOf(projectId())}
                      />
                    </Match>
                  </Switch>
                )}
              </Show>
            )}
          </Show>
        </Show>
      </div>

      <Timeline
        entries={entries()}
        selected={target()}
        expanded={state()?.expanded ?? []}
        hasMore={!!list()?.next}
        loading={!!list()?.loading}
        onSelect={(id, meta) => {
          setSettled(false);
          selectEntry(projectId(), id, { meta });
        }}
        onMove={(delta, visible) => {
          setSettled(false);
          moveSelection(projectId(), delta, visible);
        }}
        onToggleRun={(key) => toggleRun(projectId(), key)}
        onLoadMore={() => void loadMore(projectId())}
        onOpenPdf={(e) => void openPdf(e)}
      />
      <RestoreSheet />
    </div>
  );
}
