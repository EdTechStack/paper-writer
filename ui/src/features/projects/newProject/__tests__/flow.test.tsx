import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import type { CreateProjectParams, NewProjectPreview } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setReducedMotionOverride } from "~/design/motion";
import { registerAction } from "~/shell/actions";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture, DEMO, COUNTS, LATEX_TEMPLATES, project, TEMPLATES, TYPST_BLANK } from "../../__tests__/fixtures";
import { openNewProject } from "../../newProjectRequest";
import type { Answers, StepId } from "../model";
import {
  ensureInstalled,
  freezeInstalls,
  installOf,
  resetInstallsForTests,
  retryInstalled,
  seedInstallsForScreen,
  setInstallPhaseForTests,
} from "../installs";
import { NewProjectView } from "../NewProjectView";
import { resetPreviewForTests } from "../preview";
import {
  enterNewProject,
  ensureNewProject,
  flowAnswers,
  goToFlowStep,
  resetNewProjectForTests,
  seedNewProject,
  setFlowBackup,
} from "../store";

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
      { name: "Georgia", typical: false, bundled: false, in_project: false, installed: true, files: { regular: "Georgia.ttf" } },
    ],
    typical: ["New Computer Modern", "Libertinus Serif"],
    fixed: null,
    sizes: [10, 11, 11.5, 12],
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
    sizes: base.sizes,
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
      sizes: base.sizes,
    },
  };
}

