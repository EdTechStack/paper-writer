import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { CreateProjectParams, NewProjectPreview } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setReducedMotionOverride } from "~/design/motion";
import { registerAction } from "~/shell/actions";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture, DEMO, COUNTS, LATEX_TEMPLATES, project, TEMPLATES } from "../../__tests__/fixtures";
import { openNewProject } from "../../newProjectRequest";
import { resetInstallsForTests, seedInstallsForScreen } from "../installs";
import { NewProjectView } from "../NewProjectView";
import { resetPreviewForTests } from "../preview";
import { enterNewProject, ensureNewProject, flowAnswers, resetNewProjectForTests, seedNewProject } from "../store";

const dialogOpen = vi.fn();
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: (...args: unknown[]) => dialogOpen(...args) }));

const MATCH = {
  template_id: "uni-ms-thesis",
  label: "Münster template available",
  unofficial: true,
  disclaimer: "Community template.",
  university: "University of Münster",
};

const KINDS = [
  { kind: "masters-thesis", label: "Master's thesis", pages: "60–100 pages", contains: "Title page, abstract, chapters, declaration." },
  { kind: "bachelors-thesis", label: "Bachelor's thesis", pages: "30–60 pages", contains: "Title page, abstract, chapters, declaration." },
  { kind: "phd-dissertation", label: "PhD thesis", pages: "150–300 pages", contains: "Title page, abstract, parts and chapters, publications." },
  { kind: "paper", label: "Paper", pages: "6–12 pages", contains: "Title, abstract, two columns, references." },
  { kind: "seminar-report", label: "Seminar report", pages: "10–20 pages", contains: "Title page, sections, references." },
  { kind: "expose", label: "Exposé", pages: "3–10 pages", contains: "Question, method, schedule, references." },
];

const STYLES = [
  { id: "apa", name: "APA 7", typst_name: "apa", biblatex: { style: "apa", package: "biblatex-apa" }, kind: "author-date", page_wording: "labelled" },
  { id: "ieee", name: "IEEE", typst_name: "ieee", biblatex: { style: "ieee", package: "biblatex-ieee" }, kind: "numeric", page_wording: "labelled" },
  { id: "harvard-cite-them-right", name: "Harvard", typst_name: "harvard-cite-them-right", kind: "author-date", page_wording: "labelled" },
  { id: "chicago-author-date", name: "Chicago author-date", typst_name: "chicago-author-date", biblatex: { style: "chicago-authordate", package: "biblatex-chicago" }, kind: "author-date", page_wording: "labelled" },
  { id: "mla", name: "MLA 9", typst_name: "mla", biblatex: { style: "mla", package: "biblatex-mla" }, kind: "author-page", page_wording: "bare" },
  { id: "authoryear", name: "Author and year", biblatex: { style: "authoryear", package: null }, kind: "author-date", page_wording: "bare" },
];

function fonts() {
  return {
    families: [
      { name: "New Computer Modern", typical: true, bundled: true, in_project: false, installed: false, files: {} },
      { name: "Libertinus Serif", typical: true, bundled: true, in_project: false, installed: false, files: {} },
      { name: "Charter", typical: false, bundled: false, in_project: false, installed: true, files: { regular: "Charter.ttf" }, missing_faces: ["bold", "italic"] },
    ],
    typical: ["New Computer Modern", "Libertinus Serif"],
    fixed: null,
    sizes: [10, 11, 12],
    facts: null,
  };
}

const PARTS = [
  { key: "abstract", label: "Abstract", default: true, toggle: true },
  { key: "toc", label: "Contents", default: true, toggle: false },
  { key: "list-of-figures", label: "List of figures", default: false, toggle: true },
  { key: "list-of-tables", label: "List of tables", default: false, toggle: true },
  { key: "acknowledgements", label: "Acknowledgements", default: false, toggle: true },
  { key: "bibliography", label: "References", default: true, toggle: false },
  { key: "appendix", label: "Appendix", default: false, toggle: true },
  { key: "declaration", label: "Declaration of academic integrity", default: true, toggle: true },
];

