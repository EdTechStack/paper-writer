import { Channel } from "@tauri-apps/api/core";
import { createSignal, For, onCleanup, onMount, Show, untrack, type JSX } from "solid-js";
import { createStore } from "solid-js/store";
import {
  BigTitleField,
  Button,
  Eyebrow,
  Popover,
  ProgressBar,
  RadioGroup,
  SegmentedControl,
  Select,
  Sheet,
  Spinner,
  Toggle,
  toast,
  UnofficialPill,
  UNOFFICIAL_DISCLAIMER,
} from "~/components";
import { t } from "~/i18n";
import { ARIA_MOD } from "~/shell/keyboardMap";
import { KEY_LABELS } from "~/shell/shortcuts";
import {
  call,
  commands,
  inTauri,
  type EngineKind,
  type InstallProgress,
  type Language,
  type ProjectKind,
  type TemplateInfo,
  type UniversityMatch,
} from "~/ipc/client";
import { ClockSmall } from "~/design/icons";
import { KIND_LABEL } from "~/lib/format";
import { router } from "~/shell/router";
import { bootstrap, refetchProjects } from "~/shell/stores";
import { settingsDoc } from "~/features/settings/store";
import { openBackupProjectSheet } from "./backupProjectSheet";
import { importProjectFolder, pickFolder } from "./actions";
import { KIND_HINT, LANGUAGE_LABEL, longDate } from "./format";
import {
  createParams,
  defaultTemplate,
  formatSize,
  kindFromProfile,
  kindsFor,
  languageFromProfile,
  prettyPath,
  requiredComponents,
  slugify,
  templateKey,
  templatesForKind,
  validate,
  type FormErrors,
  type FormState,
} from "./newProjectForm";
import { takeNewProjectPrefill, type NewProjectPrefill } from "./newProjectRequest";
import s from "./NewProjectSheet.module.css";

/** Demo progress for the 00C-tex snapshot (never used outside a deep link). */
export type SeedInstall = { bytes: number; total: number };

/** Extra seed for deep links (00C shows a due date the profile doesn't have). */
export type SheetSeed = NewProjectPrefill & { due?: string; field?: string; install?: SeedInstall };

const [open, setOpen] = createSignal(false);
const [seed, setSeed] = createSignal<SheetSeed | null>(null);
/** ⌘↩ → the mounted body's Create. */
let confirm: (() => void) | undefined;

/** Open the sheet with the pending `openNewProject()` prefill (the `project.new` action). */
export function openNewProjectSheet(extra?: SheetSeed) {
  setSeed({ ...(takeNewProjectPrefill() ?? {}), ...(extra ?? {}) });
  setOpen(true);
}

export function newProjectSheetOpen() {
  return open();
}

let templatesCache: TemplateInfo[] | null = null;
/** Test hook: forget the cached gallery (fixtures swap the template list). */
export function resetTemplatesCacheForTests() {
  templatesCache = null;
}
async function loadTemplates(): Promise<TemplateInfo[]> {
  if (templatesCache) return templatesCache;
  const r = await call(commands.templatesList());
  if (r.ok) templatesCache = r.data;
  return r.ok ? r.data : [];
}

type Phase = { kind: "idle" } | { kind: "installing"; bytes: number; total: number } | { kind: "creating" };

/** 00C New Project sheet (always mounted via `registerOverlay`). */
export function NewProjectSheet() {
  return (
    <Sheet
      open={open()}
      onClose={() => setOpen(false)}
      onConfirm={() => confirm?.()}
      width={680}
      labelledBy="new-project-title"
      class={s.sheet}
    >
      <Show when={open()}>
        <SheetBody seed={seed()} close={() => setOpen(false)} />
      </Show>
    </Sheet>
  );
}

