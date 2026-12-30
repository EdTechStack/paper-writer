import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { registerAction } from "~/shell/actions";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture, LATEX_TEMPLATES, TEMPLATES } from "../../__tests__/fixtures";
import { openNewProject } from "../../newProjectRequest";
import { ensureInstalled, flowInstalls, resetInstallsForTests } from "../installs";
import {
  CREATE_CODE,
  ensureNewProject,
  enterNewProject,
  flowAnswers,
  flowBack,
  flowCtx,
  flowNext,
  flowSource,
  flowStep,
  resetNewProjectForTests,
  setFlowBackup,
  setFlowTitle,
  stepForCreateError,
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
  facts: {
    engine: "typst" as const,
    kinds: ["masters-thesis" as const],
    parts: [
      { key: "abstract", label: "Abstract", default: true, toggle: true },
      { key: "toc", label: "Contents", default: true, toggle: false },
      { key: "bibliography", label: "References", default: true, toggle: false },
    ],
    always_parts: ["toc", "bibliography"],
    abstract_languages: ["en", "de"],
    typical_fonts: ["New Computer Modern", "Libertinus Serif"],
    default_font: "New Computer Modern",
    default_size: 11,
    fixed_font_reason: null,
    citation_styles: ["ieee", "apa"],
    fixed_style: null,
    sizes: [10, 11, 12],
  },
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
    resetInstallsForTests();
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

  it("starts with the engine and backup choice from Settings › New projects, and follows a later change", async () => {
    const settings = (backup: boolean) =>
      setBootstrapForTests(bootstrapFixture({ settings: { general: { new_project_backup: backup } } }));
    settings(false);
    mockCommands({ ...handlers(), new_project_default_engine: () => "latex" });
    await ensureNewProject();
    expect(flowAnswers()).toMatchObject({ engine: "latex", backup: false });

    // Changed in Settings while the flow still stands on its first question.
    settings(true);
    mockCommands(handlers());
    await ensureNewProject();
    expect(flowAnswers()).toMatchObject({ engine: "typst", backup: true });

    // Own answers stay: a later step keeps the engine, a flipped switch keeps the backup.
    flowNext();
    setFlowBackup(false);
    mockCommands({ ...handlers(), new_project_default_engine: () => "latex" });
    await ensureNewProject();
    expect(flowAnswers()).toMatchObject({ engine: "typst", backup: false });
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

  it("refreshes templates, fonts, profile and Settings at every opening, keeps answers and refits", async () => {
    let list = [...TEMPLATES.filter((t) => !t.coming_soon), ...LATEX_TEMPLATES];
    mockCommands({
      ...handlers(),
      templates_list: () => list,
    });
    await ensureNewProject();
    setFlowTitle("Keep me");
    flowNext();
    expect(flowStep()).toBe("about");

    // a new template list and a changed profile arrive before the next opening
    list = list.map((tpl) => ({ ...tpl, short_name: `${tpl.short_name} 2` }));
    setBootstrapForTests(
      bootstrapFixture({
        profile: { name: "Lena Hoffmann", field: "History", degree: "master", writing_language: "english" },
      }),
    );
    await ensureNewProject();
    expect(flowCtx()?.templates[0]?.short_name).toContain(" 2");
    expect(flowCtx()?.profile.field).toBe("History");
    expect(flowAnswers()?.title).toBe("Keep me");
    expect(flowAnswers()?.field).toBe("History");
    expect(flowStep()).toBe("about");
  });

  it("tries a failed or offline download again at the next opening", async () => {
    let plans = 0;
    mockCommands({
      ...handlers(),
      new_project_default_engine: () => "typst",
      components_plan: () => {
        plans++;
        return {
          items: [
            {
              id: "typst-engine",
              label: "Typst",
              detail: null,
              version: "0.15.1",
              installed_version: null,
              size: 10,
              installed_size: 10,
              bundled: false,
              state: { phase: "not-installed" },
            },
          ],
          download_size: 10,
          installed_size: 10,
          offline: true,
        };
      },
    });
    await ensureNewProject();
    await ensureInstalled(["typst-engine"]);
    expect(flowInstalls()["typst-engine"]?.status).toBe("offline");
    expect(plans).toBe(1);
    await ensureNewProject();
    await new Promise((r) => setTimeout(r, 20));
    expect(plans).toBeGreaterThanOrEqual(2);
  });

  it("maps create/preview error codes to the step they belong to", async () => {
    mockCommands(handlers());
    await ensureNewProject();
    const a = flowAnswers()!;
    const c = flowCtx()!;
    expect(stepForCreateError(CREATE_CODE.FONT_NOT_FONT, a, c)).toBe("fonts");
    expect(stepForCreateError(CREATE_CODE.STYLE_ENGINE, a, c)).toBe("cite");
    expect(stepForCreateError(CREATE_CODE.PAGE_LIMIT, a, c)).toBe("about");
    expect(stepForCreateError(CREATE_CODE.TEMPLATE_MISSING, a, c)).toBe("template");
  });
});
