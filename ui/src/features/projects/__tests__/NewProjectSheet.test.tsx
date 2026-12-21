import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import type { CreateProjectParams } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { NewProjectSheet, openNewProjectSheet, resetTemplatesCacheForTests } from "../NewProjectSheet";
import {
  defaultLatexTemplateId,
  defaultTemplate,
  kindsFor,
  requiredComponents,
  templateKey,
  templatesForKind,
  validate,
} from "../newProjectForm";
import { openNewProject } from "../newProjectRequest";
import { bootstrapFixture, COUNTS, DEMO, LATEX_TEMPLATES, project, TEMPLATES } from "./fixtures";

const MATCH = {
  template_id: "uni-ms-thesis",
  label: "Münster template available",
  unofficial: true,
  disclaimer: "Community template, not endorsed by the University of Münster. Check your examination office's requirements.",
  university: "University of Münster",
};

describe("new project form logic", () => {
  it("offers Exposé only with the Münster match and picks the university template per kind", () => {
    expect(kindsFor(null)).not.toContain("expose");
    expect(kindsFor(MATCH)).toContain("expose");
    expect(defaultTemplate(TEMPLATES, "masters-thesis", MATCH)?.variant).toBe("master");
    expect(defaultTemplate(TEMPLATES, "expose", MATCH)?.variant).toBe("expose");
    expect(defaultTemplate(TEMPLATES, "paper", MATCH)?.id).toBe("plain-report");
    expect(defaultTemplate(TEMPLATES, "masters-thesis", null)?.variant).toBe("master"); // gallery "Default"
  });
  it("defaults to the LaTeX Thesis for theses and Blank LaTeX for papers", () => {
    expect(defaultTemplate(LATEX_TEMPLATES, "masters-thesis", null, "latex")?.id).toBe("latex-thesis");
    expect(defaultTemplate(LATEX_TEMPLATES, "seminar-report", null, "latex")?.id).toBe("latex-blank");
    expect(templatesForKind(LATEX_TEMPLATES, "paper", "latex").map((t) => t.id)).toEqual([
      "acl-paper",
      "ieee-conference",
      "latex-blank",
    ]);
    expect(defaultLatexTemplateId("masters-thesis")).toBe("latex-thesis");
    expect(defaultLatexTemplateId("paper")).toBe("latex-blank");
  });
  it("validates title and template", () => {
    const base = { title: "", kind: "masters-thesis" as const, engine: "typst" as const, field: "", due: "", language: "en" as const, location: null, github: null };
    expect(validate({ ...base, templateKey: templateKey(TEMPLATES[0]!) }, TEMPLATES).title).toBeTruthy();
    expect(validate({ ...base, title: "x", templateKey: templateKey(TEMPLATES[1]!) }, TEMPLATES).template).toBeTruthy();
    expect(validate({ ...base, title: "x", templateKey: templateKey(TEMPLATES[0]!) }, TEMPLATES)).toEqual({});
  });
  it("lists the components a template still needs", () => {
    expect(requiredComponents(TEMPLATES[0], true)).toEqual([]);
    expect(requiredComponents({ ...TEMPLATES[0]!, installed: false }, false)).toEqual(["typst-engine", "template:uni-ms-thesis"]);
    expect(requiredComponents({ ...TEMPLATES[3]!, installed: false }, true)).toEqual([]); // built-in
    expect(requiredComponents(LATEX_TEMPLATES[0], true, "latex", false)).toEqual(["tex"]);
    expect(requiredComponents(LATEX_TEMPLATES[0], true, "latex", true)).toEqual([]);
  });
});

