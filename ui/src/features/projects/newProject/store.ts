/**
 * New Project answer store (Issue 11 §8): one bag of answers for the whole
 * route, alive from the first open until the app quits. Defaults come from the
 * profile, the default-engine command, Settings and the pending prefill.
 */
import { createSignal } from "solid-js";
import { call, commands, type EngineKind, type FontsList, type ProjectKind, type TemplateInfo } from "~/ipc/client";
import { toast } from "~/components";
import { t } from "~/i18n";
import { router } from "~/shell/router";
import { bootstrap, refetchProjects } from "~/shell/stores";
import { openBackupProjectSheet } from "../backupProjectSheet";
import { slugify } from "../newProjectForm";
import { takeNewProjectPrefill, type NewProjectPrefill } from "../newProjectRequest";
import { installOf, retryDeadInstalls } from "./installs";
import {
  answerChips,
  applyPrefill,
  capsFor,
  changeBodyFont,
  changeBodySize,
  changeCitationStyle,
  changeEngine,
  changeKind,
  changeOwnStyle,
  changeTemplate,
  clearChangedForStep,
  createParams,
  defaultAnswers,
  defaultStyleId,
  keyOf,
  nextStep,
  prevStep,
  refit,
  templateError,
  titleError,
  setAbstractGerman,
  setBackup,
  setDue,
  setField,
  setLanguage,
  setLocation,
  setPageLimit,
  setTitle,
  togglePart,
  visibleSteps,
  templateOf,
  type AnswerChip,
  type Answers,
  type AnswersState,
  type Changed,
  type FlowContext,
  type OwnStyleAnswer,
  type PartKey,
  type StepId,
  type TemplateCaps,
} from "./model";
import type { LanguageCode } from "./model";

const [ctx, setCtx] = createSignal<FlowContext | null>(null);
const [state, setState] = createSignal<AnswersState | null>(null);
const [step, setStep] = createSignal<StepId>("kind");
/** Where a prefill came from ("Templates", "Onboarding"); shows the step 2 subtitle. */
const [source, setSource] = createSignal<string | null>(null);
/** Narrow window (<= 1180 px): the board 18L-narrow layout; a deep link can simulate it. */
const [narrowScreen, setNarrowScreen] = createSignal(false);
const [narrowMedia, setNarrowMedia] = createSignal(false);
export const flowNarrow = () => narrowScreen() || narrowMedia();
/** Deep link 18M-fonts opens the font list once on mount. */
const [fontPopoverOpen, setFontPopoverOpen] = createSignal(false);
export const flowFontPopoverOpen = fontPopoverOpen;
export function setFlowFontPopoverForScreen(on: boolean): void {
  setFontPopoverOpen(on);
}
export function setFlowNarrowForScreen(on: boolean): void {
  setNarrowScreen(on);
}
export function setFlowNarrowMedia(on: boolean): void {
  setNarrowMedia(on);
}
/** Title error shown under the working-title field (after a Create attempt). */
const [titleErrorMsg, setTitleError] = createSignal<string | null>(null);
/** Create failure shown in the step it belongs to. */
const [serverError, setServerError] = createSignal<string | null>(null);
const [creating, setCreating] = createSignal(false);
let loadPromise: Promise<FlowContext | null> | null = null;

export const flowCtx = ctx;
export const flowState = state;
export const flowStep = step;
export const flowSource = source;
export const flowTitleError = titleErrorMsg;
export const flowServerError = serverError;
export const flowCreating = creating;
export const flowReady = () => !!ctx() && !!state();

export const flowAnswers = (): Answers | null => state()?.answers ?? null;
export const flowChanged = (): Changed => state()?.changed ?? {};

export const flowCaps = (): TemplateCaps | undefined => {
  const s = state();
  const c = ctx();
  return s && c ? capsOfSafe(s.answers, c) : undefined;
};

function capsOfSafe(answers: Answers, c: FlowContext): TemplateCaps | undefined {
  const tpl = templateOf(answers, c);
  return tpl ? c.caps[keyOf(tpl)] : undefined;
}

