/**
 * Issue 13 acceptance: every field of `Settings`, `Profile` and
 * `ProjectSettings` has exactly one home page. The field lists are read from
 * the generated IPC bindings, so a new field without a page (or a field listed
 * on two pages) fails this test.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { PANE_ORDER, type PaneId } from "../panes";

type Row = { field: string; page: PaneId };

const settingsSource = readFileSync(resolve(process.cwd(), "src/ipc/bindings.ts"), "utf8");

function fields(type: string): string[] {
  const m = new RegExp(`export type ${type} = \\{([\\s\\S]*?)\\n\\};`).exec(settingsSource);
  if (!m) throw new Error(`type ${type} not found in bindings.ts`);
  return [...m[1]!.matchAll(/^\t([a-z_][a-zA-Z0-9_]*)\??:/gm)].map((x) => x[1]!);
}

const SECTIONS: Array<[string, string]> = [
  ["general", "GeneralSettings"],
  ["editor", "EditorSettings"],
  ["export", "ExportSettings"],
  ["citations", "CitationSettings"],
  ["library", "LibrarySettings"],
  ["latex", "LatexSettings"],
];

/** Every leaf field we promise to place on one page. */
function requiredFields(): string[] {
  const out: string[] = [];
  for (const [section, type] of SECTIONS) {
    for (const f of fields(type)) out.push(`${section}.${f}`);
  }
  for (const f of fields("MetadataSources")) out.push(`library.sources.${f}`);
  for (const f of fields("Profile")) out.push(`profile.${f}`);
  for (const f of fields("ProjectSettings")) out.push(`project.${f}`);
  // The remaining direct fields of `Settings` (sections are containers).
  for (const f of fields("Settings")) {
    if (!SECTIONS.some(([section]) => section === f)) out.push(f);
  }
  return out;
}

/** The table: one row per setting field, with its one page. */
const TABLE: Row[] = [
  // Settings › general
  { field: "general.default_project_location", page: "new-projects" },
  { field: "general.open_last_project_on_launch", page: "general" },
  { field: "general.show_launch_quote", page: "general" },
  { field: "general.ui_language", page: "general" },
  { field: "general.app_icon", page: "general" },
  { field: "general.check_updates_automatically", page: "general" },
  { field: "general.last_update_check", page: "general" },
  { field: "general.safe_graphics_mode", page: "general" },
  { field: "general.safe_graphics_user_set", page: "general" },
  { field: "general.safe_graphics_auto", page: "general" },
  { field: "general.new_project_engine", page: "new-projects" },
  { field: "general.new_project_backup", page: "new-projects" },
  // Settings › editor
  { field: "editor.use_system_fonts", page: "editor" },
  { field: "editor.font_family", page: "editor" },
  { field: "editor.font_size", page: "editor" },
  { field: "editor.line_numbers", page: "editor" },
  { field: "editor.wrap_lines", page: "editor" },
  { field: "editor.live_preview", page: "editor" },
  { field: "editor.live_preview_user_set", page: "editor" },
  { field: "editor.spell_languages", page: "editor" },
  // Settings › export
  { field: "export.folder", page: "export" },
  { field: "export.filename_pattern", page: "export" },
  { field: "export.default_preset", page: "export" },
  { field: "export.open_after_export", page: "export" },
  // Settings › citations
  { field: "citations.default_style", page: "new-projects" },
  { field: "citations.default_style_user_set", page: "new-projects" },
  { field: "citations.citekey_pattern", page: "citations" },
  { field: "citations.autocomplete", page: "editor" },
  { field: "citations.show_cite_keys", page: "editor" },
  // Settings › library
  { field: "library.fetch_open_access", page: "citations" },
  { field: "library.sources", page: "citations" },
  { field: "library.sources.crossref", page: "citations" },
  { field: "library.sources.arxiv", page: "citations" },
  { field: "library.sources.semantic_scholar", page: "citations" },
  { field: "library.unpaywall_email", page: "citations" },
  { field: "library.pdf_cache_limit_mb", page: "citations" },
  // Settings › latex
  { field: "latex.use_system", page: "latex" },
  { field: "latex.auto_install", page: "latex" },
  // Settings › direct
  { field: "onboarding", page: "general" },
  { field: "log_filter", page: "general" },
  // profile.toml
  { field: "profile.name", page: "account" },
  { field: "profile.university", page: "account" },
  { field: "profile.field", page: "account" },
  { field: "profile.degree", page: "account" },
  { field: "profile.writing_language", page: "new-projects" },
  { field: "profile.email", page: "account" },
  // thesis.toml (This project)
  { field: "project.kind", page: "project" },
  { field: "project.field", page: "project" },
  { field: "project.due", page: "project" },
  { field: "project.page_limit", page: "project" },
  { field: "project.status", page: "project" },
  { field: "project.folder", page: "project" },
  { field: "project.spell_languages", page: "project-writing" },
  { field: "project.default_preset", page: "project-writing" },
];

/** Missing page, unknown field/page, or a field on two pages. */
function tableErrors(required: string[], rows: Row[]): string[] {
  const errors: string[] = [];
  const byField = new Map<string, PaneId[]>();
  const needed = new Set(required);
  for (const row of rows) {
    if (!needed.has(row.field)) errors.push(`unknown field ${row.field}`);
    if (!PANE_ORDER.includes(row.page)) errors.push(`unknown page ${row.page} for ${row.field}`);
    byField.set(row.field, [...(byField.get(row.field) ?? []), row.page]);
  }
  for (const field of required) {
    const pages = byField.get(field);
    if (!pages) errors.push(`missing page for ${field}`);
    else if (pages.length > 1) errors.push(`${field} is on two pages: ${pages.join(", ")}`);
  }
  return errors;
}

describe("every setting has exactly one page (Issue 13)", () => {
  it("lists every field of Settings, Profile and ProjectSettings once", () => {
    expect(tableErrors(requiredFields(), TABLE)).toEqual([]);
  });

  it("fails for a new field without a page", () => {
    const errs = tableErrors([...requiredFields(), "general.brand_new"], TABLE);
    expect(errs).toEqual(["missing page for general.brand_new"]);
  });

  it("fails for a field on two pages", () => {
    const errs = tableErrors(requiredFields(), [...TABLE, { field: "editor.font_family", page: "general" }]);
    expect(errs).toEqual(["editor.font_family is on two pages: editor, general"]);
  });

  it("keeps the four moved settings on their new page only", () => {
    const page = (field: string) => TABLE.find((r) => r.field === field)?.page;
    expect(page("citations.default_style")).toBe("new-projects");
    expect(page("profile.writing_language")).toBe("new-projects");
    expect(page("citations.autocomplete")).toBe("editor");
    expect(page("citations.show_cite_keys")).toBe("editor");
    expect(page("general.default_project_location")).toBe("new-projects");
    expect(page("project.spell_languages")).toBe("project-writing");
    expect(page("project.default_preset")).toBe("project-writing");
  });
});
