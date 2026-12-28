import { describe, expect, it } from "vitest";
import type { CitationStyle, FontsList, TemplateFacts, TemplateInfo } from "~/ipc/client";
import { LATEX_TEMPLATES, TEMPLATES } from "../../__tests__/fixtures";
import {
  answerChips,
  applyPrefill,
  capsFor,
  changeBodyFont,
  changeBodySize,
  changeCitationStyle,
  changeEngine,
  changeKind,
  changeTemplate,
  clearChangedForStep,
  createParams,
  defaultAnswers,
  defaultStyleId,
  keyOf,
  previewParams,
  sampleTitle,
  setAbstractGerman,
  setLanguage,
  shortFontName,
  shortPath,
  titleError,
  togglePart,
  visibleSteps,
  weeksUntil,
  type AnswersState,
  type FlowContext,
  type TemplateCaps,
} from "../model";

const MATCH = {
  template_id: "uni-ms-thesis",
  label: "Münster template available",
  unofficial: true,
  disclaimer: "Community template.",
  university: "University of Münster",
};

const STYLES: CitationStyle[] = [
  { id: "apa", name: "APA 7", typst_name: "apa", biblatex: { style: "apa", package: "biblatex-apa" }, kind: "author-date", page_wording: "labelled" },
  { id: "ieee", name: "IEEE", typst_name: "ieee", biblatex: { style: "ieee", package: "biblatex-ieee" }, kind: "numeric", page_wording: "labelled" },
  { id: "harvard-cite-them-right", name: "Harvard", typst_name: "harvard-cite-them-right", kind: "author-date", page_wording: "labelled" },
  { id: "authoryear", name: "Author and year", biblatex: { style: "authoryear", package: null }, kind: "author-date", page_wording: "bare" },
  { id: "chicago-author-date", name: "Chicago author-date", typst_name: "chicago-author-date", biblatex: { style: "chicago-authordate", package: "biblatex-chicago" }, kind: "author-date", page_wording: "labelled" },
  { id: "mla", name: "MLA 9", typst_name: "mla", biblatex: { style: "mla", package: "biblatex-mla" }, kind: "author-page", page_wording: "bare" },
];

const PART = (key: string, label: string, def: boolean, toggle = true) => ({ key, label, default: def, toggle });
const ALL_PARTS_FACTS = [
  PART("abstract", "Abstract", true),
  PART("toc", "Contents", true, false),
  PART("list-of-figures", "List of figures", false),
  PART("list-of-tables", "List of tables", false),
  PART("acknowledgements", "Acknowledgements", false),
  PART("bibliography", "References", true, false),
  PART("appendix", "Appendix", false),
  PART("declaration", "Declaration of academic integrity", true),
];

function factsFor(id: string, list: FontsList): TemplateFacts {
  const fixedFont = list.fixed;
  const base: TemplateFacts = {
    engine: id === "latex-thesis" || id === "acl-paper" || id === "ieee-conference" || id === "latex-blank" ? "latex" : "typst",
    kinds: ["masters-thesis"],
    parts: [],
    always_parts: [],
    abstract_languages: [],
    typical_fonts: list.typical,
    default_font: list.typical[0] ?? null,
    default_size: list.sizes.includes(11) ? 11 : (list.sizes[0] ?? 11),
    fixed_font_reason: fixedFont,
    citation_styles: [],
    fixed_style: null,
    sizes: list.sizes.filter((n): n is number => typeof n === "number"),
  };
  if (id === "uni-ms-thesis") {
    return {
      ...base,
      parts: ALL_PARTS_FACTS,
      always_parts: ["toc", "bibliography"],
      abstract_languages: ["en", "de"],
      citation_styles: ["ieee", "apa", "chicago-author-date"],
    };
  }
  if (id === "plain-report") {
    return {
      ...base,
      parts: ALL_PARTS_FACTS.filter((p) => ["abstract", "toc", "list-of-figures", "list-of-tables", "bibliography", "appendix"].includes(p.key)),
      always_parts: ["toc", "bibliography"],
      citation_styles: ["ieee", "apa", "chicago-author-date"],
    };
  }
  if (id === "latex-thesis") {
    return {
      ...base,
      parts: ALL_PARTS_FACTS,
      always_parts: ["toc", "bibliography"],
      citation_styles: ["authoryear", "numeric", "alphabetic"],
    };
  }
  if (id === "acl-paper") {
    return {
      ...base,
      default_font: null,
      default_size: 10,
      fixed_style: { id: "plainnat", name: "ACL", kind: "author-date" },
      fixed_font_reason: fixedFont ?? "pdfLaTeX",
    };
  }
  if (id === "latex-blank") {
    return { ...base, default_font: null, default_size: 10, fixed_font_reason: fixedFont ?? "fixed font" };
  }
  if (id === "ieee-conference") {
    return {
      ...base,
      default_font: null,
      default_size: 10,
      fixed_style: { id: "ieee", name: "IEEE", kind: "numeric" },
      fixed_font_reason: fixedFont ?? "pdfLaTeX",
    };
  }
  return base;
}