export const flowTemplate = (): TemplateInfo | undefined => {
  const s = state();
  const c = ctx();
  return s && c ? templateOf(s.answers, c) : undefined;
};

async function loadContext(): Promise<FlowContext | null> {
  const b = bootstrap();
  const profile = b?.profile ?? {};
  const [listRes, matchRes, stylesRes, kindsRes] = await Promise.all([
    call(commands.templatesList()),
    profile.university ? call(commands.templatesMatchUniversity(profile.university)) : Promise.resolve(null),
    call(commands.citationsStyles()),
    call(commands.newProjectKinds()),
  ]);
  const templates = (listRes.ok ? listRes.data : []).filter((tpl) => !tpl.coming_soon);
  const fontRes = await Promise.all(
    templates.map((tpl) => call(commands.fontsList(null, tpl.id, tpl.variant))),
  );
  const caps: Record<string, TemplateCaps> = {};
  templates.forEach((tpl, i) => {
    const r = fontRes[i];
    caps[keyOf(tpl)] = capsFor(tpl, r && r.ok ? (r.data as FontsList) : null);
  });
  return {
    templates,
    kinds: kindsRes.ok ? kindsRes.data : [],
    match: matchRes && matchRes.ok ? matchRes.data : null,
    caps,
    styles: stylesRes.ok ? stylesRes.data : [],
    defaultStyleSetting: b?.settings?.citations?.default_style ?? null,
    defaultLocation: b?.default_folder ?? "~/Thesis",
    profile,
  };
}

/** `force` reloads templates, fonts, styles, profile, Settings and the default folder. */
async function context(force = false): Promise<FlowContext | null> {
  const cur = ctx();
  if (cur && !force) return cur;
  if (force || !loadPromise) {
    loadPromise = loadContext().then((c) => {
      if (c) setCtx(c);
      return c;
    });
  }
  return loadPromise;
}

/** Refresh the context without losing answers, then refit and retry dead downloads. */
export async function refreshContext(): Promise<FlowContext | null> {
  const before = ctx();
  const c = await context(true);
  if (!c) return null;
  const cur = state();
  if (cur) {
    const answers = { ...cur.answers };
    // An untouched field follows the refreshed profile; a typed one stays.
    const oldField = before?.profile.field ?? "";
    if (oldField && answers.field === oldField && c.profile.field && c.profile.field !== oldField) {
      answers.field = c.profile.field;
    }
    setState(refit({ answers, changed: { ...cur.changed } }, c));
  }
  retryDeadInstalls();
  return c;
}

async function defaultEngine(prefill?: NewProjectPrefill | null): Promise<EngineKind> {
  if (prefill?.engine) return prefill.engine;
  if (prefill?.templateId) {
    const c = ctx();
    const tpl = c?.templates.find((x) => x.id === prefill.templateId);
    if (tpl) return tpl.engine;
  }
  const r = await call(commands.newProjectDefaultEngine());
  return r.ok ? r.data : "typst";
}

/**
 * Every opening refreshes the context; answers stay (no flash) and are refit.
 * First open loads defaults; later opens continue where the answers were left.
 */
export async function ensureNewProject(): Promise<void> {
  const c = await refreshContext();
  if (!c) return;
  if (state()) return;
  const engine = await defaultEngine(null);
  if (state()) return;
  setState({ answers: defaultAnswers(c, engine, null), changed: {} });
  setStep("kind");
}

