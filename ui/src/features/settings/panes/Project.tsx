/**
 * Settings › This project › Project (Issue 13 §4, board 20I): kind, field of
 * study, due date, page limit, status, folder with Reveal and the link to
 * Document Settings. Every change is optimistic (`project_settings_update`)
 * and rolls back with an inline error. Kind changes only the label and length
 * hint, never the template or text.
 */
import { createEffect, createResource, createSignal, on, onCleanup, onMount, Show } from "solid-js";
import { Button, Popover, Select } from "~/components";
import { cx } from "~/components/lib/overlay";
import { ChevronRightSmall } from "~/design/icons";
import { inTauri } from "~/ipc/client";
import { DatePicker } from "~/features/frontmatter/DatePicker";
import { toLocalIsoDate } from "~/features/frontmatter/model";
import { revealProject } from "~/features/projects/actions";
import { KIND_LABEL } from "~/lib/format";
import { router } from "~/shell/router";
import { settings as settingsSlot } from "~/shell/slots";
import { useScreenReady } from "~/shell/screens";
import { now } from "~/shell/stores";
import { SRow, SSection } from "../SettingsSearch";
import { errorText } from "../store";
import {
  loadProjectSettings,
  onProjectsChanged,
  openProjectId,
  projectSettingsEntry,
  projectSettingsOf,
  projectSummaryFor,
  updateProjectSetting,
} from "../projectSettings";
import { tildify } from "./General";
import { t } from "~/i18n";
import s from "../SettingsPanel.module.css";
import p from "./Project.module.css";
import { CalendarIcon } from "../navIcons";

const FULL_MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

/** "2027-03-15" → "15 March 2027" (20I due field). */
export function fullDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  return `${Number(m[3])} ${FULL_MONTHS[Number(m[2]) - 1] ?? m[2]} ${m[1]}`;
}

/** Long native paths shorten in the middle: ~/Documents/…/adaptive-retrieval. */
export function shortenPath(path: string, max = 46): string {
  if (path.length <= max) return path;
  const parts = path.split("/").filter(Boolean);
  if (parts.length <= 2) return path;
  const lead = path.startsWith("/") ? `/${parts[0]}` : parts[0];
  const tail = parts.at(-1)!;
  return `${lead}/…/${tail}`;
}

async function homeDir(): Promise<string | undefined> {
  if (!inTauri) return undefined;
  const { homeDir } = await import("@tauri-apps/api/path");
  return homeDir().catch(() => undefined);
}