function fonts(over: Partial<FontsList> = {}, id = "uni-ms-thesis"): FontsList {
  const list: FontsList = {
    families: [
      { name: "New Computer Modern", typical: true, bundled: true, in_project: false, installed: false, files: { regular: null, bold: null, italic: null, bold_italic: null }, missing_faces: [] },
      { name: "New Computer Modern Sans", typical: true, bundled: true, in_project: false, installed: false, files: { regular: null, bold: null, italic: null, bold_italic: null } },
      { name: "Libertinus Serif", typical: true, bundled: true, in_project: false, installed: false, files: { regular: null, bold: null, italic: null, bold_italic: null } },
      { name: "Charter", typical: false, bundled: false, in_project: false, installed: true, files: { regular: "Charter.ttf", bold: null, italic: null, bold_italic: null }, missing_faces: ["bold", "italic", "bold italic"] },
    ],
    typical: ["New Computer Modern", "New Computer Modern Sans", "Libertinus Serif"],
    fixed: null,
    sizes: [6, 6.5, 7, 7.5, 8, 8.5, 9, 9.5, 10, 10.5, 11, 11.5, 12, 12.5, 13, 14, 16, 18, 20, 22, 24],
    facts: null,
    ...over,
  };
  return { ...list, facts: over.facts !== undefined ? over.facts : factsFor(id, list) };
}

function makeCtx(opts: { templates?: TemplateInfo[]; cover?: string | null; fontsFor?: Record<string, Partial<FontsList> | null> } = {}): FlowContext {
  const templates = (opts.templates ?? [...TEMPLATES.filter((t) => !t.coming_soon), ...LATEX_TEMPLATES]).filter(
    (t) => !t.coming_soon,
  );
  const caps: Record<string, TemplateCaps> = {};
  for (const tpl of templates) {
    const f = opts.fontsFor?.[tpl.id];
    const list = f === null ? null : fonts(f ?? {}, tpl.id);
    caps[keyOf(tpl)] = capsFor(tpl, list);
  }
  return {
    templates,
    kinds: [],
    match: MATCH,
    caps,
    styles: STYLES,
    defaultStyleSetting: opts.cover ?? null,
    defaultLocation: "~/Thesis",
    latexReady: false,
    profile: { name: "Lena Hoffmann", university: "University of Münster", field: "Computer Science", degree: "master", writing_language: "english" },
  };
}

function fresh(ctx: FlowContext, engine: "typst" | "latex" = "typst"): AnswersState {
  return { answers: defaultAnswers(ctx, engine, null), changed: {} };
}

