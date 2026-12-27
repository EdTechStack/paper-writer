/**
 * Pure model of New Project (Issue 11 §8, boards 18F–18M): one bag of answers,
 * defaults from profile/settings/engine/prefill, which later answers survive an
 * earlier change, the answer chips, the preview/create params and validation.
 * No Solid, DOM or IPC here so every rule is unit-tested directly.
 */
import { t } from "~/i18n";
import type {
  CitationKind,
  CitationStyle,
  CreateProjectParams,
  EngineKind,
  FontFamilyInfo,
  FontsList,
  GithubBinding,
  Language,
  Profile,
  ProjectKind,
  ProjectKindInfo,
  TemplateInfo,
  UniversityMatch,
  WritingLanguage,
} from "~/ipc/client";
import { stylesForEngine } from "~/features/citations/styles/model";
import { KIND_SENTENCE } from "../format";
import { defaultTemplate, kindFromProfile, prettyPath, templateKey } from "../newProjectForm";
import type { NewProjectPrefill } from "../newProjectRequest";

export const SAMPLE_TITLE = "Title of your thesis";

export type LanguageCode = "en" | "de";

export const ALL_PARTS = [
  "abstract",
  "list-of-figures",
  "list-of-tables",
  "appendix",
  "declaration",
  "acknowledgements",
] as const;
export type PartKey = (typeof ALL_PARTS)[number];

export const STEPS = ["kind", "about", "engine", "template", "fonts", "cite", "where"] as const;
export type StepId = (typeof STEPS)[number];

export const STEP_TITLE_KEY = {
  kind: "newProject.step.kind.title",
  about: "newProject.step.about.title",
  engine: "newProject.step.engine.title",
  template: "newProject.step.template.title",
  fonts: "newProject.step.fonts.title",
  cite: "newProject.step.cite.title",
  where: "newProject.step.where.title",
} as const;

export type FixedStyle = { id: string; name: string; kind: CitationKind };

export type TemplateMeta = {
  parts: readonly PartKey[];
  defaultParts: readonly PartKey[];
  /** Parts that are always on and ride along when `parts` is set explicitly. */
  alwaysParts: readonly string[];
  defaultStyle: string | null;
  fixedStyle: FixedStyle | null;
  /** The template's abstract supports `abstract-languages` (German second abstract). */
  abstracts: boolean;
  /** Display-only default when the template fixes its font (pdfLaTeX classes). */
  defaultFont?: string;
  defaultSize?: number;
};

const ALL_PART_KEYS: readonly PartKey[] = ALL_PARTS;

/**
 * Built-in template facts the commands do not expose (parts, defaults, fixed
 * style, abstract languages). Imported templates fall back to no parts, no
 * fixed style, no abstract languages.
 */
const WITH_TOC: readonly string[] = ["toc", "bibliography"];

export const TEMPLATE_META: Record<string, TemplateMeta> = {
  "uni-ms-thesis": {
    parts: ALL_PART_KEYS,
    defaultParts: ["abstract", "declaration"],
    alwaysParts: WITH_TOC,
    defaultStyle: "ieee",
    fixedStyle: null,
    abstracts: true,
  },
  "plain-report": {
    parts: ["abstract", "list-of-figures", "list-of-tables", "appendix"],
    defaultParts: ["abstract"],
    alwaysParts: WITH_TOC,
    defaultStyle: "ieee",
    fixedStyle: null,
    abstracts: false,
  },
  "latex-thesis": {
    parts: ALL_PART_KEYS,
    defaultParts: ["abstract", "declaration"],
    alwaysParts: WITH_TOC,
    defaultStyle: "authoryear",
    fixedStyle: null,
    abstracts: false,
  },
  "latex-blank": {
    parts: [],
    defaultParts: [],
    alwaysParts: [],
    defaultStyle: null,
    // The blank LaTeX class writes no citation style and has no style slot.
    fixedStyle: { id: "__none__", name: "No citations", kind: "numeric" },
    abstracts: false,
    defaultFont: "Latin Modern Roman",
    defaultSize: 10,
  },
  "acl-paper": {
    parts: [],
    defaultParts: [],
    alwaysParts: [],
    defaultStyle: null,
    fixedStyle: { id: "plainnat", name: "ACL", kind: "author-date" },
    abstracts: false,
    defaultFont: "Libertinus Serif",
    defaultSize: 10,
  },
  "ieee-conference": {
    parts: [],
    defaultParts: [],
    alwaysParts: [],
    defaultStyle: null,
    fixedStyle: { id: "ieee", name: "IEEE", kind: "numeric" },
    abstracts: false,
    defaultFont: "Libertinus Serif",
    defaultSize: 10,
  },
};

