/**
 * Pure logic behind the New Project sheet (00C): defaults from the profile,
 * template matching per kind, validation and the `projects_create` payload.
 * Kept free of Solid/DOM so it is unit-tested directly.
 */
import { defaultFolder } from "~/lib/paths";
import type {
  CreateProjectParams,
  EngineKind,
  GithubBinding,
  Language,
  Profile,
  ProjectKind,
  TemplateInfo,
  UniversityMatch,
  WritingLanguage,
} from "~/ipc/client";

export const BASE_KINDS: readonly ProjectKind[] = [
  "masters-thesis",
  "bachelors-thesis",
  "phd-dissertation",
  "paper",
  "seminar-report",
];

/** LaTeX templates the backend ships (gallery ids). */
export const LATEX_THESIS_ID = "latex-thesis";
export const LATEX_BLANK_ID = "latex-blank";

/** Thesis kinds get the LaTeX Thesis; papers and reports start blank. */
export function defaultLatexTemplateId(kind: ProjectKind): string {
  return kind === "paper" || kind === "seminar-report" ? LATEX_BLANK_ID : LATEX_THESIS_ID;
}

/** Kinds offered in the sheet; Exposé only when the university template has that variant (Münster). */
export function kindsFor(match: UniversityMatch | null): ProjectKind[] {
  return match?.template_id === "uni-ms-thesis" ? [...BASE_KINDS, "expose"] : [...BASE_KINDS];
}

export function languageFromProfile(w: WritingLanguage | null | undefined): Language {
  if (w === "german") return "de";
  if (w === "both") return "en+de";
  return "en";
}

export function kindFromProfile(p: Profile): ProjectKind {
  if (p.degree === "bachelor") return "bachelors-thesis";
  if (p.degree === "phd") return "phd-dissertation";
  return "masters-thesis";
}

export type FormState = {
  title: string;
  kind: ProjectKind;
  engine: EngineKind;
  field: string;
  /** "YYYY-MM-DD" or "" */
  due: string;
  language: Language;
  templateKey: string;
  /** Parent folder; `null` = settings default. */
  location: string | null;
  github: GithubBinding | null;
};

/** Stable select value for a template variant. */
export const templateKey = (t: Pick<TemplateInfo, "id" | "variant">) => `${t.id}:${t.variant ?? ""}`;

/** Templates that can create a project of `kind` with `engine` (placeholders excluded). */
export function templatesForKind(all: readonly TemplateInfo[], kind: ProjectKind, engine: EngineKind): TemplateInfo[] {
  return all.filter((t) => t.engine === engine && !t.coming_soon && t.kinds.includes(kind));
}

/**
 * Default template for a kind and engine: LaTeX Thesis / Blank LaTeX for
 * LaTeX, else the matched university template, the gallery's "Default", the
 * built-in Plain Report, and finally the first option.
 */
export function defaultTemplate(
  all: readonly TemplateInfo[],
  kind: ProjectKind,
  match: UniversityMatch | null,
  engine: EngineKind = "typst",
): TemplateInfo | undefined {
  const options = templatesForKind(all, kind, engine);
  if (engine === "latex") {
    const id = defaultLatexTemplateId(kind);
    return options.find((t) => t.id === id) || options[0];
  }
  return (
    (match && options.find((t) => t.id === match.template_id)) ||
    options.find((t) => t.badge === "Default") ||
    options.find((t) => t.id === "plain-report") ||
    options[0]
  );
}

export type FormErrors = { title?: string; template?: string };

export function validate(f: FormState, all: readonly TemplateInfo[]): FormErrors {
  const errors: FormErrors = {};
  if (!f.title.trim()) errors.title = "Give your project a working title.";
  else if (f.title.trim().length > 200) errors.title = "That title is a bit long. Keep it under 200 characters.";
  const t = all.find((x) => templateKey(x) === f.templateKey);
  if (!t || !t.kinds.includes(f.kind)) errors.template = "Choose a template for this kind of project.";
  return errors;
}

export function createParams(f: FormState, all: readonly TemplateInfo[]): CreateProjectParams {
  const t = all.find((x) => templateKey(x) === f.templateKey)!;
  return {
    title: f.title.trim(),
    kind: f.kind,
    engine: f.engine,
    template_id: t.id,
    template_variant: t.variant,
    field: f.field.trim() || null,
    due: f.due || null,
    language: f.language,
    location: f.location,
    github: f.github,
  };
}

/** Components a project needs before its first preview (empty = ready). */
export function requiredComponents(
  t: TemplateInfo | undefined,
  typstReady: boolean,
  engine: EngineKind = "typst",
  latexReady = false,
): string[] {
  const ids: string[] = [];
  if (engine === "latex") {
    if (!latexReady) ids.push("tex");
  } else if (!typstReady) ids.push("typst-engine");
  if (t && !t.installed && t.id !== "plain-report" && t.id !== LATEX_BLANK_ID) ids.push(`template:${t.id}`);
  return ids;
}

/** "When to Retrieve: Adaptive Retrieval" → "when-to-retrieve" (GitHub repository name). */
export function slugify(text: string): string {
  return (
    (text.split(/[:—–]/)[0] ?? text)
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 60) || "my-thesis"
  );
}

/** "2 MB" / "640 KB" (install progress in the Create button). */
export function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${Math.max(1, Math.round(bytes / (1024 * 1024)))} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

/** "/tmp/lena/Thesis" → "~/Thesis" (when we know the home dir). */
export function prettyPath(path: string | null | undefined): string {
  if (!path) return defaultFolder();
  const m = /^\/Users\/[^/]+(\/.*)?$/.exec(path);
  return m ? `~${m[1] ?? ""}` : path;
}