const preview = (): NewProjectPreview => ({
  live: true,
  building: false,
  pages: ["a", "b", "c", "d"].map((hash) => ({ hash, width_pt: 595.28, height_pt: 841.89 })),
  marks: [
    { key: "title", page: 0 },
    { key: "abstract", page: 1 },
    { key: "contents", page: 2 },
    { key: "chapter", page: 3 },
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
    citations_check_style_file: () => ({ id: "styles/uni.csl", name: "Uni Style", path: "styles/uni.csl" }),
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
    goToFlowStep("kind");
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
    await waitFor(() => expect(flowAnswers()).toBeNull());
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
          building: false,
          pages: [{ hash: "t", width_pt: 595.28, height_pt: 841.89 }],
          marks: [{ key: "title", page: 0 }],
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
    expect(await screen.findByText("They follow your choices as soon as LaTeX is installed.")).toBeInTheDocument();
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

  it("an own .csl style is only an answer, checked, stays, and is dropped for LaTeX", async () => {
    await mount();
    pressEnter(); // about
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "When to Retrieve" } });
    for (const name of ["How do you want to write?", "Which template?", "Which font, which parts?", "How do you cite?"]) {
      pressEnter();
      await screen.findByRole("heading", { name });
    }
    dialogOpen.mockResolvedValueOnce("/tmp/uni-style.csl");
    fireEvent.click(screen.getByRole("button", { name: /Add your university’s style file/ }));
    const ownRow = await screen.findByRole("radio", { name: /Uni Style/ });
    expect(ownRow).toHaveAttribute("aria-checked", "true");
    expect(flowAnswers()).toMatchObject({
      citationStyle: "/tmp/uni-style.csl",
      ownStyle: { path: "/tmp/uni-style.csl", title: "Uni Style", rel: "styles/uni.csl" },
    });

    // bad file: clear message, old choice stays
    mockCommands(
      handlers({
        citations_check_style_file: () => {
          throw { kind: "Invalid", message: "This file is not a CSL style", detail: "csl:not-style" };
        },
      }),
    );
    dialogOpen.mockResolvedValueOnce("/tmp/bad.csl");
    fireEvent.click(screen.getByRole("button", { name: /Add your university’s style file/ }));
    expect(await screen.findByText("This file can’t be used")).toBeInTheDocument();
    expect(screen.getByText("This is not a style file.")).toBeInTheDocument();
    expect(flowAnswers()?.ownStyle?.title).toBe("Uni Style");

    // row stays when going back and forward
    goToFlowStep("template");
    await screen.findByRole("heading", { name: "Which template?" });
    goToFlowStep("cite");
    await screen.findByRole("heading", { name: "How do you cite?" });
    expect(await screen.findByRole("radio", { name: /Uni Style/ })).toHaveAttribute("aria-checked", "true");

    // switching to LaTeX drops it
    goToFlowStep("engine");
    await screen.findByRole("heading", { name: "How do you want to write?" });
    fireEvent.click(screen.getByRole("radio", { name: /^LaTeX/ }));
    await waitFor(() => expect(flowAnswers()?.ownStyle ?? null).toBeNull());
    expect(flowAnswers()?.citationStyle ?? null).toBeNull();
  });

  it("where: without GitHub or backup off the rows tell the truth", async () => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step: "where", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Where is it kept?" });
    expect(screen.queryByText("What is backed up")).toBeNull();
    expect(screen.queryByText(/the copy on GitHub/)).toBeNull();
    expect(screen.getByText(/Only you can see the folder on this Mac/)).toBeInTheDocument();
  });

  it("where: GitHub connected but backup off hides what would be backed up", async () => {
    cleanup();
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    setBootstrapForTests(
      bootstrapFixture({
        github: { login: "lena", name: "Lena", avatar_url: null, needs_reconnect: false },
      }),
    );
    router.reset({ kind: "new-project" });
    render(() => <NewProjectView />);
    await waitFor(() => expect(flowAnswers()).not.toBeNull());
    await ensureNewProject();
    seedNewProject({ step: "where", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Where is it kept?" });
    setFlowBackup(false);
    await waitFor(() => expect(screen.queryByText("What is backed up")).toBeNull());
    expect(screen.queryByText(/the copy on GitHub/)).toBeNull();
  });

  it("where: Typst missing with no install state yet does not say all is ready", async () => {
    cleanup();
    resetNewProjectForTests();
    resetPreviewForTests();
    resetInstallsForTests();
    freezeInstalls();
    setBootstrapForTests(
      bootstrapFixture({
        github: null,
        components: { components: [], latest_typst: "0.15.1", typst_ready: false, offline: false },
      }),
    );
    router.reset({ kind: "new-project" });
    render(() => <NewProjectView />);
    await waitFor(() => expect(flowAnswers()).not.toBeNull());
    await ensureNewProject();
    seedNewProject({ step: "where", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Where is it kept?" });
    expect(screen.queryByText("Everything is installed. Your project opens right away.")).toBeNull();
  });

  it("size: a typed size the template cannot do is shown as really used with a reason; 11.5 is accepted", async () => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step: "fonts", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Which font, which parts?" });
    const input = screen.getByRole("spinbutton", { name: "Body size" });
    fireEvent.input(input, { target: { value: "11.3" } });
    expect(flowAnswers()?.bodySize ?? null).toBeNull();
    fireEvent.blur(input);
    expect(await screen.findByText("This template allows 10, 11, 11.5 or 12 pt.")).toBeInTheDocument();
    expect(input).toHaveValue(11);
    fireEvent.input(input, { target: { value: "11.5" } });
    expect(flowAnswers()?.bodySize).toBe(11.5);
    // custom size: no quick choice is checked, but one still has the tab stop
    expect(screen.getByRole("radio", { name: /^Ag 11 pt$/ })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("radio", { name: /^Ag 10 pt$/ })).toHaveProperty("tabIndex", 0);
  });

  it("fonts and quick sizes move by arrow keys and the font list announces its active row", async () => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step: "fonts", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "Which font, which parts?" });
    const firstFont = screen.getByRole("radio", { name: /New Computer Modern/ });
    expect(firstFont).toHaveProperty("tabIndex", 0);
    fireEvent.keyDown(firstFont, { key: "ArrowDown" });
    await waitFor(() => expect(flowAnswers()?.bodyFont).toBe("Libertinus Serif"));
    expect(screen.getByRole("radio", { name: /Libertinus Serif/ })).toHaveProperty("tabIndex", 0);

    const quick11 = screen.getByRole("radio", { name: /Ag 11 pt/ });
    fireEvent.keyDown(quick11, { key: "ArrowRight" });
    await waitFor(() => expect(flowAnswers()?.bodySize).toBe(12));

    fireEvent.click(screen.getByRole("button", { name: /Choose another font/ }));
    const search = await screen.findByRole("combobox", { name: "Search fonts" });
    expect(search).toHaveAttribute("aria-activedescendant", "np-font-opt-0");
    fireEvent.keyDown(search, { key: "ArrowDown" });
    await waitFor(() => expect(search).toHaveAttribute("aria-activedescendant", "np-font-opt-1"));
    expect(screen.getByRole("option", { name: "Georgia" })).toHaveAttribute("aria-selected", "true");
  });

  it("finishing a download refreshes the context and asks the preview again", async () => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step: "kind", answers: { title: "" } });
    let templatesCalls = 0;
    let previewCalls = 0;
    mockCommands(
      handlers({
        templates_list: () => {
          templatesCalls++;
          return templates();
        },
        new_project_preview: () => {
          previewCalls++;
          return preview();
        },
      }),
    );
    const templatesBefore = templatesCalls;
    const previewBefore = previewCalls;
    setInstallPhaseForTests("typst-engine", { status: "installed", bytes: 0, total: 0 });
    await waitFor(() => expect(previewCalls).toBeGreaterThan(previewBefore), { timeout: 3000 });
    expect(templatesCalls).toBeGreaterThan(templatesBefore);
  });

  it("offers Blank Typst for a paper, without parts, and creates with it", async () => {
    mockCommands(handlers({ templates_list: () => [...templates(), TYPST_BLANK] }));
    await mount();
    fireEvent.click(screen.getByRole("radio", { name: /^Paper/ }));
    goToFlowStep("about");
    fireEvent.input(await screen.findByRole("textbox", { name: "Working title" }), { target: { value: "One page" } });
    goToFlowStep("template");
    await screen.findByRole("heading", { name: "Which template?" });
    fireEvent.click(screen.getByRole("radio", { name: /Blank Typst/ }));
    await waitFor(() => expect(flowAnswers()?.templateId).toBe("typst-blank"));
    pressModEnter();
    await waitFor(() => expect(created).toHaveLength(1));
    expect(created[0]).toMatchObject({ kind: "paper", engine: "typst", template_id: "typst-blank", template_variant: null });
  });

  it("a prefill without a template keeps the chosen template", async () => {
    await mount();
    pressEnter(); // about
    await screen.findByRole("heading", { name: "What is it about?" });
    fireEvent.input(screen.getByRole("textbox", { name: "Working title" }), { target: { value: "A title" } });
    pressEnter(); // engine
    await screen.findByRole("heading", { name: "How do you want to write?" });
    pressEnter(); // template
    await screen.findByRole("heading", { name: "Which template?" });
    fireEvent.click(screen.getByRole("radio", { name: /Plain Report/ }));
    await waitFor(() => expect(flowAnswers()?.templateId).toBe("plain-report"));
    openNewProject({ title: "Kept title" });
    await waitFor(() => expect(flowAnswers()?.title).toBe("Kept title"));
    expect(flowAnswers()?.templateId).toBe("plain-report");
  });

  it("the right side never repeats the answers and shows the same page for both engines", async () => {
    await mount();
    const right = () => document.querySelector<HTMLElement>(`[data-live-page]`)!;
    const steps: [StepId, string][] = [
      ["kind", "What are you writing?"],
      ["about", "What is it about?"],
      ["template", "Which template?"],
      ["fonts", "Which font, which parts?"],
      ["cite", "How do you cite?"],
      ["where", "Where is it kept?"],
    ];
    for (const [step, heading] of steps) {
      goToFlowStep(step);
      await screen.findByRole("heading", { name: heading });
      await waitFor(() => expect(right().dataset.step).toBe(step));
      expect(right().textContent).not.toMatch(/Typst|Computer Modern|English|Master’s thesis/);
      const viewer = right().querySelector("[data-sample-viewer]");
      expect(!!viewer).toBe(step === "template" || step === "fonts");
      if (viewer) await waitFor(() => expect(within(viewer as HTMLElement).getByRole("toolbar", { name: "Pages" })).toHaveTextContent("/ 4"));
    }
    goToFlowStep("engine");
    await screen.findByRole("heading", { name: "How do you want to write?" });
    await waitFor(() => expect(right().dataset.step).toBe("engine"));
    const picture = () => right().querySelector<HTMLImageElement>("[data-engine-page]")!.src;
    const typst = picture();
    fireEvent.click(screen.getByRole("radio", { name: /^LaTeX/ }));
    await waitFor(() => expect(flowAnswers()?.engine).toBe("latex"));
    expect(picture()).toBe(typst);
  });

  const openStep = async (step: StepId, heading: string, answers: Partial<Answers> = {}) => {
    await mount();
    await ensureNewProject();
    seedNewProject({ step, answers: { title: "When to Retrieve", ...answers } });
    await screen.findByRole("heading", { name: heading });
  };
  const componentRow = (id: string, state: unknown) => ({
    id, label: id, detail: null, version: "1", installed_version: null, size: 10, installed_size: 10, bundled: false, state,
  });
  const plan = (row: unknown, over: Record<string, unknown> = {}) => ({
    items: [row], download_size: 10, installed_size: 10, offline: false, ...over,
  });

  it("an answer never moves the focus: typing in Page limit stays there", async () => {
    await openStep("about", "What is it about?");
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Working title" })).toHaveFocus());
    const limit = screen.getByRole("spinbutton", { name: /Page limit/ });
    limit.focus();
    fireEvent.input(limit, { target: { value: "8" } });
    await new Promise((r) => setTimeout(r, 20));
    expect(limit).toHaveFocus();
  });

  it("page limit: 0 means none, and the field never shows a number that is not used", async () => {
    await openStep("about", "What is it about?", { pageLimit: 80 });
    const limit = screen.getByRole<HTMLInputElement>("spinbutton", { name: /Page limit/ });
    fireEvent.input(limit, { target: { value: "12345" } });
    expect(limit.value).toBe("80");
    fireEvent.input(limit, { target: { value: "0" } });
    expect(limit.value).toBe("");
    expect(flowAnswers()?.pageLimit).toBeNull();
  });

  it("↩ on the focused, chosen card continues; on the last step it creates", async () => {
    await mount();
    await waitFor(() => expect(screen.getByRole("radio", { name: /^Master’s thesis/ })).toHaveFocus());
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    await screen.findByRole("heading", { name: "What is it about?" });
    seedNewProject({ step: "cite", answers: { title: "When to Retrieve" } });
    await screen.findByRole("heading", { name: "How do you cite?" });
    await waitFor(() => expect(document.activeElement).toHaveAttribute("role", "radio"));
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    await screen.findByRole("heading", { name: "Where is it kept?" });
    await waitFor(() => expect(screen.getByRole("heading", { name: "Where is it kept?" })).toHaveFocus());
    fireEvent.keyDown(document.activeElement!, { key: "Enter" });
    await waitFor(() => expect(created).toHaveLength(1));
  });

  it("a second ⌘↩ while the project opens does not create it twice", async () => {
    let release = () => {};
    await openStep("where", "Where is it kept?");
    mockCommands(
      handlers({ projects_list: () => new Promise((r) => (release = () => r({ projects: DEMO, counts: COUNTS }))) }),
    );
    pressModEnter();
    await waitFor(() => expect(created).toHaveLength(1));
    await new Promise((r) => setTimeout(r, 20));
    pressModEnter();
    await new Promise((r) => setTimeout(r, 20));
    expect(created).toHaveLength(1);
    release();
    await waitFor(() => expect(router.current().kind).toBe("project"));
  });

  it("offline without the downloaded template still creates", async () => {
    mockCommands(handlers({ templates_list: () => templates().map((tpl) => ({ ...tpl, installed: false })) }));
    await openStep("where", "Where is it kept?");
    setInstallPhaseForTests("template:uni-ms-thesis", { status: "offline", bytes: 0, total: 10 });
    pressModEnter();
    await waitFor(() => expect(created).toHaveLength(1));
  });

  it("an own TeX installation starts no LaTeX download", async () => {
    const asked: string[][] = [];
    mockCommands(
      handlers({
        latex_status: () => ({ managed: null, system: [], use_system: "/Library/TeX/texbin", auto_install: true, disk_bytes: 0, download_bytes: null, pinned_by: [] }),
        components_plan: (a: unknown) => {
          asked.push((a as { ids: string[] }).ids);
          return { items: [], download_size: 0, installed_size: 0, offline: false };
        },
      }),
    );
    await openStep("where", "Where is it kept?", { engine: "latex", templateId: "latex-thesis", templateVariant: null });
    expect(await screen.findByText("Everything is installed. Your project opens right away.")).toBeInTheDocument();
    expect(asked.flat()).not.toContain("tex");
  });

  it("Try Again after a failed download asks for the download again", async () => {
    let installsAsked = 0;
    mockCommands(
      handlers({
        components_plan: () => plan(componentRow("tex", { phase: "failed", reason: "Connection lost" })),
        components_install: () => {
          installsAsked++;
          return null;
        },
      }),
    );
    retryInstalled("tex");
    await waitFor(() => expect(installsAsked).toBe(1));
  });

  it("follows a download that another place started until it is installed", async () => {
    let state: unknown = { phase: "downloading", bytes: 4, total: 10 };
    mockCommands(handlers({ components_plan: () => plan(componentRow("tex", state)) }));
    await ensureInstalled(["tex"]);
    expect(installOf("tex")).toMatchObject({ status: "downloading", bytes: 4, total: 10 });
    state = { phase: "installed" };
    await waitFor(() => expect(installOf("tex")?.status).toBe("installed"), { timeout: 3000 });
  });

  it("a Create error goes away with the next answer or step", async () => {
    mockCommands(
      handlers({
        projects_create: () => {
          throw { kind: "Invalid", message: "Font is not installed", detail: "new-project:font-not-found" };
        },
      }),
    );
    await openStep("where", "Where is it kept?");
    pressModEnter();
    await screen.findByRole("heading", { name: "Which font, which parts?" });
    expect(await screen.findByText("Font is not installed")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await screen.findByRole("heading", { name: "How do you cite?" });
    expect(screen.queryByText("Font is not installed")).toBeNull();
  });

  it("the style file buttons work with the keyboard and Choose another file… opens the dialog", async () => {
    mockCommands(
      handlers({
        citations_check_style_file: () => {
          throw { kind: "Invalid", message: "This file is not a CSL style", detail: "csl:not-style" };
        },
      }),
    );
    await openStep("cite", "How do you cite?");
    const add = screen.getByRole("button", { name: /Add your university’s style file/ });
    // Not prevented = the browser turns the key into a click on the button.
    expect(fireEvent.keyDown(add, { key: "Enter" })).toBe(true);
    dialogOpen.mockResolvedValueOnce("/tmp/bad.csl");
    fireEvent.click(add);
    const again = await screen.findByRole("button", { name: /Choose another file/ });
    dialogOpen.mockClear();
    dialogOpen.mockResolvedValueOnce(null);
    fireEvent.click(again);
    await waitFor(() => expect(dialogOpen).toHaveBeenCalledTimes(1));
  });

  it("where: shows the folder the app will really make", async () => {
    mockCommands(handlers({ new_project_folder: () => "when-to-retrieve-2" }));
    await openStep("where", "Where is it kept?");
    expect(await screen.findByText("~/Thesis/when-to-retrieve-2")).toBeInTheDocument();
  });
});