describe("00C sheet", () => {
  let created: CreateProjectParams[];
  beforeEach(() => {
    created = [];
    setBootstrapForTests(bootstrapFixture());
    mockCommands({
      templates_list: () => TEMPLATES,
      templates_match_university: () => MATCH,
      projects_list: () => ({ projects: DEMO, counts: COUNTS }),
      projects_create: (a) => {
        created.push((a as { params: CreateProjectParams }).params);
        return project({ id: "new1", title: (a as { params: CreateProjectParams }).params.title });
      },
    });
  });
  afterEach(() => clearMocks());

  it("blocks ⌘↩ with an empty title, then creates with the profile defaults", async () => {
    render(() => <NewProjectSheet />);
    openNewProjectSheet();
    const title = await screen.findByRole("textbox", { name: "What’s the working title?" });
    await screen.findByText("Uni Münster"); // template default from templates_match_university
    expect(screen.getByRole("radio", { name: /Exposé/ })).toBeInTheDocument();
    expect(screen.getAllByText("Unofficial").length).toBeGreaterThan(0);

    fireEvent.keyDown(document, { key: "Enter", metaKey: true });
    expect(await screen.findByRole("alert")).toHaveTextContent("Give your project a working title.");
    expect(created).toHaveLength(0);

    fireEvent.input(title, { target: { value: "Adaptive Retrieval" } });
    fireEvent.keyDown(document, { key: "Enter", metaKey: true });
    await waitFor(() => expect(created).toHaveLength(1));
    expect(created[0]).toMatchObject({
      title: "Adaptive Retrieval",
      kind: "masters-thesis",
      engine: "typst",
      template_id: "uni-ms-thesis",
      template_variant: "master",
      field: "Computer Science",
      language: "en",
      due: null,
    });
    await waitFor(() => expect(router.current()).toMatchObject({ kind: "project", projectId: "new1", view: "manuscript" }));
  });

  it("takes the prefill from openNewProject (templates gallery) and follows the kind", async () => {
    render(() => <NewProjectSheet />);
    openNewProject({ templateId: "uni-ms-thesis", templateVariant: "bachelor", kind: "bachelors-thesis" });
    openNewProjectSheet();
    await screen.findByText("Uni Münster");
    expect(screen.getByRole("radio", { name: /Bachelor’s Thesis/ })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("25–60 pages · chapters")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: /^Paper$/ }));
    expect(screen.getByText("Plain Report")).toBeInTheDocument();
    fireEvent.input(screen.getByRole("textbox", { name: "What’s the working title?" }), { target: { value: "A paper" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(created.at(-1)).toMatchObject({ kind: "paper", template_id: "plain-report", template_variant: null }));
  });

  it("picks LaTeX, shows the inline install and creates with the LaTeX Thesis", async () => {
    resetTemplatesCacheForTests();
    mockCommands({
      templates_list: () => [...TEMPLATES.filter((t) => t.engine === "typst"), ...LATEX_TEMPLATES],
      templates_match_university: () => MATCH,
      projects_list: () => ({ projects: DEMO, counts: COUNTS }),
      latex_status: () => ({ managed: null, system: [], use_system: null, auto_install: true, disk_bytes: 0, download_bytes: 205 << 20 }),
      components_plan: () => ({
        items: [
          {
            id: "tex",
            label: "TeX Live",
            detail: "pdfLaTeX · XeLaTeX · LuaLaTeX · biber",
            version: "2026",
            installed_version: null,
            size: 205 << 20,
            installed_size: 544 << 20,
            state: { phase: "not-installed" },
          },
        ],
        download_size: 205 << 20,
        installed_size: 544 << 20,
        offline: false,
      }),
      components_install: () => null,
      projects_create: (a) => {
        created.push((a as { params: CreateProjectParams }).params);
        return project({ id: "new2", title: (a as { params: CreateProjectParams }).params.title });
      },
    });
    render(() => <NewProjectSheet />);
    openNewProjectSheet();
    await screen.findByText("Uni Münster");
    fireEvent.click(screen.getByRole("radio", { name: /^LaTeX/ }));
    expect(await screen.findByText("Downloading LaTeX")).toBeInTheDocument();
    expect(screen.getAllByText("LaTeX Thesis").length).toBeGreaterThan(0);
    fireEvent.input(screen.getByRole("textbox", { name: "What’s the working title?" }), { target: { value: "A LaTeX thesis" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() =>
      expect(created.at(-1)).toMatchObject({ engine: "latex", template_id: "latex-thesis", kind: "masters-thesis" }),
    );
  });

  it("renders Cancel as a shared secondary button", async () => {
    render(() => <NewProjectSheet />);
    openNewProjectSheet();
    await screen.findByText("Uni Münster");
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(cancel.className).toMatch(/secondary/);
    expect(cancel.className).not.toMatch(/plain/);
  });
});