function fontsFor(templateId: string | null) {
  const base = fonts();
  const latex = templateId === "latex-thesis" || templateId === "acl-paper" || templateId === "ieee-conference" || templateId === "latex-blank";
  const fixedStyle =
    templateId === "acl-paper"
      ? { id: "plainnat", name: "ACL", kind: "author-date" as const }
      : templateId === "ieee-conference"
        ? { id: "ieee", name: "IEEE", kind: "numeric" as const }
        : null;
  const hasParts = ["uni-ms-thesis", "plain-report", "latex-thesis"].includes(templateId ?? "");
  return {
    ...base,
    typical: latex ? ["Libertinus Serif"] : base.typical,
    families: base.families,
    sizes: latex ? [10, 11, 12] : base.sizes,
    facts: {
      engine: latex ? ("latex" as const) : ("typst" as const),
      kinds: [] as const,
      parts: hasParts
        ? templateId === "plain-report"
          ? PARTS.filter((p) => ["abstract", "toc", "list-of-figures", "list-of-tables", "bibliography", "appendix"].includes(p.key))
          : PARTS
        : [],
      always_parts: hasParts ? ["toc", "bibliography"] : [],
      abstract_languages: templateId === "uni-ms-thesis" ? ["en", "de"] : [],
      typical_fonts: latex ? ["Libertinus Serif"] : base.typical,
      default_font: latex ? null : base.typical[0]!,
      default_size: fixedStyle ? 10 : 11,
      fixed_font_reason: fixedStyle ? "pdfLaTeX" : null,
      citation_styles:
        templateId === "uni-ms-thesis" || templateId === "plain-report"
          ? ["ieee", "apa", "chicago-author-date"]
          : templateId === "latex-thesis"
            ? ["authoryear", "numeric", "alphabetic"]
            : [],
      fixed_style: fixedStyle,
      sizes: latex ? [10, 11, 12] : base.sizes,
    },
  };
}

const preview = (): NewProjectPreview => ({
  live: true,
  sample: true,
  pages: [
    { key: "title", label: "Title page", image: "data:image/png;base64,title" },
    { key: "contents", label: "Contents", image: "data:image/png;base64,contents" },
    { key: "chapter", label: "First chapter", image: "data:image/png;base64,chapter" },
    { key: "abstract", label: "Abstract", image: "data:image/png;base64,abstract" },
  ],
});

const created: CreateProjectParams[] = [];

function templates() {
  return [...TEMPLATES.filter((tpl) => !tpl.coming_soon), ...LATEX_TEMPLATES].map((tpl) => ({
    ...tpl,
    installed: true,
    kinds: tpl.id === "uni-ms-thesis" ? ["masters-thesis", "bachelors-thesis", "expose"] : tpl.kinds,
  }));
}

function handlers(over: Record<string, unknown> = {}) {
  return {
    templates_list: () => templates(),
    templates_match_university: () => MATCH,
    citations_styles: () => STYLES,
    citations_hint: () => "ieee",
    new_project_kinds: () => KINDS,
    fonts_list: (a: unknown) => fontsFor((a as { templateId?: string | null }).templateId ?? null),
    new_project_default_engine: () => "typst",
    new_project_preview: () => preview(),
    new_project_preview_close: () => null,
    components_plan: () => ({ items: [], download_size: 0, installed_size: 0, offline: false }),
    components_install: () => null,
    projects_list: () => ({ projects: DEMO, counts: COUNTS }),
    projects_create: (a: unknown) => {
      const params = (a as { params: CreateProjectParams }).params;
      created.push(params);
      return project({ id: "new1", title: params.title });
    },
    ...over,
  };
}

async function mount(routeToFlow = true) {
  if (routeToFlow) router.reset({ kind: "new-project" });
  const view = render(() => <NewProjectView />);
  await waitFor(() => expect(flowAnswers()).not.toBeNull());
  await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toBeInTheDocument());
  return view;
}

const pressEnter = () => fireEvent.keyDown(document.body, { key: "Enter" });
const pressModEnter = () => fireEvent.keyDown(window, { key: "Enter", metaKey: true });