describe("new project defaults", () => {
  it("answers everything from the profile, engine, Settings and the university template", () => {
    const ctx = makeCtx();
    const a = defaultAnswers(ctx, "typst", null);
    expect(a).toMatchObject({
      kind: "masters-thesis",
      title: "",
      field: "Computer Science",
      due: "",
      language: "en",
      abstractGerman: false,
      pageLimit: null,
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "master",
      bodyFont: null,
      bodySize: null,
      parts: null,
      citationStyle: null,
      location: null,
      backup: true,
      github: null,
    });
  });

  it("uses the Settings default citation style when the template can do it", () => {
    const ctx = makeCtx({ cover: "apa" });
    const st = fresh(ctx);
    expect(defaultStyleId(ctx.caps["uni-ms-thesis:master"], ctx, "typst")).toBe("apa");
    expect(answerChips(st, ctx).find((c) => c.key === "cite")?.label).toBe("APA 7");
  });

  it("shows the template's own default style and LaTeX default for LaTeX", () => {
    const ctx = makeCtx();
    expect(defaultStyleId(ctx.caps["uni-ms-thesis:master"], ctx, "typst")).toBe("ieee");
    expect(defaultStyleId(ctx.caps["latex-thesis:"], ctx, "latex")).toBe("authoryear");
  });

  it("profile 'both' is main English plus the German abstract when the template has it", () => {
    const ctx = makeCtx();
    ctx.profile = { ...ctx.profile, writing_language: "both" };
    const st = fresh(ctx);
    expect(st.answers.language).toBe("en");
    expect(st.answers.abstractGerman).toBe(true);
    expect(createParams(st.answers, ctx)).toMatchObject({ language: "en", abstract_languages: ["en", "de"] });

    const paper = changeKind(st, "paper", ctx);
    expect(paper.answers.templateId).toBe("plain-report");
    expect(paper.answers.abstractGerman).toBe(false);
    expect("abstract_languages" in createParams(paper.answers, ctx)).toBe(false);
  });

  it("never offers the German abstract for German main language", () => {
    const ctx = makeCtx();
    ctx.profile = { ...ctx.profile, writing_language: "german" };
    const st = fresh(ctx);
    expect(st.answers.language).toBe("de");
    expect(st.answers.abstractGerman).toBe(false);
    expect(setAbstractGerman(st, true, ctx).answers.abstractGerman).toBe(false);
    expect(setLanguage(st, "en", ctx).answers.abstractGerman).toBe(false);
  });
});