export const metaFor = (templateId: string): TemplateMeta =>
  TEMPLATE_META[templateId] ?? {
    parts: [],
    defaultParts: [],
    alwaysParts: [],
    defaultStyle: null,
    fixedStyle: null,
    abstracts: false,
  };

export type TemplateCaps = {
  key: string;
  id: string;
  variant: string | null;
  engine: EngineKind;
  kinds: ProjectKind[];
  parts: readonly PartKey[];
  defaultParts: readonly PartKey[];
  alwaysParts: readonly string[];
  fixedStyle: FixedStyle | null;
  defaultFont: string | null;
  defaultSize: number | null;
  defaultStyle: string | null;
  abstracts: boolean;
  fixedFontReason: string | null;
  typicalFonts: string[];
  fonts: FontFamilyInfo[];
  sizes: number[];
};

export type FlowContext = {
  templates: TemplateInfo[];
  kinds: ProjectKindInfo[];
  match: UniversityMatch | null;
  caps: Record<string, TemplateCaps>;
  styles: CitationStyle[];
  defaultStyleSetting: string | null;
  defaultLocation: string;
  profile: Profile;
};

export type Answers = {
  kind: ProjectKind;
  title: string;
  field: string;
  due: string;
  language: LanguageCode;
  abstractGerman: boolean;
  pageLimit: number | null;
  engine: EngineKind;
  templateId: string;
  templateVariant: string | null;
  /** `null` = the template's default font. A family name or a font file path. */
  bodyFont: string | null;
  /** `null` = the template's default size. */
  bodySize: number | null;
  /** `null` = the template's default parts. Explicit switched-on part keys otherwise. */
  parts: string[] | null;
  /** `null` = the default style (Settings › Citations, else the template's). */
  citationStyle: string | null;
  /** `null` = the settings default folder. */
  location: string | null;
  backup: boolean;
  github: GithubBinding | null;
};

export type ChangedFlag = "template" | "bodyFont" | "bodySize" | "parts" | "citationStyle";
export type Changed = Partial<Record<ChangedFlag, boolean>>;

export type AnswersState = { answers: Answers; changed: Changed };

/** Key of a template row (`id:variant`). */
export const keyOf = (tpl: Pick<TemplateInfo, "id" | "variant">) => templateKey(tpl);

export function capsFor(tpl: TemplateInfo, fonts: FontsList | null): TemplateCaps {
  const meta = metaFor(tpl.id);
  return {
    key: keyOf(tpl),
    id: tpl.id,
    variant: tpl.variant ?? null,
    engine: tpl.engine,
    kinds: tpl.kinds,
    parts: meta.parts,
    defaultParts: meta.defaultParts,
    alwaysParts: meta.alwaysParts,
    fixedStyle: meta.fixedStyle,
    defaultFont: meta.defaultFont ?? null,
    defaultSize: meta.defaultSize ?? null,
    defaultStyle: meta.defaultStyle,
    abstracts: meta.abstracts,
    fixedFontReason: fonts?.fixed ?? null,
    typicalFonts: fonts?.typical ?? [],
    fonts: fonts?.families ?? [],
    sizes: (fonts?.sizes ?? []).filter((n): n is number => typeof n === "number"),
  };
}

