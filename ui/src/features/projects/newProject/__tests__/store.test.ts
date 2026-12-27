import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { registerAction } from "~/shell/actions";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture, LATEX_TEMPLATES, TEMPLATES } from "../../__tests__/fixtures";
import { openNewProject } from "../../newProjectRequest";
import {
  ensureNewProject,
  enterNewProject,
  flowAnswers,
  flowBack,
  flowNext,
  flowSource,
  flowStep,
  resetNewProjectForTests,
  setFlowTitle,
} from "../store";

const MATCH = {
  template_id: "uni-ms-thesis",
  label: "Münster template available",
  unofficial: true,
  disclaimer: "Community template.",
  university: "University of Münster",
};

const FONTS = {
  families: [],
  typical: ["New Computer Modern", "Libertinus Serif"],
  fixed: null,
  sizes: [10, 11, 12],
};

function handlers(created?: unknown[]) {
  return {
    templates_list: () => [...TEMPLATES.filter((t) => !t.coming_soon), ...LATEX_TEMPLATES],
    templates_match_university: () => MATCH,
    citations_styles: () => [],
    new_project_kinds: () => [],
    fonts_list: () => FONTS,
    new_project_default_engine: () => "typst",
    projects_create: (a: unknown) => {
      created?.push((a as { params: unknown }).params);
      return null;
    },
  };
}

describe("new project store", () => {
  beforeEach(() => {
    resetNewProjectForTests();
    setBootstrapForTests(bootstrapFixture());
    registerAction("project.new", () => {});
  });
  afterEach(() => {
    clearMocks();
    resetNewProjectForTests();
  });

  it("loads defaults from profile, the default-engine command and Settings", async () => {
    mockCommands(handlers());
    await ensureNewProject();
    expect(flowAnswers()).toMatchObject({
      kind: "masters-thesis",
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "master",
      field: "Computer Science",
      language: "en",
    });
    expect(flowStep()).toBe("kind");
  });

  it("uses the engine from newProjectDefaultEngine (last project or onboarding)", async () => {
    mockCommands({ ...handlers(), new_project_default_engine: () => "latex" });
    await ensureNewProject();
    expect(flowAnswers()?.engine).toBe("latex");
    expect(flowAnswers()?.templateId).toBe("latex-thesis");
  });

  it("keeps the answers and step after closing until the app quits", async () => {
    mockCommands(handlers());
    await ensureNewProject();
    setFlowTitle("When to Retrieve");
    flowNext(); // about
    expect(flowStep()).toBe("about");
    // closing and opening again: no reset, the view mounts and calls ensure again
    await ensureNewProject();
    expect(flowAnswers()?.title).toBe("When to Retrieve");
    expect(flowStep()).toBe("about");
    flowBack();
    expect(flowStep()).toBe("kind");
    // quitting clears the store
    resetNewProjectForTests();
    await ensureNewProject();
    expect(flowAnswers()?.title).toBe("");
    expect(flowStep()).toBe("kind");
  });

  it("applies prefill from the gallery at step 2", async () => {
    mockCommands(handlers());
    await ensureNewProject();
    openNewProject({
      kind: "bachelors-thesis",
      engine: "typst",
      templateId: "uni-ms-thesis",
      templateVariant: "bachelor",
      source: "Templates",
    });
    await enterNewProject();
    expect(flowStep()).toBe("about");
    expect(flowSource()).toBe("Templates");
    expect(flowAnswers()).toMatchObject({
      kind: "bachelors-thesis",
      templateId: "uni-ms-thesis",
      templateVariant: "bachelor",
    });
  });

  it("prefill from onboarding carries the GitHub binding and the LaTeX engine", async () => {
    mockCommands(handlers());
    openNewProject({
      kind: "masters-thesis",
      engine: "latex",
      templateId: "latex-thesis",
      templateVariant: "master",
      github: { remote: "https://github.com/lena/when-to-retrieve.git", private: true },
      source: "Onboarding",
    });
    await enterNewProject();
    expect(flowAnswers()).toMatchObject({
      engine: "latex",
      templateId: "latex-thesis",
      github: { remote: "https://github.com/lena/when-to-retrieve.git", private: true },
    });
    expect(flowStep()).toBe("about");
  });
});