/** Consume `openNewProject(prefill)` after navigating to the route. */
export async function enterNewProject(): Promise<void> {
  const prefill = takeNewProjectPrefill();
  const c = await refreshContext();
  if (!c) return;
  if (!prefill) {
    if (!state()) {
      const engine = await defaultEngine(null);
      if (state()) return;
      setState({ answers: defaultAnswers(c, engine, null), changed: {} });
      setStep("kind");
      setSource(null);
    }
    return;
  }
  let engine = await defaultEngine(prefill);
  let effective = prefill;
  if (!prefill.engine && prefill.templateId) {
    const tpl = c.templates.find((x) => x.id === prefill.templateId);
    if (tpl) {
      engine = tpl.engine;
      effective = { ...prefill, engine };
    }
  }
  const cur = state();
  const base: AnswersState = cur ?? { answers: defaultAnswers(c, engine, null), changed: {} };
  const next = applyPrefill(base, effective, c, engine);
  setState(next);
  setStep("about");
  setSource(prefill.source ?? null);
}

function update(fn: (s: AnswersState, c: FlowContext) => AnswersState) {
  const c = ctx();
  const cur = state();
  if (!c || !cur) return;
  setState(fn(cur, c));
}

export function setFlowTitle(title: string) {
  if (titleErrorMsg()) setTitleError(null);
  if (serverError()) setServerError(null);
  update((s) => setTitle(s, title));
}
export function setFlowTitleError(message: string | null) {
  setTitleError(message);
}
export function setFlowServerError(message: string | null) {
  setServerError(message);
}
export function setFlowField(field: string) {
  update((s) => setField(s, field));
}
export function setFlowDue(due: string) {
  update((s) => setDue(s, due));
}
export function setFlowPageLimit(value: number | null) {
  update((s) => setPageLimit(s, value));
}
export function setFlowLanguage(language: LanguageCode) {
  update((s, c) => setLanguage(s, language, c));
}
export function setFlowAbstractGerman(on: boolean) {
  update((s, c) => setAbstractGerman(s, on, c));
}
export function setFlowKind(kind: ProjectKind) {
  update((s, c) => changeKind(s, kind, c));
}
export function setFlowEngine(engine: EngineKind) {
  update((s, c) => changeEngine(s, engine, c));
}
export function setFlowTemplate(tpl: TemplateInfo) {
  update((s, c) => changeTemplate(s, tpl, c));
}
export function setFlowBodyFont(value: string | null) {
  update((s, c) => changeBodyFont(s, value, c));
}
export function setFlowBodySize(value: number | null) {
  update((s, c) => changeBodySize(s, value, c));
}
export function setFlowPart(key: PartKey, on: boolean) {
  update((s, c) => togglePart(s, key, on, c));
}
export function setFlowCitationStyle(value: string | null) {
  update((s, c) => changeCitationStyle(s, value, c));
}
/** Own .csl file answer (Typst only); nothing is written before Create. */
export function setFlowOwnStyle(file: OwnStyleAnswer | null) {
  update((s, c) => changeOwnStyle(s, file, c));
}
export function setFlowLocation(location: string | null) {
  update((s) => setLocation(s, location));
}
export function setFlowBackup(backup: boolean) {
  update((s) => setBackup(s, backup));
}

export function goToFlowStep(id: StepId): boolean {
  const c = ctx();
  const cur = state();
  if (!c || !cur) return false;
  if (!visibleSteps(cur.answers, c).includes(id)) return false;
  setState(clearChangedForStep(cur, id));
  setStep(id);
  return true;
}

export function flowNext(): boolean {
  const c = ctx();
  const cur = state();
  if (!c || !cur) return false;
  const next = nextStep(step(), cur.answers, c);
  if (!next) return false;
  return goToFlowStep(next);
}

export function flowBack(): boolean {
  const c = ctx();
  const cur = state();
  if (!c || !cur) return false;
  const prev = prevStep(step(), cur.answers, c);
  if (!prev) return false;
  return goToFlowStep(prev);
}

export function flowSteps(): StepId[] {
  const c = ctx();
  const cur = state();
  return c && cur ? visibleSteps(cur.answers, c) : ["kind"];
}

export function flowDots(): { count: number; index: number } {
  const list = flowSteps();
  return { count: list.length, index: Math.max(0, list.indexOf(step())) };
}

export function flowChips(): AnswerChip[] {
  const c = ctx();
  const cur = state();
  return c && cur ? answerChips(cur, c) : [];
}