export function templateOf(answers: Pick<Answers, "templateId" | "templateVariant" | "engine">, ctx: FlowContext): TemplateInfo | undefined {
  const rows = ctx.templates.filter((t) => t.id === answers.templateId && (t.variant ?? null) === answers.templateVariant);
  return rows.find((t) => t.engine === answers.engine) ?? rows[0];
}

export function capsOf(answers: Answers, ctx: FlowContext): TemplateCaps | undefined {
  const tpl = templateOf(answers, ctx);
  return tpl ? ctx.caps[keyOf(tpl)] : undefined;
}

export const canChooseFont = (caps: TemplateCaps | undefined) =>
  !!caps && !caps.fixedFontReason && caps.typicalFonts.length > 0;

export const defaultBodySize = (caps: TemplateCaps | undefined): number => {
  if (!caps) return 11;
  if (caps.defaultSize != null) return caps.defaultSize;
  return caps.sizes.includes(11) ? 11 : (caps.sizes[0] ?? 11);
};

export const defaultFontName = (caps: TemplateCaps | undefined): string =>
  caps?.typicalFonts[0] ?? caps?.defaultFont ?? "";

export function isFontPath(value: string): boolean {
  return (
    value.includes("/") ||
    value.includes("\\") ||
    /\.(ttf|otf|ttc|otc)$/i.test(value)
  );
}

/** Family name shown in the answer chip ("New Computer Modern" → "Computer Modern"). */
export function shortFontName(font: string | null | undefined): string {
  if (!font) return "";
  const base = isFontPath(font) ? (font.split(/[\\/]/).pop() ?? font).replace(/\.(ttf|otf|ttc|otc)$/i, "") : font;
  return base
    .replace(/^New\s+/i, "")
    .replace(/\s+Serif$/i, "")
    .replace(/[-_](Regular|Roman|Book)$/i, "")
    .trim();
}

/** The style a template uses without an explicit choice: Settings default if usable, else template default. */
export function defaultStyleId(caps: TemplateCaps | undefined, ctx: FlowContext, engine: EngineKind): string | null {
  if (!caps) return null;
  if (caps.fixedStyle) return caps.fixedStyle.id;
  const allowed = stylesForEngine(ctx.styles, engine);
  const setting = ctx.defaultStyleSetting;
  if (setting && allowed.some((s) => s.id === setting)) return setting;
  if (caps.defaultStyle && allowed.some((s) => s.id === caps.defaultStyle)) return caps.defaultStyle;
  return allowed[0]?.id ?? null;
}

export function styleName(id: string | null, ctx: FlowContext, caps?: TemplateCaps): string {
  if (!id) return "";
  if (caps?.fixedStyle && caps.fixedStyle.id === id) return caps.fixedStyle.name;
  return ctx.styles.find((s) => s.id === id)?.name ?? id.replace(/\.csl$/i, "").split(/[\\/]/).pop() ?? id;
}

function fitFont(name: string, caps: TemplateCaps): boolean {
  if (!canChooseFont(caps)) return false;
  if (isFontPath(name)) return true;
  const want = name.toLowerCase();
  return (
    caps.typicalFonts.some((f) => f.toLowerCase() === want) ||
    caps.fonts.some((f) => f.name.toLowerCase() === want)
  );
}

function defaultLanguage(w: WritingLanguage | null | undefined): LanguageCode {
  return w === "german" ? "de" : "en";
}

function pickTemplate(
  ctx: FlowContext,
  kind: ProjectKind,
  engine: EngineKind,
  prefill?: NewProjectPrefill | null,
): TemplateInfo | undefined {
  if (prefill?.templateId) {
    const rows = ctx.templates.filter((t) => t.id === prefill.templateId && t.engine === engine && !t.coming_soon);
    const exact =
      prefill.templateVariant !== undefined
        ? rows.find((t) => (t.variant ?? null) === (prefill.templateVariant ?? null))
        : rows[0];
    const hit = exact ?? rows.find((t) => t.kinds.includes(kind));
    if (hit && hit.kinds.includes(kind)) return hit;
  }
  return defaultTemplate(ctx.templates, kind, ctx.match, engine);
}