function SheetBody(props: { seed: SheetSeed | null; close: () => void }) {
  // The seed is read once: the body remounts every time the sheet opens.
  const seed = untrack(() => props.seed);
  const profile = () => bootstrap()?.profile ?? {};
  const settings = () => bootstrap()?.settings;
  const [templates, setTemplates] = createSignal<TemplateInfo[]>([]);
  const [match, setMatch] = createSignal<UniversityMatch | null>(null);
  const [errors, setErrors] = createSignal<FormErrors>({});
  const [serverError, setServerError] = createSignal<string | null>(null);
  const [phase, setPhase] = createSignal<Phase>({ kind: "idle" });
  const [backupOn, setBackupOn] = createSignal(
    (settingsDoc().general ?? settings()?.general)?.new_project_backup ?? true,
  );
  const [inline, setInline] = createSignal<(SeedInstall & { failed?: string; offline?: boolean }) | null>(
    seed?.install ?? null,
  );
  const [latexReady, setLatexReady] = createSignal(false);
  // Follow the kind with the default template until the user picks one themselves.
  const [picked, setPicked] = createSignal(!!seed?.templateId);
  let inlineStarted = false;
  let titleInput: HTMLInputElement | undefined;

  const [form, setForm] = createStore<FormState>({
    title: seed?.title ?? "",
    kind: seed?.kind ?? kindFromProfile(profile()),
    engine: seed?.engine ?? (settingsDoc().general ?? settings()?.general)?.new_project_engine ?? "typst",
    field: seed?.field ?? profile().field ?? "",
    due: seed?.due ?? "",
    language: languageFromProfile(profile().writing_language),
    templateKey: "",
    location: null,
    github: seed?.github ?? null,
  });

  const pickDefaultTemplate = (kind: ProjectKind, engine: EngineKind = form.engine) => {
    const t = defaultTemplate(templates(), kind, match(), engine);
    setForm("templateKey", t ? templateKey(t) : "");
  };

  /** 00C inline install: starts when LaTeX is picked and TeX is not available yet. */
  const ensureLatex = async (demo?: SeedInstall) => {
    if (demo) {
      setInline(demo);
      return;
    }
    if (inlineStarted) return;
    inlineStarted = true;
    try {
      const status = await call(commands.latexStatus());
      if (status.ok && (status.data.managed || status.data.use_system)) {
        setLatexReady(true);
        return;
      }
      const plan = await call(commands.componentsPlan(["tex"]));
      const item = plan.ok ? plan.data.items.find((i) => i.id === "tex") : undefined;
      if (item?.state.phase === "installed") {
        setLatexReady(true);
        return;
      }
      const total = item?.size ?? (status.ok ? (status.data.download_bytes ?? 0) : 0);
      if (total <= 0) {
        if (!plan.ok) setInline({ bytes: 0, total: 0, offline: true });
        return;
      }
      setInline({ bytes: 0, total });
      let channel: Channel<InstallProgress>;
      try {
        channel = new Channel<InstallProgress>();
      } catch {
        return; // No host channel: keep the row, create still works.
      }
      channel.onmessage = (m) => {
        if (m.id !== "tex") return;
        if (m.state.phase === "downloading") setInline({ bytes: m.state.bytes, total: m.state.total || total });
        else if (m.state.phase === "installed") {
          setLatexReady(true);
          setInline(null);
        } else if (m.state.phase === "failed") setInline({ bytes: 0, total, failed: m.state.reason });
      };
      const r = await call(commands.componentsInstall(["tex"], channel));
      if (!r.ok) setInline({ bytes: 0, total, failed: r.error.message });
    } catch {
      setInline({ bytes: 0, total: 0, offline: true });
    }
  };

  const retryLatex = () => {
    inlineStarted = false;
    setInline(null);
    void ensureLatex();
  };

  const setEngine = (engine: EngineKind) => {
    setForm("engine", engine);
    setPicked(false);
    pickDefaultTemplate(form.kind, engine);
    if (engine === "latex") void ensureLatex(seed?.install);
  };

  const installProgress = () => {
    const p = inline();
    if (!p || p.failed || p.offline || p.total <= 0) return null;
    return Math.min(1, Math.max(0, p.bytes / p.total));
  };
  const installAmount = () => {
    const p = inline();
    if (!p || p.total <= 0) return null;
    const mb = (bytes: number) => Math.round(bytes / (1 << 20));
    return `${mb(p.bytes)} of ${mb(p.total)} MB`;
  };

  onMount(async () => {
    const university = profile().university;
    const [list, m] = await Promise.all([
      loadTemplates(),
      university ? call(commands.templatesMatchUniversity(university)) : Promise.resolve(null),
    ]);
    setTemplates(list);
    setMatch(m && m.ok ? m.data : null);
    const pre = seed?.templateId
      ? list.find(
          (t) =>
            t.id === seed!.templateId &&
            t.engine === form.engine &&
            (seed!.templateVariant == null || t.variant === seed!.templateVariant),
        )
      : undefined;
    if (pre && pre.kinds.includes(form.kind)) setForm("templateKey", templateKey(pre));
    else pickDefaultTemplate(form.kind);
    if (form.engine === "latex") void ensureLatex(seed?.install);
  });

  const kinds = () => kindsFor(match());
  const template = () => templates().find((t) => templateKey(t) === form.templateKey);
  const templateOptions = () =>
    templatesForKind(templates(), form.kind, form.engine).map((t) => ({
      value: templateKey(t),
      label: t.short_name,
      subtitle: t.name,
      trailing: t.unofficial ? <UnofficialPill disclaimer={match()?.disclaimer} /> : undefined,
    }));
  const busy = () => phase().kind !== "idle";
  const github = () => bootstrap()?.github ?? null;
  const repoName = () => slugify(form.title);

  const setKind = (k: ProjectKind) => {
    setForm("kind", k);
    const t = template();
    if (!t || !t.kinds.includes(k) || !picked()) pickDefaultTemplate(k);
  };

  const create = async () => {
    if (busy()) return;
    const errs = validate(form, templates());
    setErrors(errs);
    setServerError(null);
    if (errs.title) return titleInput?.focus();
    if (errs.template) return;

    // LaTeX downloads in the inline row and never blocks Create; the template
    // still has to be ready before we can scaffold the project.
    const needs = requiredComponents(
      template(),
      bootstrap()?.components.typst_ready ?? true,
      form.engine,
      latexReady(),
    ).filter((id) => !(form.engine === "latex" && id === "tex"));
    let engineDeferred = false;
    if (needs.length > 0 && inTauri) {
      const plan = await call(commands.componentsPlan(needs));
      const failed = new Map<string, string>();
      if (!plan.ok) for (const id of needs) failed.set(id, plan.error.message);
      else if (plan.data.download_size > 0) {
        setPhase({ kind: "installing", bytes: 0, total: plan.data.download_size });
        const totals = new Map<string, { bytes: number; total: number }>();
        const channel = new Channel<InstallProgress>();
        channel.onmessage = (m) => {
          // Failures arrive as progress states, not as a command error.
          if (m.state.phase === "failed") failed.set(m.id, m.state.reason);
          if (m.state.phase === "downloading") totals.set(m.id, { bytes: m.state.bytes, total: m.state.total });
          let bytes = 0;
          for (const v of totals.values()) bytes += v.bytes;
          setPhase({ kind: "installing", bytes, total: plan.data.download_size });
        };
        const r = await call(commands.componentsInstall(needs, channel));
        if (!r.ok) for (const id of needs) if (!failed.has(id)) failed.set(id, r.error.message);
      }
      // The template's files are needed to scaffold; the compiler only to preview,
      // so a missing engine never blocks creating (it installs when back online).
      const templateFailure = [...failed].find(([id]) => id.startsWith("template:"));
      if (templateFailure) {
        setPhase({ kind: "idle" });
        setServerError(`Couldn’t download the template (${templateFailure[1]}).`);
        return;
      }
      engineDeferred = failed.size > 0;
    }

    setPhase({ kind: "creating" });
    const r = await call(commands.projectsCreate(createParams(form, templates())));
    if (!r.ok) {
      setPhase({ kind: "idle" });
      setServerError(r.error.message);
      return;
    }
    templatesCache = null; // `installed` may have changed
    props.close();
    if (engineDeferred)
      toast.show({
        title: "Project created",
        meta:
          form.engine === "latex"
            ? "LaTeX couldn’t be downloaded. The preview starts once you’re back online."
            : "The Typst compiler couldn’t be downloaded. The preview starts once you’re back online.",
        tone: "info",
      });
    await refetchProjects();
    router.navigate({ kind: "project", projectId: r.data.id, view: "manuscript" });
    // 00K: backup is set up right after the project opens; creating never waits for GitHub.
    if (backupOn() && github()) {
      openBackupProjectSheet({ projectId: r.data.id, title: form.title.trim(), repoName: repoName() });
    }
  };

  const createLabel = () => {
    const p = phase();
    if (p.kind === "installing") return `Installing template… ${formatSize(Math.max(0, p.total - p.bytes) || p.total)}`;
    if (p.kind === "creating") return "Creating…";
    return "Create";
  };

  const onImport = async () => {
    const r = await importProjectFolder();
    if (r.kind === "cancelled") return;
    if (r.kind === "adopt" || r.kind === "done") props.close();
    else setServerError(r.message);
  };

  const changeLocation = async () => {
    const path = await pickFolder("Choose where to save the project");
    if (path) setForm("location", path);
  };

  // ⌘↩ anywhere in the sheet (the Sheet's onConfirm) creates.
  // eslint-disable-next-line solid/reactivity -- event-style callback, reads state when invoked
  confirm = () => void create();
  onCleanup(() => (confirm = undefined));

  return (
    <div class={s.body}>
      <header class={s.header}>
        <Eyebrow variant="sheet" id="new-project-title" as="h2">
          {t("shell.newProject.eyebrow")}
        </Eyebrow>
        <button type="button" class={s.headerLink} onClick={() => void onImport()}>
          {t("shell.newProject.import")}
        </button>
      </header>

      <section class={s.titleSection}>
        <label class={s.prompt} for="new-project-title-input">
          {t("shell.newProject.titlePrompt")}
        </label>
        <BigTitleField
          id="new-project-title-input"
          value={form.title}
          onInput={(v) => {
            setForm("title", v);
            if (errors().title) setErrors((e) => ({ ...e, title: undefined }));
          }}
          inputRef={(el) => (titleInput = el)}
          placeholder={t("shell.newProject.titlePlaceholder")}
          data-autofocus
          aria-invalid={!!errors().title || undefined}
          aria-describedby={errors().title ? "new-project-title-error" : undefined}
        />
        <Show
          when={errors().title}
          fallback={
            <MetaTokens
              field={form.field}
              due={form.due}
              language={form.language}
              onField={(v) => setForm("field", v)}
              onDue={(v) => setForm("due", v)}
              onLanguage={(v) => setForm("language", v)}
            />
          }
        >
          <div id="new-project-title-error" class={s.error} role="alert">
            {errors().title}
          </div>
        </Show>
      </section>

      <section class={s.section}>
        <div class={s.prompt} id="new-project-kind">
          {t("shell.newProject.kindPrompt")}
        </div>
        <div class={s.kinds} role="radiogroup" aria-labelledby="new-project-kind" onKeyDown={(e) => kindKeys(e, kinds(), form.kind, setKind)}>
          <For each={kinds()}>
            {(k) => (
              <button
                type="button"
                role="radio"
                aria-checked={form.kind === k}
                tabIndex={form.kind === k ? 0 : -1}
                class={s.kind}
                classList={{ [s.kindSelected!]: form.kind === k }}
                data-kind={k}
                onClick={() => setKind(k)}
              >
                <Show when={form.kind === k}>
                  <span class={s.kindDot} aria-hidden="true" />
                </Show>
                <span class={s.kindLabel} data-text={KIND_LABEL[k]}>
                  {KIND_LABEL[k]}
                </span>
              </button>
            )}
          </For>
        </div>
        <div class={s.hint}>{KIND_HINT[form.kind]}</div>
      </section>

      <section class={s.writeIn}>
        <div class={s.writeInHead}>
          <div class={s.prompt}>{t("shell.newProject.writeIn")}</div>
          <div class={s.note}>{t("shell.newProject.setOnce")}</div>
        </div>
        <RadioGroup
          label={t("shell.newProject.writeIn")}
          variant="row"
          value={form.engine}
          onChange={setEngine}
          options={[
            {
              value: "typst",
              title: "Typst",
              badge: <span class={s.recommended}>{t("shell.newProject.recommended")}</span>,
              description: "Instant live preview, readable syntax, friendly error messages.",
            },
            {
              value: "latex",
              title: "LaTeX",
              description: "The long-time standard. For university templates and Overleaf habits.",
              extra: (
                <Show when={inline()}>
                  {(p) => (
                    <div class={s.inlineInstall} classList={{ [s.inlineFailed!]: !!p().failed }}>
                      <Show
                        when={!p().failed && !p().offline}
                        fallback={
                          <span class={s.inlineIcon} aria-hidden="true">
                            <Show when={p().offline}>
                              <ClockSmall size={16} color="var(--c-text-4)" />
                            </Show>
                          </span>
                        }
                      >
                        <Spinner size={14} label={t("shell.newProject.installingLatex")} />
                      </Show>
                      <div class={s.inlineBody}>
                        <Show
                          when={!p().failed && !p().offline}
                          fallback={
                            <div class={s.inlineText}>
                              {p().offline ? (
                                t("shell.newProject.latexOffline")
                              ) : (
                                <>
                                  {t("shell.newProject.latexFailed")}{" "}
                                  <button type="button" class={s.inlineRetry} onClick={retryLatex}>
                                    {t("shell.newProject.latexRetry")}
                                  </button>
                                </>
                              )}
                            </div>
                          }
                        >
                          <div class={s.inlineText}>
                            {t("shell.newProject.latexDownloading")}{" "}
                            <span class={s.inlineMuted}>{t("shell.newProject.latexCanCreate")}</span>
                            <Show when={installAmount()}>
                              <span class={s.inlineAmount}>{installAmount()}</span>
                            </Show>
                          </div>
                          <Show when={installProgress() !== null}>
                            <ProgressBar
                              value={installProgress()!}
                              height={4}
                              track="row"
                              class={s.inlineBar}
                              label={t("shell.newProject.latexDownload")}
                            />
                          </Show>
                        </Show>
                      </div>
                    </div>
                  )}
                </Show>
              ),
            },
          ]}
        />
      </section>

      <section class={s.templateRow}>
        <div class={s.templateHead}>
          <div class={s.prompt} id="new-project-template">
            {t("shell.newProject.template")}
          </div>
          <Show when={templateOptions().length > 0} fallback={<span class={s.note}>{t("shell.newProject.loading")}</span>}>
            <Select
              label={t("shell.newProject.template")}
              variant="inline"
              value={form.templateKey}
              options={templateOptions()}
              onChange={(v) => {
                setPicked(true);
                setForm("templateKey", v);
              }}
              adornment={template()?.unofficial ? <UnofficialPill disclaimer={match()?.disclaimer} /> : undefined}
              menuWidth={300}
            />
          </Show>
        </div>
        <Show when={template()?.unofficial}>
          <div class={s.disclaimer}>{match()?.disclaimer ?? UNOFFICIAL_DISCLAIMER}</div>
        </Show>
        <Show when={errors().template}>
          <div class={s.error} role="alert">
            {errors().template}
          </div>
        </Show>
      </section>

      <Show when={github()}>
        {(gh) => (
          <div class={s.backupRow}>
            <div class={s.backupText}>
              <div class={s.backupTitle}>
                {t("shell.newProject.backupPrefix")}{" "}
                <span class={s.backupRepo}>{t("shell.newProject.backupRepo", { owner: gh().login, name: repoName() })}</span>
              </div>
              <div class={s.backupSub}>{t("shell.newProject.backupSub")}</div>
            </div>
            <Toggle
              size="sm"
              label={t("shell.newProject.backupLabel")}
              checked={backupOn()}
              onChange={(on) => setBackupOn(on)}
            />
          </div>
        )}
      </Show>

      <footer class={s.footer}>
        <div class={s.footNote}>
          <Show
            when={serverError()}
            fallback={
              <>
                {t("shell.newProject.savedTo")}{" "}
                <button type="button" class={s.pathLink} onClick={() => void changeLocation()} title={t("shell.newProject.changeLocation")}>
                  {prettyPath(form.location ?? settings()?.general?.default_project_location)}
                </button>{" "}
                {t("shell.newProject.historyOn")}
              </>
            }
          >
            <span class={s.serverError} role="alert">
              {serverError()}{" "}
              <button type="button" class={s.retry} onClick={() => void create()}>
                {t("shell.newProject.retry")}
              </button>
            </span>
          </Show>
        </div>
        <Button variant="secondary" size={30} onClick={props.close} disabled={phase().kind === "creating"}>
          {t("shell.newProject.cancel")}
        </Button>
        <Button size={30} loading={busy()} onClick={() => void create()} aria-keyshortcuts={`${ARIA_MOD}+Enter`} title={t("shell.newProject.createTitle", { create: KEY_LABELS.modEnter })}>
          {createLabel()}
        </Button>
      </footer>
    </div>
  );
}