export function flowDefaultStyleId(): string | null {
  const c = ctx();
  const cur = state();
  return c && cur ? defaultStyleId(flowCaps(), c, cur.answers.engine) : null;
}

/** Jump from an answer chip to its step. */
export function flowGoToAnswer(key: string): boolean {
  const steps = flowSteps();
  if (key === "cite" && !steps.includes("cite")) return goToFlowStep("template");
  if (steps.includes(key as StepId)) return goToFlowStep(key as StepId);
  return false;
}

/** Deep links and tests: seed answers directly and open a step. */
export function seedNewProject(opts: {
  ctx?: FlowContext;
  answers?: Partial<Answers>;
  changed?: Changed;
  step?: StepId;
  source?: string | null;
}): void {
  const c = opts.ctx ?? ctx();
  if (!c) return;
  if (opts.ctx) setCtx(opts.ctx);
  const base = state() ?? { answers: defaultAnswers(c, "typst", null), changed: {} };
  const answers: Answers = { ...base.answers, ...(opts.answers ?? {}) };
  setState(refit({ answers, changed: { ...base.changed, ...(opts.changed ?? {}) } }, c));
  if (opts.step) setStep(opts.step);
  if (opts.source !== undefined) setSource(opts.source);
}

export function closeFlowSource() {
  setSource(null);
}

/** Test hook: forget the store (simulates quitting the app). */
export function resetNewProjectForTests(): void {
  setCtx(null);
  setState(null);
  setStep("kind");
  setSource(null);
  setTitleError(null);
  setServerError(null);
  setCreating(false);
  setNarrowScreen(false);
  setNarrowMedia(false);
  setFontPopoverOpen(false);
  loadPromise = null;
}

/** Deep links: load fresh templates + fonts + facts before the route mounts. */
export async function prepareNewProjectForScreens(): Promise<FlowContext | null> {
  return context(true);
}

export function setFlowContextForTests(c: FlowContext) {
  setCtx(c);
}

/** The error detail codes from Rust (`tw_core::project::code` / `csl:*`). */
const CREATE_CODE = {
  TITLE: "new-project:title",
  TEMPLATE: "new-project:template",
  TEMPLATE_MISSING: "new-project:template-missing",
  TEMPLATE_FIXED_STYLE: "new-project:template-fixed-style",
  VARIANT: "new-project:variant",
  STYLE: "new-project:style",
  STYLE_UNKNOWN: "new-project:style-unknown",
  STYLE_ENGINE: "new-project:style-engine",
  FONT: "new-project:font",
  FONT_UNSUPPORTED: "new-project:font-unsupported",
  FONT_NOT_FOUND: "new-project:font-not-found",
  FONT_BAD_EXT: "new-project:font-bad-extension",
  FONT_NOT_FONT: "new-project:font-not-a-font",
  FONT_UNREADABLE: "new-project:font-unreadable",
  FONT_TOO_BIG: "new-project:font-too-big",
  FONT_VARIABLE_LATEX: "new-project:font-variable-latex",
  FONT_LICENCE: "new-project:font-licence",
  FONT_NO_FAMILY: "new-project:font-no-family",
  FONT_ICON: "new-project:font-icon",
  FONT_NO_REGULAR: "new-project:font-no-regular",
  SIZE: "new-project:size",
  SIZE_UNSUPPORTED: "new-project:size-unsupported",
  PARTS: "new-project:parts",
  PART_UNKNOWN: "new-project:part-unknown",
  PAGE_LIMIT: "new-project:page-limit",
  ABSTRACT_LANGUAGES: "new-project:abstract-languages",
  ABSTRACT_LANGUAGE_UNSUPPORTED: "new-project:abstract-language-unsupported",
} as const;

export { CREATE_CODE };