/** Defaults from profile, engine, Settings and prefill. */
export function defaultAnswers(ctx: FlowContext, engine: EngineKind, prefill?: NewProjectPrefill | null): Answers {
  const profile = ctx.profile;
  const kind = prefill?.kind ?? kindFromProfile(profile);
  const eng = prefill?.engine ?? engine;
  const tpl = pickTemplate(ctx, kind, eng, prefill);
  const caps = tpl ? ctx.caps[keyOf(tpl)] : undefined;
  const w = profile.writing_language;
  return {
    kind,
    title: prefill?.title ?? "",
    field: profile.field ?? "",
    due: "",
    language: defaultLanguage(w),
    abstractGerman: w === "both" && !!caps?.abstracts,
    pageLimit: null,
    engine: eng,
    templateId: tpl?.id ?? "",
    templateVariant: tpl?.variant ?? null,
    bodyFont: null,
    bodySize: null,
    parts: null,
    citationStyle: null,
    location: null,
    backup: true,
    github: prefill?.github ?? null,
  };
}

/** Apply a prefill on top of stored answers (gallery / onboarding): values overwrite, others refit. */
export function applyPrefill(
  state: AnswersState,
  prefill: NewProjectPrefill,
  ctx: FlowContext,
  defaultEngine: EngineKind,
): AnswersState {
  const a = state.answers;
  const kind = prefill.kind ?? a.kind;
  const engine = prefill.engine ?? a.engine ?? defaultEngine;
  const answers: Answers = { ...a, kind, engine };
  const changed: Changed = { ...state.changed };
  const tpl = pickTemplate(ctx, kind, engine, prefill);
  if (tpl) {
    const same = tpl.id === a.templateId && (tpl.variant ?? null) === a.templateVariant && tpl.engine === a.engine;
    const asked = !!prefill.templateId && prefill.templateId === tpl.id;
    answers.templateId = tpl.id;
    answers.templateVariant = tpl.variant ?? null;
    if (!same) {
      if (asked) {
        changed.template = false;
      } else {
        changed.template = true;
      }
    }
  }
  if (prefill.title !== undefined) answers.title = prefill.title;
  if (prefill.github !== undefined) answers.github = prefill.github;
  return refit({ answers, changed }, ctx);
}

/** Re-check every answer after an earlier change; fall back to defaults and mark what changed. */
export function refit(state: AnswersState, ctx: FlowContext): AnswersState {
  const answers: Answers = { ...state.answers };
  const changed: Changed = { ...state.changed };
  const caps = capsOf(answers, ctx);
  if (!caps) return { answers, changed };

  if (answers.abstractGerman && !(caps.abstracts && answers.language === "en")) {
    answers.abstractGerman = false;
  }
  if (answers.bodyFont != null && !fitFont(answers.bodyFont, caps)) {
    answers.bodyFont = null;
    changed.bodyFont = true;
  }
  if (answers.bodySize != null && !caps.sizes.includes(answers.bodySize)) {
    answers.bodySize = null;
    changed.bodySize = true;
  }
  if (answers.parts != null) {
    const fits = answers.parts.every(
      (p) => (caps.parts as readonly string[]).includes(p) || caps.alwaysParts.includes(p),
    );
    if (!fits) {
      answers.parts = null;
      changed.parts = true;
    }
  }
  if (caps.fixedStyle) {
    answers.citationStyle = null;
  } else if (answers.citationStyle != null) {
    const allowed = stylesForEngine(ctx.styles, answers.engine);
    if (!allowed.some((s) => s.id === answers.citationStyle)) {
      answers.citationStyle = null;
      changed.citationStyle = true;
    }
  }
  return {
    answers: {
      ...answers,
      parts: answers.parts ? fullParts(answers.parts, caps) : null,
    },
    changed,
  };
}

/** Toggle parts in board order followed by the template's always-on parts. */
const fullParts = (parts: readonly string[], caps: TemplateCaps): string[] => [
  ...ALL_PARTS.filter((p) => caps.parts.includes(p) && parts.includes(p)),
  ...caps.alwaysParts,
];