export function ProjectPane() {
  const id = () => openProjectId();
  const summary = () => projectSummaryFor(id());
  const entry = () => projectSettingsEntry(id());
  const data = () => projectSettingsOf(id());
  const readOnly = () => !!summary()?.read_only;
  const broken = () => !data() && !!entry()?.error;

  createEffect(on(id, (pid) => void loadProjectSettings(pid), { defer: false }));
  onMount(() =>
    onCleanup(
      onProjectsChanged(() => {
        const pid = id();
        if (pid) void loadProjectSettings(pid);
      }),
    ),
  );
  useScreenReady(() => !id() || readOnly() || broken() || (!!data() && !entry()?.loading));

  const [home] = createResource(homeDir);
  const [errors, setErrors] = createSignal<Record<string, string | null>>({});
  const setError = (key: string, msg: string | null) => setErrors((x) => ({ ...x, [key]: msg }));

  const [fieldDraft, setFieldDraft] = createSignal<string | null>(null);
  const [limitDraft, setLimitDraft] = createSignal<string | null>(null);
  const [dueOpen, setDueOpen] = createSignal(false);
  let dueTrigger!: HTMLButtonElement;

  createEffect(
    on(id, () => {
      setErrors({});
      setFieldDraft(null);
      setLimitDraft(null);
      setDueOpen(false);
    }),
  );

  const fail = (key: string, pid: string) => (e: Parameters<typeof errorText>[0]) => {
    if (openProjectId() === pid) setError(key, errorText(e));
  };
  const change = (key: string, change: Parameters<typeof updateProjectSetting>[1]) => {
    const pid = id();
    if (!pid) return Promise.resolve(null);
    setError(key, null);
    return updateProjectSetting(pid, change, fail(key, pid));
  };

  const commitField = () => {
    const d = data();
    const pid = id();
    if (!d || !pid) return;
    const draft = fieldDraft();
    if (draft === null) return;
    const next = draft.trim();
    setFieldDraft(null);
    if (next === (d.field ?? "")) return;
    setError("field", null);
    void updateProjectSetting(pid, { setting: "field", value: next || null }, (e) => {
      if (openProjectId() === pid) {
        setError("field", errorText(e));
        setFieldDraft(null);
      }
    });
  };

  const commitLimit = () => {
    const d = data();
    const pid = id();
    if (!d || !pid) return;
    const draft = limitDraft();
    if (draft === null) return;
    const v = draft.trim();
    setLimitDraft(null);
    if (v === String(d.page_limit ?? "")) return;
    if (v === "") {
      setError("limit", null);
      void updateProjectSetting(pid, { setting: "page_limit", value: null }, fail("limit", pid));
      return;
    }
    const n = Number(v);
    if (!/^\d+$/.test(v) || n < 1 || n > 9999) {
      setError("limit", t("shell.settings.project.pageLimitError"));
      return;
    }
    setError("limit", null);
    void updateProjectSetting(pid, { setting: "page_limit", value: n }, fail("limit", pid));
  };

  const setDue = (iso: string | null) => {
    setDueOpen(false);
    void change("due", { setting: "due", value: iso });
  };

  const openDocumentSettings = () => {
    const pid = id();
    if (!pid) return;
    settingsSlot.close();
    router.navigate({ kind: "project", projectId: pid, view: "frontmatter" });
  };

  const folderText = () => {
    const folder = data()?.folder ?? "";
    return shortenPath(tildify(folder, home()));
  };

  return (
    <Show when={id()} fallback={<div class={p.quietText}>{t("shell.settings.noProject")}</div>}>
      <Show
        when={!readOnly() && !broken()}
        fallback={
          <div class={p.quiet} role="status">
            <div class={p.quietTitle}>{t("shell.settings.project.settingsUnavailable")}</div>
            <div class={p.quietText}>
              {readOnly() ? t("shell.settings.project.readOnly") : t("shell.settings.project.broken")}
            </div>
          </div>
        }
      >
        <Show when={data()}>
          {(d) => (
            <>
              <SSection title={t("shell.settings.project.about")}>
                <SRow
                  title={t("shell.settings.project.kind")}
                  subtitle={t("shell.settings.project.kindHint")}
                  keywords="kind type thesis paper report expose label length hint"
                  error={errors().kind}
                  control={
                    <Select
                      class={s.select180}
                      label={t("shell.settings.project.kind")}
                      value={d().kind}
                      options={(Object.keys(KIND_LABEL) as Array<keyof typeof KIND_LABEL>).map((k) => ({
                        value: k,
                        label: KIND_LABEL[k],
                      }))}
                      onChange={(v) => void change("kind", { setting: "kind", value: v })}
                    />
                  }
                />
                <SRow
                  title={t("shell.settings.project.field")}
                  keywords="field of study subject discipline"
                  error={errors().field}
                  control={
                    <input
                      class={cx(s.field, p.field180)}
                      type="text"
                      aria-label={t("shell.settings.project.field")}
                      value={fieldDraft() ?? d().field ?? ""}
                      spellcheck={false}
                      autocomplete="off"
                      onInput={(e) => setFieldDraft(e.currentTarget.value)}
                      onBlur={commitField}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") e.currentTarget.blur();
                        else if (e.key === "Escape") {
                          e.stopPropagation();
                          setFieldDraft(null);
                          setError("field", null);
                        }
                      }}
                    />
                  }
                />
                <SRow
                  title={t("shell.settings.project.due")}
                  subtitle={d().due ? undefined : t("shell.settings.project.dueEmptyHint")}
                  keywords="due date deadline calendar submission"
                  error={errors().due}
                  control={
                    <Show
                      when={d().due}
                      fallback={
                        <div class={s.controls}>
                          <span class={s.muted}>{t("shell.settings.project.noDue")}</span>
                          <Button
                            ref={(el) => (dueTrigger = el)}
                            variant="secondary"
                            aria-haspopup="dialog"
                            aria-expanded={dueOpen()}
                            onClick={() => setDueOpen((v) => !v)}
                          >
                            {t("shell.settings.project.addDate")}
                          </Button>
                          <Popover
                            open={dueOpen()}
                            onClose={() => setDueOpen(false)}
                            anchor={dueTrigger}
                            placement="bottom-end"
                            offset={6}
                            width={276}
                            material="glass"
                            role="dialog"
                            label={t("shell.settings.project.due")}
                            autoFocus
                          >
                            <DueCalendar value={d().due} onPick={setDue} />
                          </Popover>
                        </div>
                      }
                    >
                      <Button
                        ref={(el) => (dueTrigger = el)}
                        variant="plain"
                        class={p.dateField}
                        aria-haspopup="dialog"
                        aria-expanded={dueOpen()}
                        aria-label={`${t("shell.settings.project.due")}: ${fullDate(d().due)}`}
                        onClick={() => setDueOpen((v) => !v)}
                      >
                        <span>{fullDate(d().due)}</span>
                        <span class={p.dateIcon}>
                          <CalendarIcon size={14} />
                        </span>
                      </Button>
                      <Popover
                        open={dueOpen()}
                        onClose={() => setDueOpen(false)}
                        anchor={dueTrigger}
                        placement="bottom-end"
                        offset={6}
                        width={276}
                        material="glass"
                        role="dialog"
                        label={t("shell.settings.project.due")}
                        autoFocus
                      >
                        <DueCalendar value={d().due} onPick={setDue} />
                      </Popover>
                    </Show>
                  }
                />
                <SRow
                  title={t("shell.settings.project.pageLimit")}
                  subtitle={t("shell.settings.project.pageLimitHint")}
                  keywords="page limit maximum pages length export"
                  error={errors().limit}
                  control={
                    <div class={s.controlsTight}>
                      <input
                        class={p.limitField}
                        type="text"
                        inputmode="numeric"
                        aria-label={t("shell.settings.project.pageLimit")}
                        value={limitDraft() ?? (d().page_limit == null ? "" : String(d().page_limit))}
                        spellcheck={false}
                        autocomplete="off"
                        onInput={(e) => setLimitDraft(e.currentTarget.value)}
                        onBlur={commitLimit}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") e.currentTarget.blur();
                          else if (e.key === "Escape") {
                            e.stopPropagation();
                            setLimitDraft(null);
                            setError("limit", null);
                          }
                        }}
                      />
                      <span class={p.unit}>{t("shell.settings.project.pages")}</span>
                    </div>
                  }
                />
                <SRow
                  title={t("shell.settings.project.status")}
                  keywords="status writing submitted archived progress"
                  error={errors().status}
                  control={
                    <Select
                      class={s.select180}
                      label={t("shell.settings.project.status")}
                      value={d().status}
                      options={[
                        { value: "writing", label: t("shell.settings.project.statusWriting") },
                        { value: "submitted", label: t("shell.settings.project.statusSubmitted") },
                        { value: "archived", label: t("shell.settings.project.statusArchived") },
                      ]}
                      onChange={(v) => void change("status", { setting: "status", value: v })}
                    />
                  }
                />
              </SSection>
              <SSection title={t("shell.settings.project.filesAndLook")}>
                <SRow
                  title={t("shell.settings.project.folder")}
                  subtitle={folderText()}
                  keywords="project folder directory path reveal finder explorer show in folder"
                  control={
                    <Button variant="link" onClick={() => revealProject(id()!)}>
                      {t("shell.settings.project.showInFolder")}
                    </Button>
                  }
                />
                <SRow
                  title={t("shell.settings.project.lookRow")}
                  subtitle={t("shell.settings.project.lookHint")}
                  keywords="document settings look parts citation style template title page typography"
                  control={
                    <Button variant="link" onClick={openDocumentSettings}>
                      <span class={p.linkArrow}>
                        {t("shell.settings.project.openDocumentSettings")}
                        <ChevronRightSmall size={10} />
                      </span>
                    </Button>
                  }
                />
              </SSection>
            </>
          )}
        </Show>
      </Show>
    </Show>
  );
}

/** The 20I-notes calendar: month grid + "No due date" and "Today". */
export function DueCalendar(props: { value: string | null; onPick: (iso: string | null) => void }) {
  const today = toLocalIsoDate(now());
  return (
    <div class={p.calWrap}>
      <DatePicker value={props.value ?? ""} today={today} onPick={(iso) => props.onPick(iso)} />
      <div class={p.calFooter}>
        <Button variant="link" onClick={() => props.onPick(null)}>
          {t("shell.settings.project.noDue")}
        </Button>
        <Button variant="link" onClick={() => props.onPick(today)}>
          {t("shell.settings.project.today")}
        </Button>
      </div>
    </div>
  );
}