function kindKeys(e: KeyboardEvent, kinds: ProjectKind[], current: ProjectKind, set: (k: ProjectKind) => void) {
  const i = kinds.indexOf(current);
  let next: ProjectKind | undefined;
  if (e.key === "ArrowRight" || e.key === "ArrowDown") next = kinds[(i + 1) % kinds.length];
  else if (e.key === "ArrowLeft" || e.key === "ArrowUp") next = kinds[(i - 1 + kinds.length) % kinds.length];
  if (!next) return;
  e.preventDefault();
  set(next);
  (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-kind="${next}"]`)?.focus();
}

// ── Inline-editable meta tokens: "Computer Science · Due 14 Feb 2027 · English" ──

type TokenId = "field" | "due" | "language";

function MetaTokens(props: {
  field: string;
  due: string;
  language: Language;
  onField: (v: string) => void;
  onDue: (v: string) => void;
  onLanguage: (v: Language) => void;
}) {
  const [editing, setEditing] = createSignal<TokenId | null>(null);
  const anchors: Partial<Record<TokenId, HTMLButtonElement>> = {};
  const token = (id: TokenId, text: JSX.Element, label: string) => (
    <button
      ref={(el) => (anchors[id] = el)}
      type="button"
      class={s.token}
      classList={{ [s.tokenActive!]: editing() === id }}
      aria-label={label}
      aria-haspopup="dialog"
      aria-expanded={editing() === id}
      onClick={() => setEditing((cur) => (cur === id ? null : id))}
    >
      {text}
    </button>
  );
  return (
    <div class={s.meta}>
      {token("field", props.field || "Add field of study", "Field of study")}
      <span class={s.dot}>·</span>
      {token("due", props.due ? `Due ${longDate(props.due)}` : "Add due date", "Due date")}
      <span class={s.dot}>·</span>
      {token("language", LANGUAGE_LABEL[props.language], "Language")}

      <Popover
        open={editing() === "field"}
        onClose={() => setEditing(null)}
        anchor={anchors.field}
        placement="bottom-start"
        material="glass"
        width={260}
        label={t("shell.newProject.field")}
      >
        <form
          class={s.tokenPop}
          onSubmit={(e) => {
            e.preventDefault();
            setEditing(null);
          }}
        >
          <label class={s.popLabel} for="np-field">
            {t("shell.newProject.field")}
          </label>
          <input
            id="np-field"
            class={s.popInput}
            value={props.field}
            placeholder={t("shell.newProject.fieldPlaceholder")}
            onInput={(e) => props.onField(e.currentTarget.value)}
            data-autofocus
          />
        </form>
      </Popover>

      <Popover
        open={editing() === "due"}
        onClose={() => setEditing(null)}
        anchor={anchors.due}
        placement="bottom-start"
        material="glass"
        width={240}
        label={t("shell.newProject.due")}
      >
        <div class={s.tokenPop}>
          <label class={s.popLabel} for="np-due">
            {t("shell.newProject.due")}
          </label>
          <input
            id="np-due"
            type="date"
            class={s.popInput}
            value={props.due}
            onInput={(e) => props.onDue(e.currentTarget.value)}
            data-autofocus
          />
          <Show when={props.due}>
            <button type="button" class={s.popClear} onClick={() => (props.onDue(""), setEditing(null))}>
              {t("shell.newProject.noDue")}
            </button>
          </Show>
        </div>
      </Popover>

      <Popover
        open={editing() === "language"}
        onClose={() => setEditing(null)}
        anchor={anchors.language}
        placement="bottom-start"
        material="glass"
        label={t("shell.newProject.language")}
      >
        <div class={s.tokenPop}>
          <div class={s.popLabel}>{t("shell.newProject.language")}</div>
          <SegmentedControl
            label={t("shell.newProject.language")}
            variant="settings"
            value={props.language}
            options={[
              { value: "en", label: "English" },
              { value: "de", label: "German" },
              { value: "en+de", label: "Both" },
            ]}
            onChange={(v) => props.onLanguage(v)}
          />
        </div>
      </Popover>
    </div>
  );
}
