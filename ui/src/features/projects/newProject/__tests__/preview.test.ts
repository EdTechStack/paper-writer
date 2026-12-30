import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { setBootstrapForTests } from "~/shell/stores";
import type { CreateProjectParams, NewProjectPreview, NewProjectPreviewReason } from "~/ipc/client";
import { bootstrapFixture, LATEX_TEMPLATES, TEMPLATES } from "../../__tests__/fixtures";
import { stillPages, viewerTarget } from "../PreviewPanel";
import { previewParams } from "../model";
import {
  closePreview,
  flowPreview,
  flowPreviewBuilding,
  flowPreviewError,
  flowPreviewLoading,
  flowPreviewVersion,
  refreshPreview,
  resetPreviewForTests,
  samplePageUrl,
  schedulePreview,
  titleOnlyChange,
} from "../preview";
import {
  ensureNewProject,
  flowAnswers,
  flowCtx,
  resetNewProjectForTests,
  seedNewProject,
  setFlowKind,
} from "../store";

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
/** A document whose pages have the given names, one mark each. */
const doc = (keys: string[], over: Partial<NewProjectPreview> = {}): NewProjectPreview => ({
  live: true,
  building: false,
  pages: keys.map((hash) => ({ hash, width_pt: 595.28, height_pt: 841.89 })),
  marks: keys.map((key, page) => ({ key, page })),
  ...over,
});
const live = (...keys: string[]) => doc(keys);
const ready = (reason: NewProjectPreviewReason, building = false) => doc(["title", "ready"], { live: false, reason, building });

const ctxOf = () => flowCtx()!;
const waitFor = async (fn: () => void, ms = 1000) => {
  const start = performance.now();
  while (performance.now() - start < ms) {
    try {
      fn();
      return;
    } catch {
      await new Promise((r) => setTimeout(r, 5));
    }
  }
  fn();
};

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
        return live("title");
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
    expect(flowPreview()?.pages[0]?.hash).toBe("title");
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
    resolvers[1]!(live("title"));
    await second;
    expect(flowPreview()?.pages[0]?.hash).toBe("title");
    const v = flowPreviewVersion();
    resolvers[0]!(live("template"));
    await first;
    // the older answer is ignored
    expect(flowPreview()?.pages[0]?.hash).toBe("title");
    expect(flowPreviewVersion()).toBe(v);
  });

  it("keeps the last picture when a render fails and reports why", async () => {
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => live("title"),
    });
    await refreshPreview();
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => {
        throw { kind: "Invalid", message: "Unknown citation style", detail: null };
      },
    });
    await refreshPreview();
    expect(flowPreview()?.pages[0]?.hash).toBe("title");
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
      new_project_preview: () => live("title"),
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
        return live("title");
      },
    });
    await refreshPreview();
    setFlowKind("paper");
    await refreshPreview();
    expect(kinds).toEqual(["masters-thesis", "paper"]);
  });
});

describe("LaTeX pages take seconds", () => {
  const ask: { build: boolean; resolve: (v: NewProjectPreview) => void }[] = [];
  beforeEach(async () => {
    vi.useRealTimers();
    ask.length = 0;
    resetNewProjectForTests();
    resetPreviewForTests();
    setBootstrapForTests(bootstrapFixture());
    mockCommands({
      ...baseHandlers,
      new_project_preview: (args) =>
        new Promise<NewProjectPreview>((resolve) => ask.push({ build: (args as { build: boolean }).build, resolve })),
    });
    await ensureNewProject();
  });
  afterEach(() => {
    clearMocks();
    resetNewProjectForTests();
    resetPreviewForTests();
  });

  it("shows the ready-made pages at once, then the built ones", async () => {
    const done = refreshPreview();
    ask[0]!.resolve(ready("latex", true));
    await waitFor(() => expect(flowPreviewBuilding()).toBe(true));
    expect(flowPreview()?.live).toBe(false);
    expect(flowPreviewLoading()).toBe(true);
    await waitFor(() => expect(ask).toHaveLength(2));
    expect(ask.map((a) => a.build)).toEqual([false, true]);
    // First a quick pass with the new look, then the complete pages.
    ask[1]!.resolve(doc(["title", "chapter"], { building: true }));
    await waitFor(() => expect(ask).toHaveLength(3));
    expect(flowPreview()?.live).toBe(true);
    expect(flowPreviewBuilding()).toBe(true);
    ask[2]!.resolve(live("title", "chapter"));
    await done;
    expect(flowPreview()).toMatchObject({ live: true });
    expect(flowPreviewBuilding()).toBe(false);
    expect(flowPreviewLoading()).toBe(false);
  });

  it("keeps the built pages on screen while the next font is built", async () => {
    const first = refreshPreview();
    ask[0]!.resolve(live("title", "chapter"));
    await first;
    const second = refreshPreview();
    ask[1]!.resolve(ready("latex", true));
    await waitFor(() => expect(ask).toHaveLength(3));
    expect(flowPreview()?.live).toBe(true);
    ask[2]!.resolve(live("title", "chapter", "bibliography"));
    await second;
    expect(flowPreview()?.pages).toHaveLength(3);
  });

  it("quick clicks start one build", async () => {
    const first = refreshPreview();
    ask[0]!.resolve(ready("latex", true));
    await waitFor(() => expect(flowPreviewBuilding()).toBe(true));
    const second = refreshPreview();
    ask[1]!.resolve(ready("latex", true));
    await first;
    await waitFor(() => expect(ask).toHaveLength(3));
    ask[2]!.resolve(live("title"));
    await second;
    expect(ask.map((a) => a.build)).toEqual([false, false, true]);
  });
});