/** Which step an error belongs to, decided by its stable detail code. */
export function stepForCreateError(detail: string | null | undefined, message: string, answers: Answers, c: FlowContext): StepId {
  const d = detail ?? "";
  const caps = capsOfSafe(answers, c);
  if (d === CREATE_CODE.TITLE || d === CREATE_CODE.PAGE_LIMIT || d === CREATE_CODE.ABSTRACT_LANGUAGES || d === CREATE_CODE.ABSTRACT_LANGUAGE_UNSUPPORTED) {
    return "about";
  }
  if (d.startsWith("new-project:font") || d === CREATE_CODE.SIZE || d === CREATE_CODE.SIZE_UNSUPPORTED || d === CREATE_CODE.PARTS || d === CREATE_CODE.PART_UNKNOWN) {
    return "fonts";
  }
  if (d === CREATE_CODE.STYLE || d === CREATE_CODE.STYLE_UNKNOWN || d === CREATE_CODE.STYLE_ENGINE || d.startsWith("csl:")) {
    return caps?.styleLocked ? "template" : "cite";
  }
  if (d === CREATE_CODE.TEMPLATE || d === CREATE_CODE.TEMPLATE_MISSING || d === CREATE_CODE.TEMPLATE_FIXED_STYLE || d === CREATE_CODE.VARIANT) {
    return "template";
  }
  // No code (unexpected error): the message is only a last resort, never the rule.
  if (!d) {
    if (/page limit|abstract|language|title/i.test(message)) return "about";
    if (/body size|body font|font|typeface|part/i.test(message)) return "fonts";
    if (/style|biblatex|citation/i.test(message)) return caps?.styleLocked ? "template" : "cite";
    if (/template|variant/i.test(message)) return "template";
  }
  return "where";
}

/** Create the project through the same path as the old sheet; answers stay on failure. */
export async function createProject(): Promise<boolean> {
  const c = ctx();
  const cur = state();
  if (!c || !cur || creating()) return false;
  setTitleError(null);
  setServerError(null);
  const terr = titleError(cur.answers);
  if (terr) {
    setTitleError(terr);
    setStep("about");
    return false;
  }
  const tplErr = templateError(cur.answers, c);
  if (tplErr) {
    setServerError(tplErr);
    setStep("template");
    return false;
  }
  const tpl = templateOf(cur.answers, c);
  if (tpl && !tpl.installed) {
    const st = installOf(`template:${tpl.id}`);
    if (st && st.status !== "installed" && st.status !== "downloading") {
      setServerError(
        st.status === "offline"
          ? t("newProject.engine.offline")
          : t("newProject.template.downloadFailed", { reason: st.reason ?? "" }),
      );
      setStep("template");
      return false;
    }
  }
  setCreating(true);
  const params = createParams(cur.answers, c);
  const r = await call(commands.projectsCreate(params));
  if (!r.ok) {
    setCreating(false);
    setServerError(r.error.message);
    const target = stepForCreateError(r.error.detail, r.error.message, cur.answers, c);
    if (visibleSteps(cur.answers, c).includes(target)) setStep(target);
    else if (target === "cite") setStep("template");
    return false;
  }
  setCreating(false);
  const engine = cur.answers.engine;
  const engineState = installOf(engine === "latex" ? "tex" : "typst-engine");
  const engineDeferred = !!engineState && (engineState.status === "failed" || engineState.status === "offline");
  const backupOn = cur.answers.backup;
  const gh = bootstrap()?.github ?? null;
  const title = cur.answers.title.trim();
  await refetchProjects();
  router.navigate({ kind: "project", projectId: r.data.id, view: "manuscript" });
  if (engineDeferred) {
    toast.show({
      title: t("newProject.toast.created"),
      meta: engine === "latex" ? t("newProject.toast.latexDeferred") : t("newProject.toast.typstDeferred"),
      tone: "info",
    });
  }
  if (backupOn && gh) openBackupProjectSheet({ projectId: r.data.id, title, repoName: slugify(title) });
  // Created: next New Project starts fresh. Closing without creating keeps answers.
  setState(null);
  setStep("kind");
  setSource(null);
  setTitleError(null);
  setServerError(null);
  return true;
}