export function changeKind(state: AnswersState, kind: ProjectKind, ctx: FlowContext): AnswersState {
  const answers: Answers = { ...state.answers, kind };
  const changed: Changed = { ...state.changed };
  const cur = templateOf(state.answers, ctx);
  if (!cur || cur.engine !== answers.engine || !cur.kinds.includes(kind)) {
    const next = defaultTemplate(ctx.templates, kind, ctx.match, answers.engine);
    if (next) {
      answers.templateId = next.id;
      answers.templateVariant = next.variant ?? null;
      changed.template = true;
    }
  }
  return refit({ answers, changed }, ctx);
}

export function changeEngine(state: AnswersState, engine: EngineKind, ctx: FlowContext): AnswersState {
  const answers: Answers = { ...state.answers, engine };
  const changed: Changed = { ...state.changed };
  const cur = templateOf(state.answers, ctx);
  if (!cur || cur.engine !== engine || !cur.kinds.includes(answers.kind)) {
    const next = defaultTemplate(ctx.templates, answers.kind, ctx.match, engine);
    if (next) {
      answers.templateId = next.id;
      answers.templateVariant = next.variant ?? null;
      changed.template = true;
    }
  }
  return refit({ answers, changed }, ctx);
}

export function changeTemplate(state: AnswersState, tpl: TemplateInfo, ctx: FlowContext): AnswersState {
  const answers: Answers = { ...state.answers, templateId: tpl.id, templateVariant: tpl.variant ?? null, engine: tpl.engine };
  const changed: Changed = { ...state.changed, template: false };
  return refit({ answers, changed }, ctx);
}

export function changeBodyFont(state: AnswersState, value: string | null, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  if (!caps) return state;
  if (value !== null && !fitFont(value, caps)) return state;
  return { answers: { ...state.answers, bodyFont: value }, changed: { ...state.changed, bodyFont: false } };
}

export function changeBodySize(state: AnswersState, value: number | null, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  if (!caps) return state;
  if (value !== null && !caps.sizes.includes(value)) return state;
  return { answers: { ...state.answers, bodySize: value }, changed: { ...state.changed, bodySize: false } };
}

export function effectiveParts(answers: Answers, ctx: FlowContext): PartKey[] {
  const caps = capsOf(answers, ctx);
  if (!caps) return [];
  return answers.parts
    ? caps.parts.filter((p) => answers.parts!.includes(p))
    : [...caps.defaultParts];
}

export function togglePart(state: AnswersState, key: PartKey, on: boolean, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  if (!caps || !caps.parts.includes(key)) return state;
  const next = new Set(effectiveParts(state.answers, ctx));
  if (on) next.add(key);
  else next.delete(key);
  const list = ALL_PARTS.filter((p) => next.has(p) && caps.parts.includes(p));
  const defaults = ALL_PARTS.filter((p) => caps.defaultParts.includes(p));
  const sameAsDefault = list.length === defaults.length && list.every((p, i) => p === defaults[i]);
  return {
    answers: {
      ...state.answers,
      parts: sameAsDefault ? null : [...list, ...caps.alwaysParts],
    },
    changed: { ...state.changed, parts: false },
  };
}

export function changeCitationStyle(state: AnswersState, value: string | null, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  if (!caps || caps.fixedStyle) return state;
  if (value !== null) {
    const allowed = stylesForEngine(ctx.styles, state.answers.engine);
    if (!allowed.some((s) => s.id === value)) return state;
  }
  return { answers: { ...state.answers, citationStyle: value }, changed: { ...state.changed, citationStyle: false } };
}

export function setTitle(state: AnswersState, title: string): AnswersState {
  return { ...state, answers: { ...state.answers, title } };
}

export function setField(state: AnswersState, field: string): AnswersState {
  return { ...state, answers: { ...state.answers, field } };
}

export function setDue(state: AnswersState, due: string): AnswersState {
  return { ...state, answers: { ...state.answers, due } };
}