describe("changing an earlier answer keeps what still fits", () => {
  it("changes only the kind when the template still fits", () => {
    const ctx = makeCtx();
    const st = changeKind(fresh(ctx), "bachelors-thesis", ctx);
    // the master variant does not fit; the default bachelor variant takes its place and is marked
    expect(st.answers.templateId).toBe("uni-ms-thesis");
    expect(st.answers.templateVariant).toBe("bachelor");
    expect(st.answers.kind).toBe("bachelors-thesis");
    expect(st.changed.template).toBe(true);
  });

  it("falls back to the default template and marks it when the kind has no university template", () => {
    const ctx = makeCtx();
    const st = changeKind(fresh(ctx), "paper", ctx);
    expect(st.answers.templateId).toBe("plain-report");
    expect(st.answers.templateVariant).toBeNull();
    expect(st.changed.template).toBe(true);
    const chip = answerChips(st, ctx).find((c) => c.key === "template");
    expect(chip).toMatchObject({ label: "Plain Report", changed: true });
    // opening the template step clears the mark
    expect(clearChangedForStep(st, "template").changed.template).toBe(false);
  });

  it("keeps a compatible style, font, size and parts on a template change", () => {
    const ctx = makeCtx();
    let st = fresh(ctx);
    st = changeBodyFont(st, "Libertinus Serif", ctx);
    st = changeBodySize(st, 12, ctx);
    st = togglePart(st, "list-of-figures", true, ctx);
    st = changeCitationStyle(st, "ieee", ctx);
    st = changeKind(st, "paper", ctx); // plain-report
    expect(st.answers.bodyFont).toBe("Libertinus Serif");
    expect(st.answers.bodySize).toBe(12);
    expect(st.changed.bodyFont).toBeFalsy();
    expect(st.changed.bodySize).toBeFalsy();
    expect(st.changed.citationStyle).toBeFalsy();
    // plain-report has no declaration part -> the whole parts answer falls back and is marked
    expect(st.answers.parts).toBeNull();
    expect(st.changed.parts).toBe(true);
  });

  it("drops parts a template does not have, marking the answer changed", () => {
    const ctx = makeCtx();
    let st = fresh(ctx);
    st = togglePart(st, "list-of-figures", true, ctx);
    // only plain-report parts: abstract + list-of-figures, no declaration
    st = togglePart(st, "declaration", false, ctx);
    expect(st.answers.parts).toEqual(["abstract", "list-of-figures", "toc", "bibliography"]);
    const plain = changeTemplate(st, ctx.templates.find((t) => t.id === "plain-report")!, ctx);
    expect(plain.answers.parts).toEqual(["abstract", "list-of-figures", "toc", "bibliography"]);
    expect(plain.changed.parts).toBeFalsy(); // every chosen part fits plain-report
    // ACL has no parts at all (paper kind, LaTeX engine)
    const paper = changeKind(plain, "paper", ctx);
    const acl = changeTemplate(paper, ctx.templates.find((t) => t.id === "acl-paper")!, ctx);
    expect(acl.answers.parts).toBeNull();
    expect(acl.changed.parts).toBe(true);
    expect(answerChips(acl, ctx).find((c) => c.key === "fonts")?.changed).toBe(true);
    // the mark stays until the fonts step is opened
    expect(changeCitationStyle(acl, "ieee", ctx).changed.parts).toBe(true);
    expect(clearChangedForStep(acl, "fonts").changed.parts).toBe(false);
  });

  it("changes the template when the engine changes and keeps only compatible later answers", () => {
    const ctx = makeCtx();
    const ctx2: FlowContext = {
      ...ctx,
      caps: {
        ...ctx.caps,
        "latex-thesis:": capsFor(
          ctx.templates.find((tpl) => tpl.id === "latex-thesis")!,
          fonts({ typical: ["Libertinus Serif", "Latin Modern Roman"], families: [], sizes: [10, 11, 12] }, "latex-thesis"),
        ),
      },
    };
    let st = fresh(ctx2);
    st = changeCitationStyle(st, "harvard-cite-them-right", ctx2);
    st = changeBodyFont(st, "New Computer Modern", ctx2);
    st = changeBodySize(st, 12, ctx2);
    const latex = changeEngine(st, "latex", ctx2);
    expect(latex.answers.templateId).toBe("latex-thesis");
    expect(latex.changed.template).toBe(true);
    expect(latex.answers.citationStyle).toBeNull(); // Harvard not in LaTeX
    expect(latex.changed.citationStyle).toBe(true);
    expect(latex.answers.bodyFont).toBeNull(); // not installed in LaTeX fonts fixture
    expect(latex.changed.bodyFont).toBe(true);
    expect(latex.answers.bodySize).toBe(12); // still fits
    const cite = answerChips(latex, ctx2).find((c) => c.key === "cite");
    expect(cite?.label).toBe("Author and year");
    expect(cite?.changed).toBe(true);
  });

  it("an incompatible explicit body size falls back to the template default and is marked", () => {
    const ctx = makeCtx({ fontsFor: { "latex-thesis": { typical: ["Libertinus Serif"], sizes: [10, 11, 12], families: [] } } });
    let st = fresh(ctx);
    st = changeBodySize(st, 11.5, ctx);
    expect(st.answers.bodySize).toBe(11.5);
    st = changeEngine(st, "latex", ctx);
    expect(st.answers.bodySize).toBeNull();
    expect(st.changed.bodySize).toBe(true);
    expect(answerChips(st, ctx).find((c) => c.key === "fonts")?.label).toBe("Libertinus 11 pt");
  });

  it("a custom font file survives a template change but not a fixed-font template", () => {
    const ctx = makeCtx({ fontsFor: { "acl-paper": { typical: [], families: [], fixed: "ACL Paper uses pdfLaTeX, which can't load your own fonts.", sizes: [10, 11, 12] } } });
    let st = fresh(ctx);
    st = changeBodyFont(st, "/Users/lena/Fonts/Charter.ttf", ctx);
    expect(st.answers.bodyFont).toBe("/Users/lena/Fonts/Charter.ttf");
    st = changeTemplate(st, ctx.templates.find((t) => t.id === "plain-report")!, ctx);
    expect(st.answers.bodyFont).toBe("/Users/lena/Fonts/Charter.ttf");
    st = changeKind(st, "paper", ctx);
    st = changeTemplate(st, ctx.templates.find((t) => t.id === "acl-paper")!, ctx);
    expect(st.answers.bodyFont).toBeNull();
    expect(st.changed.bodyFont).toBe(true);
  });

  it("the template that sets the style leaves step 18J out (dot too) and shows its style", () => {
    const ctx = makeCtx();
    let st = fresh(ctx);
    st = changeCitationStyle(st, "ieee", ctx);
    expect(visibleSteps(st.answers, ctx)).toHaveLength(7);
    st = changeKind(st, "paper", ctx);
    st = changeTemplate(st, ctx.templates.find((t) => t.id === "acl-paper")!, ctx);
    expect(visibleSteps(st.answers, ctx)).toEqual(["kind", "about", "engine", "template", "fonts", "where"]);
    expect(st.answers.citationStyle).toBeNull();
    const chip = answerChips(st, ctx).find((c) => c.key === "cite");
    expect(chip?.label).toBe("ACL · set by the template");
  });

  it("body font and size setters refuse values the template cannot do", () => {
    const ctx = makeCtx();
    const st = fresh(ctx);
    expect(changeBodyFont(st, "Not A Font", ctx)).toBe(st);
    expect(changeBodySize(st, 99, ctx)).toBe(st);
    expect(changeBodyFont(st, "Charter", ctx).answers.bodyFont).toBe("Charter");
  });
});