describe("New Project route", () => {
  beforeAll(() => setReducedMotionOverride(true));

  beforeEach(() => {
    created.length = 0;
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    setBootstrapForTests(bootstrapFixture({ github: null }));
    mockCommands(handlers());
    registerAction("project.new", () => {
      router.navigate({ kind: "new-project" });
      void enterNewProject();
    });
  });

  afterEach(() => {
    cleanup();
    clearMocks();
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    router.reset({ kind: "home", filter: "all" });
  });

  it("walks the seven steps with ↩, skips 18J when the template sets the style, and shows six dots", async () => {
    await mount();
    expect(screen.getByRole("heading", { name: "What are you writing?" })).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "New project steps" })).toHaveAttribute("aria-valuemax", "7");

    pressEnter(); // about
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "When to Retrieve" } });
    pressEnter(); // engine
    await screen.findByRole("heading", { name: "How do you want to write?" });
    fireEvent.click(screen.getByRole("radio", { name: /^LaTeX/ }));
    pressEnter(); // template
    await screen.findByRole("heading", { name: "Which template?" });
    // LaTeX templates for a thesis: LaTeX Thesis only; switch kind to Paper for ACL Paper
    expect(screen.getByRole("radio", { name: /LaTeX Thesis/ })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Master’s thesis/ }));
    await screen.findByRole("heading", { name: "What are you writing?" });
    fireEvent.click(screen.getByRole("radio", { name: /^Paper/ }));
    pressEnter(); // about
    await screen.findByRole("heading", { name: "What is it about?" });
    pressEnter(); // engine
    await screen.findByRole("heading", { name: "How do you want to write?" });
    pressEnter(); // template
    await screen.findByRole("heading", { name: "Which template?" });
    fireEvent.click(screen.getByRole("radio", { name: /ACL Paper/ }));
    expect(screen.getByRole("progressbar", { name: "New project steps" })).toHaveAttribute("aria-valuemax", "6");
    pressEnter(); // fonts (cite left out)
    await screen.findByRole("heading", { name: "Which font, which parts?" });
    pressEnter(); // where
    await screen.findByRole("heading", { name: "Where is it kept?" });
    expect(screen.getByRole("progressbar", { name: "New project steps" })).toHaveAttribute("aria-valuenow", "6");
    expect(screen.getByRole("button", { name: /ACL · set by the template/ })).toBeInTheDocument();
  });

  it("⌘↩ from every step after the title creates, and gives the same project as clicking through", async () => {
    // click through
    const view = await mount();
    pressEnter(); // about
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "When to Retrieve" } });
    const headings = [
      "How do you want to write?",
      "Which template?",
      "Which font, which parts?",
      "How do you cite?",
      "Where is it kept?",
    ];
    for (const name of headings) {
      fireEvent.click(screen.getByRole("button", { name: "Continue" }));
      await screen.findByRole("heading", { name });
    }
    fireEvent.click(screen.getByRole("button", { name: /Create project/ }));
    await waitFor(() => expect(created).toHaveLength(1));
    const clicked = created[0]!;
    expect(clicked).toMatchObject({ title: "When to Retrieve", kind: "masters-thesis", template_id: "uni-ms-thesis" });
    view.unmount();
    cleanup();
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    router.reset({ kind: "home", filter: "all" });

    // ⌘↩ from about through where (title exists from step 2 on)
    for (const target of [0, 1, 2, 3, 4, 5]) {
      created.length = 0;
      resetNewProjectForTests();
      resetPreviewForTests();
      resetInstallsForTests();
      router.reset({ kind: "new-project" });
      const v = render(() => <NewProjectView />);
      // wait for the page to appear and settle
      await waitFor(() => expect(flowAnswers()).not.toBeNull());
      await screen.findByRole("heading", { name: "What are you writing?" });
      await ensureNewProject();
      pressEnter(); // about
      await screen.findByRole("heading", { name: "What is it about?" });
      fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "When to Retrieve" } });
      const order = ["What is it about?", "How do you want to write?", "Which template?", "Which font, which parts?", "How do you cite?", "Where is it kept?"];
      for (let i = 0; i < target; i++) {
        pressEnter();
        await screen.findByRole("heading", { name: order[i + 1]! });
      }
      await screen.findByRole("heading", { name: order[target]! });
      pressModEnter();
      await waitFor(() => expect(created).toHaveLength(1), { timeout: 4000 });
      expect(created[0]).toEqual(clicked);
      v.unmount();
      cleanup();
    }
  });

  it("a title only and ⌘↩ sends exactly today's params (nothing extra set)", async () => {
    await mount();
    pressEnter();
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "When to Retrieve" } });
    pressModEnter();
    await waitFor(() => expect(created).toHaveLength(1));
    expect(created[0]).toEqual({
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
  });

  it("starts at step 2 with the gallery prefill and with onboarding's prefill", async () => {
    await mount();
    openNewProject({
      kind: "bachelors-thesis",
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "bachelor",
      source: "Templates",
    });
    await screen.findByRole("heading", { name: "What is it about?" });
    expect(screen.getByText("From Templates: kind, Typst and template are set, so you start here.")).toBeInTheDocument();
    expect(flowAnswers()).toMatchObject({
      kind: "bachelors-thesis",
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "bachelor",
    });

    cleanup();
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    router.reset({ kind: "new-project" });
    render(() => <NewProjectView />);
    await waitFor(() => expect(flowAnswers()).not.toBeNull());
    openNewProject({
      kind: "masters-thesis",
      engine: "latex",
      templateId: "latex-thesis",
      templateVariant: null,
      github: { remote: "https://github.com/lena/when-to-retrieve.git", private: true },
      source: "Onboarding",
    });
    await screen.findByRole("heading", { name: "What is it about?" });
    expect(flowAnswers()).toMatchObject({
      engine: "latex",
      templateId: "latex-thesis",
      github: { remote: "https://github.com/lena/when-to-retrieve.git", private: true },
    });
  });

  it("keeps all answers when the flow is closed and opened again (until the app quits)", async () => {
    const first = await mount();
    pressEnter();
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "Keep me" } });
    fireEvent.keyDown(document.body, { key: "Escape" });
    await waitFor(() => expect(router.current().kind).toBe("home"));
    first.unmount();
    cleanup();
    router.reset({ kind: "new-project" });
    render(() => <NewProjectView />);
    await screen.findByRole("heading", { name: "What is it about?" });
    expect(screen.getByRole("textbox", { name: "Working title" })).toHaveValue("Keep me");
  });

  it("offline: LaTeX is not downloaded yet, last step says so, preview stays ready-made", async () => {
    mockCommands(
      handlers({
        new_project_preview: () => ({
          live: false,
          sample: true,
          pages: [{ key: "template", label: "Template preview", image: "data:image/png;base64,t" }],
          reason: "latex",
        }),
      }),
    );
    await mount();
    await ensureNewProject();
    seedInstallsForScreen({ tex: { status: "offline", bytes: 0, total: 206_000_000 } });
    seedNewProject({
      step: "where",
      answers: {
        title: "When to Retrieve",
        engine: "latex",
        templateId: "latex-thesis",
        templateVariant: null,
        citationStyle: null,
      },
    });
    await screen.findByRole("heading", { name: "Where is it kept?" });
    expect(await screen.findByText("LaTeX is not downloaded yet")).toBeInTheDocument();
    expect(await screen.findByText("With LaTeX the page does not change while you choose.")).toBeInTheDocument();
    expect(screen.queryByText("Everything is installed. Your project opens right away.")).toBeNull();
  });

  it("wrong font file: a non-font file is refused and the old font stays", async () => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step: "fonts", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Which font, which parts?" });
    // 1. wrong extension straight from the file picker
    dialogOpen.mockResolvedValueOnce("/tmp/paper.pdf");
    fireEvent.click(screen.getByRole("button", { name: /Choose another font/ }));
    await screen.findByRole("option", { name: "Charter" });
    fireEvent.click(screen.getByRole("button", { name: /Add a font file/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("This file is not a font. Choose a .ttf or .otf file.");
    expect(flowAnswers()?.bodyFont).toBeNull();

    // 2. a .ttf that is not a font: the preview backend refuses it and the old font stays
    const sentFonts: Array<string | null> = [];
    mockCommands(
      handlers({
        new_project_preview: (a: unknown) => {
          const p = (a as { params: CreateProjectParams }).params;
          sentFonts.push(p.body_font ?? null);
          if (p.body_font && p.body_font.endsWith(".ttf")) {
            throw { kind: "Invalid", message: "This file is not a font", detail: "new-project:font-not-a-font" };
          }
          return preview();
        },
      }),
    );
    dialogOpen.mockResolvedValueOnce("/tmp/bad.ttf");
    fireEvent.click(screen.getByRole("button", { name: /Choose another font/ }));
    await screen.findByRole("option", { name: "Charter" });
    fireEvent.click(screen.getByRole("button", { name: /Add a font file/ }));
    await waitFor(() => expect(sentFonts).toContain("/tmp/bad.ttf"), { timeout: 4000 });
    await waitFor(() => expect(flowAnswers()?.bodyFont ?? null).toBeNull(), { timeout: 4000 });
    expect(screen.getByRole("alert")).toHaveTextContent("This file is not a font. Choose a .ttf or .otf file.");
  });
});