describe("which pages a step shows", () => {
  const thesis = live("title", "abstract", "contents", "chapter");
  it("the title page, on step 2 with the contents page beside it when there is room", () => {
    expect(stillPages(thesis, "kind")).toEqual([0]);
    expect(stillPages(thesis, "where")).toEqual([0]);
    expect(stillPages(thesis, "about")).toEqual([0, 2]);
    expect(stillPages(thesis, "about", true)).toEqual([0]);
  });
  it("a paper without contents shows its second page, a one-page paper only that", () => {
    const paper = doc(["one", "two"], { marks: [{ key: "title", page: 0 }] });
    expect(stillPages(paper, "about")).toEqual([0, 1]);
    expect(stillPages(live("title"), "about")).toEqual([0]);
  });

  const shown = (template: string, pv: NewProjectPreview) => ({ ...pv, template });
  it("another template starts at its first page, the fonts step at the first chapter", () => {
    const a = shown("uni:master", thesis);
    expect(viewerTarget(null, a, "template")).toEqual({ page: 0, animated: false });
    expect(viewerTarget(null, a, "fonts")).toEqual({ page: 3, animated: false });
    expect(viewerTarget(a, shown("plain:", thesis), "template")).toEqual({ page: 0, animated: false });
  });
  it("a new font keeps the place, a part switched on is shown", () => {
    const a = shown("uni:master", thesis);
    expect(viewerTarget(a, a, "fonts")).toBeNull();
    const more = shown("uni:master", live("title", "abstract", "contents", "list-of-figures", "chapter"));
    expect(viewerTarget(a, more, "fonts")).toEqual({ page: 3, animated: true });
    expect(viewerTarget(more, a, "fonts")).toBeNull();
    // Ready-made pages know nothing of the choices: no jump when the built ones arrive.
    expect(viewerTarget({ ...a, live: false }, more, "fonts")).toBeNull();
  });
  it("asks for sharper pictures when zoomed, within limits", () => {
    expect(samplePageUrl(4, "ab", 1)).toBe("twpreview://new-project/4.svg?h=ab&s=2");
    expect(samplePageUrl(4, "ab", 3.2)).toContain("s=4");
    expect(samplePageUrl(4, "ab", 40)).toContain("s=6");
  });
});

describe("preview debounce and close guard", () => {
  beforeEach(async () => {
    vi.useRealTimers();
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

  it("a late answer after closePreview does not change state", async () => {
    let resolveLate: (v: NewProjectPreview) => void = () => {};
    let closed = false;
    mockCommands({
      ...baseHandlers,
      new_project_preview: () =>
        new Promise<NewProjectPreview>((resolve) => {
          resolveLate = resolve;
        }),
      new_project_preview_close: () => {
        closed = true;
        return null;
      },
    });
    const pending = refreshPreview();
    await closePreview();
    resolveLate(live("title"));
    await pending;
    expect(closed).toBe(true);
    expect(flowPreview()).toBeNull();
    expect(flowPreviewLoading()).toBe(false);
    expect(flowPreviewVersion()).toBe(0);
  });

  it("with no template the loading state ends", async () => {
    const empty = {
      templates: [],
      kinds: [],
      match: null,
      caps: {},
      styles: [],
      defaultStyleSetting: null,
      defaultLocation: "~/Thesis",
      defaultEngine: "typst" as const,
      defaultBackup: true,
      latexReady: false,
      profile: {},
    };
    resetNewProjectForTests();
    resetPreviewForTests();
    setBootstrapForTests(bootstrapFixture());
    seedNewProject({ ctx: empty, answers: { templateId: "", templateVariant: null }, step: "kind" });
    await refreshPreview();
    expect(flowPreviewLoading()).toBe(false);
    expect(flowPreviewError()).toBeNull();
  });

  it("only the title change is debounced; clicks stay immediate", async () => {
    let sent = 0;
    mockCommands({
      ...baseHandlers,
      new_project_preview: () => {
        sent++;
        return live("title");
      },
    });
    const base = JSON.stringify(previewParams(flowAnswers()!, ctxOf()), null, 0);
    const withTitle = (title: string) =>
      base.replace('"title":"Title of your thesis"', `"title":"${title}"`);
    schedulePreview(withTitle("A")); // first key: immediate
    await waitFor(() => expect(sent).toBe(1));
    schedulePreview(withTitle("Ab"));
    schedulePreview(withTitle("Abc"));
    schedulePreview(withTitle("Abcd"));
    await new Promise((r) => setTimeout(r, 40));
    expect(sent).toBe(1); // still typing: no request per letter
    await new Promise((r) => setTimeout(r, 250));
    expect(sent).toBe(2);
    // a click (non-title change) is immediate even right after typing
    const changed = withTitle("Abcd").replace('"kind":"masters-thesis"', '"kind":"paper"');
    schedulePreview(changed);
    await waitFor(() => expect(sent).toBe(3));
    expect(titleOnlyChange(withTitle("A"), withTitle("Ab"))).toBe(true);
    expect(titleOnlyChange(withTitle("A"), changed)).toBe(false);
  });
});