describe("prefill, params and labels", () => {
  it("applies prefill from the gallery and starts at step 2 answer set", () => {
    const ctx = makeCtx();
    const st = applyPrefill(fresh(ctx), { kind: "bachelors-thesis", engine: "typst", templateId: "uni-ms-thesis", templateVariant: "bachelor", source: "Templates" }, ctx, "typst");
    expect(st.answers).toMatchObject({ kind: "bachelors-thesis", engine: "typst", templateId: "uni-ms-thesis", templateVariant: "bachelor" });
  });

  it("falls back to the default template when the prefill template does not fit", () => {
    const ctx = makeCtx();
    const st = applyPrefill(fresh(ctx), { kind: "paper", engine: "typst", templateId: "uni-ms-thesis", templateVariant: "master" }, ctx, "typst");
    expect(st.answers.templateId).toBe("plain-report");
    expect(st.changed.template).toBe(true);
  });

  it("a title only sends exactly the old create params (nothing extra set)", () => {
    const ctx = makeCtx();
    const st = fresh(ctx);
    const params = createParams({ ...st.answers, title: "  When to Retrieve  " }, ctx);
    expect(params).toEqual({
      title: "When to Retrieve",
      kind: "masters-thesis",
      engine: "typst",
      template_id: "uni-ms-thesis",
      template_variant: "master",
      field: "Computer Science",
      due: null,
      language: "en",
      location: null,
      github: null,
    });
    expect(Object.keys(params).sort()).toEqual(
      ["title", "kind", "engine", "template_id", "template_variant", "field", "due", "language", "location", "github"].sort(),
    );
  });

  it("sends chosen style, font, size, parts, page limit and abstract only when set", () => {
    const ctx = makeCtx();
    let st = fresh(ctx);
    st = changeCitationStyle(st, "apa", ctx);
    st = changeBodyFont(st, "Libertinus Serif", ctx);
    st = changeBodySize(st, 11.5, ctx);
    st = togglePart(st, "list-of-figures", true, ctx);
    st = { ...st, answers: { ...st.answers, title: "T", due: "2027-02-14", pageLimit: 80, abstractGerman: true, location: "/tmp/x" } };
    const params = createParams(st.answers, ctx);
    expect(params).toMatchObject({
      citation_style: "apa",
      body_font: "Libertinus Serif",
      body_size: 11.5,
      parts: ["abstract", "list-of-figures", "declaration", "toc", "bibliography"],
      page_limit: 80,
      abstract_languages: ["en", "de"],
      due: "2027-02-14",
      location: "/tmp/x",
    });
  });

  it("before there is a title the preview uses the board's sample title", () => {
    const ctx = makeCtx();
    const st = fresh(ctx);
    expect(previewParams(st.answers, ctx)?.title).toBe("Title of your thesis");
    expect(previewParams({ ...st.answers, title: "When to Retrieve" }, ctx)?.title).toBe("When to Retrieve");
    expect(previewParams({ ...st.answers, language: "de" }, ctx)?.title).toBe("Titel Ihrer Arbeit");
    expect(sampleTitle("en")).toBe("Title of your thesis");
  });

  it("validates the title and template", () => {
    const ctx = makeCtx();
    const st = fresh(ctx);
    expect(titleError(st.answers)).toBe("Give your project a working title.");
    expect(titleError({ ...st.answers, title: "x".repeat(201) })).toBe("That title is a bit long. Keep it under 200 characters.");
    expect(titleError({ ...st.answers, title: "Okay" })).toBeNull();
  });

  it("parts toggle from the template defaults", () => {
    const ctx = makeCtx();
    let st = fresh(ctx);
    expect(answerChips(st, ctx).find((c) => c.key === "fonts")?.label).toBe("Computer Modern 11 pt");
    st = togglePart(st, "list-of-figures", true, ctx);
    expect(st.answers.parts).toEqual(["abstract", "list-of-figures", "declaration", "toc", "bibliography"]);
    st = togglePart(st, "list-of-figures", false, ctx);
    expect(st.answers.parts).toBeNull(); // back to the template's defaults
  });

  it("formats font, path and week hints", () => {
    expect(shortFontName("New Computer Modern")).toBe("Computer Modern");
    expect(shortFontName("Libertinus Serif")).toBe("Libertinus");
    expect(shortFontName("/Users/lena/Fonts/Charter.ttf")).toBe("Charter");
    expect(shortPath("~/Thesis")).toBe("~/Thesis");
    expect(shortPath("~/Research/2026/Reading Group/Thesis")).toBe("~/Research/…/Thesis");
    expect(weeksUntil("2027-02-14", new Date("2026-11-05T00:00:00Z"))).toBe(14);
    expect(weeksUntil("", new Date())).toBeNull();
  });

  it("an imported template's own parts, fixed style, abstract languages and sizes work without a built-in table", () => {
    const imported: TemplateInfo = {
      ...TEMPLATES[3]!,
      id: "imported-lab",
      variant: null,
      short_name: "Imported Lab",
      name: "Imported Lab",
      engine: "latex" as const,
      kinds: ["paper"],
      badge: "Imported",
    };
    const list = fonts(
      {
        typical: ["Libertinus Serif"],
        families: [],
        sizes: [10, 12],
        facts: {
          engine: "latex",
          kinds: ["paper"],
          parts: [
            { key: "abstract", label: "Abstract", default: true, toggle: true },
            { key: "toc", label: "Contents", default: true, toggle: false },
            { key: "dedication", label: "Dedication", default: false, toggle: true },
            { key: "bibliography", label: "References", default: true, toggle: false },
          ],
          always_parts: ["toc", "bibliography"],
          abstract_languages: ["en", "de"],
          typical_fonts: ["Libertinus Serif"],
          default_font: "Libertinus Serif",
          default_size: 12,
          fixed_font_reason: null,
          citation_styles: [],
          fixed_style: { id: "plainnat", name: "Lab Style", kind: "author-date" },
          sizes: [10, 12],
        },
      },
      "imported-lab",
    );
    const caps = capsFor(imported, list);
    const ctx: FlowContext = { ...makeCtx({ templates: [imported] }), caps: { [keyOf(imported)]: caps } };
    const st: AnswersState = {
      answers: {
        ...defaultAnswers(ctx, "latex", null),
        kind: "paper",
        templateId: "imported-lab",
        templateVariant: null,
        engine: "latex",
      },
      changed: {},
    };
    expect(visibleSteps(st.answers, ctx)).toEqual(["kind", "about", "engine", "template", "fonts", "where"]);
    expect(answerChips(st, ctx).find((c) => c.key === "cite")?.label).toBe("Lab Style · set by the template");
    let s2 = togglePart(st, "dedication", true, ctx);
    expect(s2.answers.parts).toEqual(["abstract", "dedication", "toc", "bibliography"]);
    s2 = togglePart(s2, "dedication", false, ctx);
    expect(s2.answers.parts).toBeNull();
    expect(answerChips(st, ctx).find((c) => c.key === "fonts")?.label).toBe("Libertinus 12 pt");
    const plainParams = createParams({ ...st.answers, title: "T" }, ctx);
    expect(plainParams).toMatchObject({ template_id: "imported-lab" });
    expect("body_font" in plainParams).toBe(false);
    expect("citation_style" in plainParams).toBe(false);
    // parts + abstract languages pass through when set
    const explicit = togglePart(st, "dedication", true, ctx);
    expect(createParams({ ...explicit.answers, title: "T", abstractGerman: true }, ctx)).toMatchObject({
      parts: ["abstract", "dedication", "toc", "bibliography"],
      abstract_languages: ["en", "de"],
    });
  });
});