export function setPageLimit(state: AnswersState, pageLimit: number | null): AnswersState {
  return { ...state, answers: { ...state.answers, pageLimit } };
}

export function setLanguage(state: AnswersState, language: LanguageCode, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  const abstractGerman = language === "en" && !!caps?.abstracts ? state.answers.abstractGerman : false;
  return { ...state, answers: { ...state.answers, language, abstractGerman } };
}

export function setAbstractGerman(state: AnswersState, on: boolean, ctx: FlowContext): AnswersState {
  const caps = capsOf(state.answers, ctx);
  if (!caps?.abstracts || state.answers.language !== "en") return state;
  return { ...state, answers: { ...state.answers, abstractGerman: on } };
}

export function setLocation(state: AnswersState, location: string | null): AnswersState {
  return { ...state, answers: { ...state.answers, location } };
}

export function setBackup(state: AnswersState, backup: boolean): AnswersState {
  return { ...state, answers: { ...state.answers, backup } };
}

/** Clear the "changed" marks of the step the user just opened. */
export function clearChangedForStep(state: AnswersState, step: StepId): AnswersState {
  if (step === "template") return { ...state, changed: { ...state.changed, template: false } };
  if (step === "fonts")
    return { ...state, changed: { ...state.changed, bodyFont: false, bodySize: false, parts: false } };
  if (step === "cite") return { ...state, changed: { ...state.changed, citationStyle: false } };
  return state;
}

/** Steps shown for the current answers: 18J is left out (dot too) when the template sets the style. */
export function visibleSteps(answers: Answers, ctx: FlowContext | null): StepId[] {
  if (!ctx) return [...STEPS];
  const caps = capsOf(answers, ctx);
  return STEPS.filter((s) => !(s === "cite" && !!caps?.fixedStyle));
}

export function nextStep(step: StepId, answers: Answers, ctx: FlowContext | null): StepId | null {
  const list = visibleSteps(answers, ctx);
  const i = list.indexOf(step);
  return i >= 0 && i < list.length - 1 ? list[i + 1]! : null;
}

export function prevStep(step: StepId, answers: Answers, ctx: FlowContext | null): StepId | null {
  const list = visibleSteps(answers, ctx);
  const i = list.indexOf(step);
  return i > 0 ? list[i - 1]! : null;
}

export function stepForAnswer(
  key: "kind" | "about" | "engine" | "template" | "fonts" | "cite" | "where",
  answers: Answers,
  ctx: FlowContext | null,
): StepId {
  if (key === "cite") {
    const visible = visibleSteps(answers, ctx);
    if (!visible.includes("cite")) return "template";
  }
  return key;
}

export type AnswerChip = {
  step: StepId;
  /** Stable key for tests. */
  key: string;
  label: string;
  changed: boolean;
};

export function answerChips(state: AnswersState, ctx: FlowContext): AnswerChip[] {
  const a = state.answers;
  const caps = capsOf(a, ctx);
  const tpl = templateOf(a, ctx);
  const chips: AnswerChip[] = [];
  const info = ctx.kinds.find((k) => k.kind === a.kind);
  chips.push({
    step: "kind",
    key: "kind",
    label: KIND_SENTENCE[a.kind] ?? info?.label ?? a.kind,
    changed: false,
  });
  chips.push({
    step: "about",
    key: "about",
    label: t(a.language === "de" ? "newProject.about.german" : "newProject.about.english"),
    changed: false,
  });
  chips.push({
    step: "engine",
    key: "engine",
    label: t(a.engine === "latex" ? "newProject.engine.latex" : "newProject.engine.typst"),
    changed: false,
  });
  chips.push({
    step: "template",
    key: "template",
    label: tpl?.short_name ?? tpl?.name ?? a.templateId,
    changed: !!state.changed.template,
  });
  const font = shortFontName(a.bodyFont ?? defaultFontName(caps)) || "—";
  const size = a.bodySize ?? defaultBodySize(caps);
  chips.push({
    step: "fonts",
    key: "fonts",
    label: t("newProject.answer.fontSize", { font, size }),
    changed: !!(state.changed.bodyFont || state.changed.bodySize || state.changed.parts),
  });
  if (caps?.fixedStyle) {
    chips.push({
      step: "cite",
      key: "cite",
      label: t("newProject.answer.setByTemplate", { name: caps.fixedStyle.name }),
      changed: false,
    });
  } else {
    const id = a.citationStyle ?? defaultStyleId(caps, ctx, a.engine);
    chips.push({
      step: "cite",
      key: "cite",
      label: id ? styleName(id, ctx, caps) : "—",
      changed: !!state.changed.citationStyle,
    });
  }
  chips.push({
    step: "where",
    key: "where",
    label: shortPath(prettyPath(a.location ?? ctx.defaultLocation)),
    changed: false,
  });
  return chips;
}

