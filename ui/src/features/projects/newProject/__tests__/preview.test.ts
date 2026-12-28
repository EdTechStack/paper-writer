import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import type { CreateProjectParams, NewProjectPreview, NewProjectPreviewPage, NewProjectPreviewReason } from "~/ipc/client";
import { bootstrapFixture, LATEX_TEMPLATES, TEMPLATES } from "../../__tests__/fixtures";
import { choosePreviewPages } from "../PreviewPanel";
import { closePreview, flowPreview, flowPreviewError, flowPreviewLoading, refreshPreview, resetPreviewForTests, flowPreviewVersion } from "../preview";
import { ensureNewProject, resetNewProjectForTests, setFlowKind } from "../store";

const MATCH = { template_id: "uni-ms-thesis", label: "Münster", unofficial: true, disclaimer: "", university: "University of Münster" };
const FONTS = {
  families: [],
  typical: ["New Computer Modern"],
  fixed: null,
  sizes: [10, 11, 12],
  facts: {
    engine: "typst" as const,
    kinds: ["masters-thesis" as const],
    parts: [{ key: "abstract", label: "Abstract", default: true, toggle: true }],
    always_parts: ["toc", "bibliography"],
    abstract_languages: [],
    typical_fonts: ["New Computer Modern"],
    default_font: "New Computer Modern",
    default_size: 11,
    fixed_font_reason: null,
    citation_styles: ["ieee", "apa"],
    fixed_style: null,
    sizes: [10, 11, 12],
  },
};
const page = (key: string, label: string): NewProjectPreviewPage => ({ key, label, image: `data:image/png;base64,${key}` });
const live = (pages: NewProjectPreviewPage[]): NewProjectPreview => ({ live: true, sample: true, pages });
const ready = (reason: NewProjectPreviewReason): NewProjectPreview => ({
  live: false,
  sample: true,
  pages: [page("template", "Template preview")],
  reason,
});

const baseHandlers = {
  templates_list: () => [...TEMPLATES.filter((t) => !t.coming_soon), ...LATEX_TEMPLATES],
  templates_match_university: () => MATCH,
  citations_styles: () => [],
  new_project_kinds: () => [],
  fonts_list: () => FONTS,
  new_project_default_engine: () => "typst",
};

describe("preview lifecycle", () => {
  beforeEach(async () => {
    resetNewProjectForTests();
    resetPreviewForTests();
    setBootstrapForTests(bootstrapFixture());
    mockCommands(baseHandlers);
    await ensureNewProject();
  });
  afterEach(() => {
    clearMocks();
    resetNewProjectForTests();
    resetPreviewForTests();
  });

  it("asks for the current answers with the sample title before there is one", async () => {
    const sent: CreateProjectParams[] = [];
    mockCommands({
      ...baseHandlers,
      new_project_preview: (args) => {
        sent.push((args as { params: CreateProjectParams }).params);
        return live([page("title", "Title page")]);
      },
    });
    await refreshPreview();
    expect(sent[0]).toMatchObject({
      title: "Title of your thesis",
      kind: "masters-thesis",
      template_id: "uni-ms-thesis",
      template_variant: "master",
      engine: "typst",
    });
    expect(flowPreview()?.pages[0]?.key).toBe("title");
    expect(flowPreviewLoading()).toBe(false);
    expect(flowPreviewError()).toBeNull();
  });

  it("newest request wins and the old picture stays until the newest is there", async () => {
    const resolvers: Array<(v: NewProjectPreview) => void> = [];
    mockCommands({
      ...baseHandlers,
      new_project_preview: () =>
        new Promise<NewProjectPreview>((resolve) => {
          resolvers.push(resolve);
        }),
    });
    const first = refreshPreview();
    const second = refreshPreview();
    expect(resolvers).toHaveLength(2);
    resolvers[1]!(live([page("title", "Title page")]));
    await second;
    expect(flowPreview()?.pages[0]?.image).toContain("title");
    const v = flowPreviewVersion();
    resolvers[0]!(live([page("template", "Old")]));
    await first;
    // the older answer is ignored
    expect(flowPreview()?.pages[0]?.image).toContain("title");
    expect(flowPreviewVersion()).toBe(v);
  });

  it("keeps the last picture when a render fails and reports why", async () => {
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => live([page("title", "Title page")]),
    });
    await refreshPreview();
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => {
        throw { kind: "Invalid", message: "Unknown citation style", detail: null };
      },
    });
    await refreshPreview();
    expect(flowPreview()?.pages[0]?.key).toBe("title");
    expect(flowPreviewError()).toBe("Unknown citation style");
  });

  it("returns the ready-made picture and its reason for LaTeX or a missing template", async () => {
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => ready("latex"),
    });
    await refreshPreview();
    expect(flowPreview()).toMatchObject({ live: false, reason: "latex" });
  });

  it("closes the warm engine when the route is left", async () => {
    let closed = 0;
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => live([page("title", "Title page")]),
      new_project_preview_close: () => {
        closed++;
        return null;
      },
    });
    await refreshPreview();
    await closePreview();
    expect(closed).toBe(1);
  });

  it("re-requests after an answer changes", async () => {
    const kinds: string[] = [];
    mockCommands({
      ...baseHandlers,
      new_project_preview: (args) => {
        kinds.push((args as { params: CreateProjectParams }).params.kind);
        return live([page("title", "Title page")]);
      },
    });
    await refreshPreview();
    setFlowKind("paper");
    await refreshPreview();
    expect(kinds).toEqual(["masters-thesis", "paper"]);
  });
});

describe("choosePreviewPages", () => {
  const pages = [
    page("title", "Title page"),
    page("contents", "Contents"),
    page("chapter", "First chapter"),
    page("abstract", "Abstract"),
    page("list-of-figures", "List of figures"),
  ];
  it("shows the title page on kind and template", () => {
    expect(choosePreviewPages(pages, "kind").main.map((p) => p.key)).toEqual(["title"]);
    expect(choosePreviewPages(pages, "template").main.map((p) => p.key)).toEqual(["title"]);
  });
  it("shows title and contents on about", () => {
    expect(choosePreviewPages(pages, "about").main.map((p) => p.key)).toEqual(["title", "contents"]);
  });
  it("shows the chapter page on engine", () => {
    expect(choosePreviewPages(pages, "engine").main.map((p) => p.key)).toEqual(["chapter"]);
  });
  it("shows title and chapter large and the other pages small on fonts", () => {
    const chosen = choosePreviewPages(pages, "fonts");
    expect(chosen.main.map((p) => p.key)).toEqual(["title", "chapter"]);
    expect(chosen.small.map((p) => p.key)).toEqual(["abstract", "contents", "list-of-figures"]);
  });
  it("shows one title page on where", () => {
    expect(choosePreviewPages(pages, "where").main.map((p) => p.key)).toEqual(["title"]);
  });
});
