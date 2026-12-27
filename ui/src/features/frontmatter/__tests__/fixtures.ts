import type { DocumentInfoDto, FormField, FrontMatterForm, FrontMatterRow, MarkerDto } from "~/ipc/client";

const field = (key: string, label: string, over: Partial<FormField> = {}): FormField => ({
  key,
  label,
  kind: "text",
  icon: "person",
  multiline: false,
  optional: false,
  options: [],
  value: { kind: "text", value: "" },
  placeholder: null,
  from: null,
  to: null,
  ...over,
});

const row = (key: string, label: string, over: Partial<FrontMatterRow> = {}): FrontMatterRow => ({
  key,
  label,
  enabled: true,
  movable: true,
  side: "before",
  placement: "either",
  hint: null,
  languages: null,
  depth: null,
  ...over,
});

/** The Münster demo form (template.typ offsets are illustrative but consistent). */
export function munsterForm(over: Partial<FrontMatterForm> = {}): FrontMatterForm {
  return {
    template: {
      id: "uni-ms-thesis",
      name: "Uni Münster",
      version: "0.1.0+tw.1",
      variant: "master",
      unofficial: true,
      disclaimer: "Community template, not endorsed by the University of Münster. Check your examination office's requirements.",
      update_available: null,
    },
    fields: [
      field("title", "Title", {
        icon: "title",
        multiline: true,
        value: { kind: "text", value: "When to Retrieve: Adaptive Retrieval for Grounded Language Generation" },
        from: 300,
        to: 371,
      }),
      field("author", "Author", { value: { kind: "text", value: "Lena Hoffmann" }, from: 383, to: 398 }),
      field("email", "Email", { kind: "email", icon: "at", value: { kind: "text", value: "l.hoffmann@uni-muenster.de" }, from: 409, to: 437 }),
      field("degree", "Degree", {
        kind: "select",
        icon: "cap",
        options: ["Bachelor of Science", "Master of Science"],
        value: { kind: "text", value: "Master of Science" },
        from: 470,
        to: 489,
      }),
      field("supervisor", "Supervisor", { icon: "people", optional: true, value: { kind: "text", value: "Prof. Dr. Anna Weber" }, from: 505, to: 527 }),
      // Same value as the supervisor: must still map to its own place (§B7).
      field("first-assessor", "First assessor", { icon: "person", value: { kind: "text", value: "Prof. Dr. Anna Weber" }, from: 545, to: 567 }),
      field("university", "University", { kind: "fixed", icon: "building", value: { kind: "text", value: "University of Münster" } }),
      field("submission", "Submission", { kind: "date", icon: "calendar", value: { kind: "date", value: "2027-02-14" }, from: 640, to: 683 }),
      field("logo", "Logo", { kind: "image", icon: "image", value: { kind: "auto" }, from: 692, to: 696 }),
    ],
    chapter_count: 6,
    front_matter: [
      row("abstract", "Abstract", { movable: false, placement: "before", languages: { options: ["en", "de"], selected: ["en", "de"] } }),
      row("toc", "Table of contents", { movable: false, placement: "before", depth: { min: 1, max: 3, value: 2 } }),
      row("list-of-figures", "List of figures"),
      row("list-of-tables", "List of tables", { enabled: false }),
      row("acknowledgements", "Acknowledgements"),
      row("bibliography", "Bibliography", { movable: false, side: "after", placement: "after" }),
      row("appendix", "Appendix", { enabled: false, side: "after", placement: "after" }),
      row("declaration", "Declaration of academic integrity", {
        side: "after",
        hint: "Check the exact wording required by your examination office.",
      }),
    ],
    typography: {
      body_font: "New Computer Modern",
      body_size: 11,
      citation_style: "ieee",
      font_options: ["New Computer Modern", "New Computer Modern Sans", "Libertinus Serif"],
      size_options: [10, 11, 12],
      set_by_template: false,
      citation_styles: [
        { id: "ieee", label: "IEEE — numeric [1]" },
        { id: "apa", label: "APA — author-year" },
        { id: "chicago-author-date", label: "Chicago — author-date" },
      ],
    },
    parse_error: null,
    path: "template.typ",
    rev: 1,
    ...over,
  };
}

/** The LaTeX Thesis form (04A-tex): settings.tex values, raw macro value, Compiler. */
export function latexForm(over: Partial<FrontMatterForm> = {}): FrontMatterForm {
  const base = munsterForm();
  return {
    ...base,
    template: {
      id: "latex-thesis",
      name: "LaTeX Thesis",
      version: "1.0.0",
      variant: "master",
      unofficial: false,
      disclaimer: "",
      update_available: null,
    },
    fields: [
      field("title", "Title", {
        icon: "title",
        multiline: true,
        value: { kind: "text", value: "When to Retrieve: Adaptive Retrieval for Grounded Language Generation" },
        from: 120,
        to: 190,
      }),
      field("author", "Author", { value: { kind: "text", value: "Lena Hoffmann" }, from: 210, to: 225 }),
      field("university", "University", { icon: "building", value: { kind: "raw", source: "\\textsc{University name}" } }),
      field("logo", "Logo", { kind: "image", icon: "image", value: { kind: "auto" } }),
    ],
    typography: {
      body_font: "Libertinus Serif",
      body_size: 11,
      citation_style: "authoryear",
      font_options: ["Libertinus Serif", "Latin Modern Roman"],
      size_options: [10, 11, 12],
      set_by_template: false,
      citation_styles: [
        { id: "authoryear", label: "Author–year (Hoffmann 2026)" },
        { id: "numeric", label: "Numeric [1]" },
      ],
    },
    path: "settings.tex",
    rev: 1,
    latex: {
      spec: { compiler: "lualatex", bibliography: "biber", shell_escape: false },
      version: "tex-2026",
      versions: ["tex-2026"],
    },
    ...over,
  };
}

const marker = (kind: string, key: string, page: number, x: number, y: number, w: number, h: number): MarkerDto => ({
  kind,
  key,
  page,
  x_pt: x,
  y_pt: y,
  width_pt: w,
  height_pt: h,
});

/**
 * Engine info for the demo: title page 0, abstract 1–2, contents 3, figures 4,
 * acknowledgements 5, main text 6–52 (47 pages), bibliography 53–54, declaration 55.
 * Supervisor and first assessor share a value but have their own boxes.
 */
export function demoInfo(over: Partial<DocumentInfoDto> = {}): DocumentInfoDto {
  return {
    page_count: 56,
    headings: [],
    labels: [],
    figures: [],
    cited_keys: [],
    front_matter_pages: 6,
    body_words: 12000,
    back_matter_page: 53,
    markers: [
      marker("field", "title", 0, 80, 260, 435, 60),
      marker("field", "author", 0, 240, 360, 115, 14),
      marker("field", "supervisor", 0, 300, 640, 140, 12),
      marker("field", "first-assessor", 0, 300, 660, 140, 12),
      marker("field", "author", 55, 72, 500, 115, 14),
      marker("part", "abstract", 1, 0, 0, 595, 842),
      marker("part", "toc", 3, 0, 0, 595, 842),
      marker("part", "list-of-figures", 4, 0, 0, 595, 842),
      marker("part", "acknowledgements", 5, 0, 0, 595, 842),
      marker("part", "bibliography", 53, 0, 0, 595, 842),
      marker("part", "declaration", 55, 0, 0, 595, 842),
    ],
    ...over,
  };
}