/** "~/Research/2026/Thesis" → "~/Research/…/Thesis" when long. */
export function shortPath(path: string, max = 28): string {
  if (path.length <= max) return path;
  const parts = path.split(/[\\/]/).filter(Boolean);
  if (parts.length <= 2) return path;
  const sep = path.includes("\\") ? "\\" : "/";
  const first = path.startsWith("~") ? `~${sep}${parts[0] && parts[0] !== "~" ? parts[0] : parts[1]}` : parts[0];
  const last = parts[parts.length - 1];
  const short = `${first}${sep}…${sep}${last}`;
  return short.length < path.length ? short : path;
}

export function titleError(answers: Answers): string | null {
  const title = answers.title.trim();
  if (!title) return t("newProject.error.title");
  if (title.length > 200) return t("newProject.error.titleLong");
  return null;
}

export function templateError(answers: Answers, ctx: FlowContext): string | null {
  const tpl = templateOf(answers, ctx);
  if (!tpl || !tpl.kinds.includes(answers.kind)) return t("newProject.error.template");
  return null;
}

export function canCreate(answers: Answers, ctx: FlowContext | null): boolean {
  return !!ctx && !titleError(answers) && !templateError(answers, ctx);
}

/** `projects_create` payload. Optional params stay absent when they are still the default. */
export function createParams(answers: Answers, ctx: FlowContext): CreateProjectParams {
  const tpl = templateOf(answers, ctx)!;
  const caps = ctx.caps[keyOf(tpl)];
  const abstractGerman = answers.abstractGerman && !!caps?.abstracts && answers.language === "en";
  const params: CreateProjectParams = {
    title: answers.title.trim(),
    kind: answers.kind,
    engine: answers.engine,
    template_id: tpl.id,
    template_variant: tpl.variant ?? null,
    field: answers.field.trim() || null,
    due: answers.due || null,
    language: answers.language as Language,
    location: answers.location,
    github: answers.backup ? answers.github : null,
  };
  const extra: Partial<CreateProjectParams> = {};
  if (answers.citationStyle != null && !caps?.fixedStyle) extra.citation_style = answers.citationStyle;
  if (answers.bodyFont != null) extra.body_font = answers.bodyFont;
  if (answers.bodySize != null) extra.body_size = answers.bodySize;
  if (answers.parts != null) extra.parts = answers.parts;
  if (answers.pageLimit != null) extra.page_limit = answers.pageLimit;
  if (abstractGerman) extra.abstract_languages = ["en", "de"];
  return { ...params, ...extra };
}

/** Preview payload: the same choices, with the sample title before there is one. */
export function previewParams(answers: Answers, ctx: FlowContext): CreateProjectParams | null {
  if (!templateOf(answers, ctx)) return null;
  const withTitle: Answers = {
    ...answers,
    title: answers.title.trim() || SAMPLE_TITLE,
    github: null,
  };
  return createParams(withTitle, ctx);
}

/** Days between today and a due date, rounded to weeks for the hint under the field. */
export function weeksUntil(due: string, now: Date): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(due);
  if (!m) return null;
  const d = Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  const today = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  return Math.round((d - today) / (7 * 86_400_000));
}
