import { applyBootstrapCache, bootstrap, loadBootstrap, projects, setBootstrapForTests } from "~/shell/stores";
import { projectNav, setProjectNav } from "~/shell/projectNav";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { Bootstrap, BootstrapCache } from "~/ipc/client";

const projectId = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4";

function cache(): BootstrapCache {
  return {
    version: 1,
    home: {
      projects: [
        {
          id: projectId,
          path: "/tmp/thesis",
          title: "When to Retrieve",
          short_title: null,
          kind: "masters-thesis",
          status: "writing",
          engine: "typst",
          engine_version: "0.15.1",
          template_id: "uni-ms-thesis",
          template_variant: null,
          language: "en",
          field: null,
          due: "2027-02-14",
          last_opened: "2026-11-20T10:00:00Z",
          last_edited: null,
          word_count: 12000,
          page_count: 40,
          chapter_progress: [0.4],
          current_chapter: 1,
          thumbnail_url: null,
          missing: false,
          archived: false,
          read_only: false,
        },
      ],
      counts: { all: 4, theses: 3, papers_reports: 1, archive: 1, all_papers: 128, all_notes: 46, templates: 2 },
    },
    nav: {
      project_id: projectId,
      counts: { library: 128, reading: 3 },
      collections: [{ id: "retrieval", name: "Retrieval", color: "#0A84FF", queue: false, count: 34 }],
      chapters: [{ number: 1, title: "Introduction", done: true, sections: ["1.1 Motivation"] }],
      parts_before: [{ key: "abstract", title: "Abstract" }],
      parts_after: [],
    },
  };
}

beforeEach(() => {
  clearMocks();
  setBootstrapForTests({ recent_project: { id: projectId } } as unknown as Bootstrap);
  setProjectNav({ counts: {}, collections: [], outline: [], partsBefore: [], partsAfter: [] });
});

afterEach(() => clearMocks());

describe("bootstrap cache", () => {
  it("paints home cards and the project sidebar before live commands answer", () => {
    applyBootstrapCache(cache());
    expect(projects.loaded).toBe(true);
    expect(projects.list).toHaveLength(1);
    expect(projects.list[0]?.title).toBe("When to Retrieve");
    expect(projectNav.counts.library).toBe(128);
    expect(projectNav.collections[0]).toMatchObject({ id: "retrieval", label: "Retrieval", count: 34 });
    expect(projectNav.outline[0]).toMatchObject({ number: 1, title: "Introduction", done: true });
    expect(projectNav.partsBefore[0]).toMatchObject({ key: "abstract", title: "Abstract" });
  });

  it("ignores a cache of another project and an empty cache", () => {
    const c = cache();
    c.nav!.project_id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D5";
    applyBootstrapCache(c);
    expect(projectNav.counts.library).toBeUndefined();
    expect(() => applyBootstrapCache(null)).not.toThrow();
  });

  it("applies the cache in the live app", async () => {
    mockCommands({
      app_bootstrap: () => ({ recent_project: { id: projectId } }),
      app_bootstrap_cache: () => cache(),
    });
    await loadBootstrap();
    expect(projects.list).toHaveLength(1);
    expect(projectNav.counts.library).toBe(128);
  });

  it("does not paint the cache in --screen (frozen) mode", async () => {
    // First paint from the previous run, then a frozen launch with a different cache.
    const first = cache();
    first.home!.projects[0]!.title = "First paint";
    first.nav!.counts.library = 7;
    applyBootstrapCache(first);
    mockCommands({
      app_bootstrap: () => ({ frozen_now: "2026-11-05T09:12:00Z", recent_project: { id: projectId } }),
      app_bootstrap_cache: () => cache(),
    });
    await loadBootstrap();
    expect(bootstrap()?.frozen_now).toBe("2026-11-05T09:12:00Z");
    expect(projects.list[0]?.title).toBe("First paint");
    expect(projectNav.counts.library).toBe(7);
  });
});
