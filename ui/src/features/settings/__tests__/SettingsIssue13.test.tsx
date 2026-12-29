import { createSignal } from "solid-js";
import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type {
  ExportPresetDto,
  ProjectSettingChange,
  ProjectSettings,
  Profile,
  Settings,
} from "~/ipc/client";
import { COUNTS, bootstrapFixture, project } from "~/features/projects/__tests__/fixtures";
import { setUpdaterStatusForTests } from "~/features/updates/store";
import { resetExportStoreForTests } from "~/features/export/store";
import { settings as syncFixture } from "~/features/sync/__tests__/fixtures";
import { router } from "~/shell/router";
import { setBootstrapForTests, setProjectsForTests } from "~/shell/stores";
import { SettingsPanel } from "../SettingsPanel";
import { NewProjectsPane } from "../panes/NewProjects";
import { EditorPane } from "../panes/Editor";
import { DueCalendar, ProjectPane } from "../panes/Project";
import { ProjectWritingPane, latexCompilerHint, writingPageReady } from "../panes/ProjectWriting";
import {
  applyProjectChange,
  loadProjectSettings,
  projectSettingsOf,
  resetProjectSettingsForTests,
  updateProjectSetting,
} from "../projectSettings";
import { resolvePaneId } from "../panes";
import { requestSettingsSearch, resetSettingsStoreForTests } from "../store";
import { SRow, SSection, createSettingsSearch } from "../SettingsSearch";
import "../index";
import "~/features/sync/index";

const tick = () => new Promise((r) => setTimeout(r, 0));

const SETTINGS: Settings = {
  general: {
    default_project_location: null,
    open_last_project_on_launch: true,
    show_launch_quote: true,
    ui_language: "en",
    check_updates_automatically: true,
    new_project_engine: "typst",
    new_project_backup: true,
  },
  editor: { font_family: "JetBrains Mono", font_size: 13, line_numbers: true, wrap_lines: true, live_preview: "keystroke", spell_languages: ["en_US"] },
  export: { folder: null, filename_pattern: "{short}_v{version}{-preset}", default_preset: null, open_after_export: false },
  citations: { default_style: "ieee", citekey_pattern: "{author}{year}{shorttitle}", autocomplete: true, show_cite_keys: true },
  library: { fetch_open_access: true, sources: { crossref: true, arxiv: true, semantic_scholar: true }, unpaywall_email: null, pdf_cache_limit_mb: 1024 },
  latex: { use_system: null, auto_install: true },
};

const PROFILE: Profile = {
  name: "Lena Hoffmann",
  university: "University of Münster",
  field: "Computer Science",
  degree: "master",
  writing_language: "english",
  email: "lena@uni-muenster.de",
};

const projA = project({ id: "p1", short_title: "Adaptive Retrieval", title: "When to Retrieve" });
const projB = project({
  id: "p2",
  short_title: "Second Project",
  title: "Second Project",
  kind: "paper",
  engine: "latex",
});

const P1: ProjectSettings = {
  kind: "masters-thesis",
  field: "Informatics",
  due: "2027-02-14",
  page_limit: 80,
  status: "writing",
  folder: "/Users/lena/Thesis/adaptive-retrieval",
  spell_languages: null,
  default_preset: null,
};
const P2: ProjectSettings = {
  kind: "paper",
  field: "Design",
  due: null,
  page_limit: 12,
  status: "writing",
  folder: "/Users/lena/Thesis/second",
  spell_languages: null,
  default_preset: null,
};

type World = {
  settings: Settings;
  profile: Profile;
  projectSettings: Record<string, ProjectSettings>;
  settingsWrites: Settings[];
  profileWrites: Profile[];
  projectWrites: Array<{ projectId: string; change: ProjectSettingChange }>;
  failProject?: boolean;
  failProjectGet?: boolean;
  projectUpdate?: (projectId: string, change: ProjectSettingChange, next: ProjectSettings) => Promise<ProjectSettings>;
  projectGet?: (projectId: string) => unknown;
  frontmatter?: () => unknown;
  exportPresets?: ExportPresetDto[];
};

const PRESET_DTOS: ExportPresetDto[] = [
  { id: "submission", name: "University submission", description: "", format: "pdf", tag: "PDF/A-2b", is_default: false, diff_against: null },
  { id: "review", name: "Supervisor review", description: "", format: "pdf", tag: "PDF", is_default: false, diff_against: null },
  { id: "source", name: "Source bundle", description: "", format: "zip", tag: ".zip", is_default: false, diff_against: null },
];

let world: World;

function install(over: Partial<World> = {}) {
  world = {
    settings: structuredClone(SETTINGS),
    profile: { ...PROFILE },
    projectSettings: { p1: { ...P1 }, p2: { ...P2 } },
    settingsWrites: [],
    profileWrites: [],
    projectWrites: [],
    ...over,
  };
  mockCommands({
    settings_get: () => world.settings,
    profile_get: () => world.profile,
    settings_update: (a) => {
      world.settingsWrites.push(a.settings as Settings);
      world.settings = a.settings as Settings;
      return world.settings;
    },
    profile_update: (a) => {
      world.profileWrites.push(a.profile as Profile);
      world.profile = a.profile as Profile;
      return world.profile;
    },
    project_settings_get: (a) => {
      const pid = a.projectId as string;
      if (world.projectGet) return world.projectGet(pid);
      if (world.failProjectGet) throw { kind: "Io", message: "thesis.toml is missing", detail: null };
      return world.projectSettings[pid] ?? P1;
    },
    project_settings_update: (a) => {
      const pid = a.projectId as string;
      const change = a.change as ProjectSettingChange;
      world.projectWrites.push({ projectId: pid, change });
      if (world.failProject) throw { kind: "Io", message: "disk full", detail: null };
      const prev = world.projectSettings[pid] ?? P1;
      const next = applyProjectChange(prev, change);
      if (world.projectUpdate) return world.projectUpdate(pid, change, next);
      world.projectSettings[pid] = next;
      return next;
    },
    projects_list: () => ({ projects: [projA, projB], counts: COUNTS }),
    github_account: () => null,
    components_status: () => ({ components: [], latest_typst: "0.15.1", typst_ready: false, offline: false }),
    spell_status: () => ({
      languages: [
        { id: "en_US", label: "English (US)", installed: true, size_bytes: null },
        { id: "de_DE", label: "German", installed: true, size_bytes: null },
      ],
      active: ["en_US"],
    }),
    latex_status: () => ({
      managed: null,
      system: [],
      use_system: null,
      auto_install: false,
      disk_bytes: 0,
      download_bytes: null,
      pinned_by: [],
    }),
    pdf_cache_info: () => ({ bytes: 0, files: 0 }),
    sync_settings: () => syncFixture(),
    export_overview: () => ({
      project_id: "p1",
      presets: world.exportPresets ?? PRESET_DTOS,
    }),
    frontmatter_get: () =>
      world.frontmatter
        ? world.frontmatter()
        : {
            template: { id: "plain", name: "Plain", version: "1" },
            fields: [],
            front_matter: [],
            chapter_count: 0,
            typography: {},
            parse_error: null,
            path: "template.typ",
            rev: 1,
            latex: { spec: { compiler: "xelatex" }, version: "tex-2026", versions: ["tex-2026"] },
          },
  });
}

function seed() {
  resetSettingsStoreForTests({ ...SETTINGS }, { ...PROFILE });
  resetProjectSettingsForTests();
  setBootstrapForTests(bootstrapFixture({ settings: { ...SETTINGS }, profile: { ...PROFILE } }));
  setProjectsForTests([projA, projB], COUNTS);
  router.reset({ kind: "project", projectId: "p1", view: "library" });
}

afterEach(() => {
  cleanup();
  clearMocks();
  resetSettingsStoreForTests();
  resetProjectSettingsForTests();
  resetExportStoreForTests();
  setUpdaterStatusForTests(null);
  router.reset({ kind: "home", filter: "all" });
});

describe("pane ids (Issue 13)", () => {
  it("maps every old pane id and never lands on an empty page", () => {
    expect(resolvePaneId("general", { hasProject: true })).toBe("general");
    expect(resolvePaneId("editor", { hasProject: true })).toBe("editor");
    expect(resolvePaneId("latex", { hasProject: true })).toBe("latex");
    expect(resolvePaneId("citations", { hasProject: true })).toBe("citations");
    expect(resolvePaneId("export", { hasProject: true })).toBe("export");
    expect(resolvePaneId("account", { hasProject: true })).toBe("account");
    expect(resolvePaneId("library", { hasProject: true })).toBe("citations");
    expect(resolvePaneId("sync", { hasProject: true })).toBe("project-backup");
    expect(resolvePaneId("no-such-pane", { hasProject: true })).toBe("general");
    expect(resolvePaneId("project", { hasProject: false })).toBe("general");
    expect(resolvePaneId("project-writing", { hasProject: false })).toBe("general");
    expect(resolvePaneId("shortcuts", { hasProject: true, shortcutsRegistered: false })).toBe("general");
    expect(resolvePaneId(undefined, { hasProject: false, last: "project-writing" })).toBe("general");
    expect(resolvePaneId(undefined, { hasProject: true, last: "project-writing" })).toBe("project-writing");
    expect(resolvePaneId(undefined, { hasProject: false, last: "new-projects" })).toBe("new-projects");
  });

  it("⌘, reopens the last page used, and a project page only while a project is open", async () => {
    seed();
    install();
    const first = render(() => <SettingsPanel arg="new-projects" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "New projects" })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Citations & library" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Citations & library" })).toBeInTheDocument());
    first.unmount();
    const second = render(() => <SettingsPanel arg={undefined} close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Citations & library" })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: "Writing" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Writing" })).toBeInTheDocument());
    second.unmount();

    router.reset({ kind: "home", filter: "all" });
    render(() => <SettingsPanel arg={undefined} close={() => {}} />);
    // The last project page is skipped; the last all-projects page (Citations & library) stays.
    await waitFor(() => expect(screen.getByRole("heading", { name: "Citations & library" })).toBeInTheDocument());
  });

  it("opens old ids on their new page", async () => {
    seed();
    install();
    const { unmount } = render(() => <SettingsPanel arg="library" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Citations & library" })).toBeInTheDocument());
    unmount();
    const second = render(() => <SettingsPanel arg="sync" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Backup" })).toBeInTheDocument());
    second.unmount();
    render(() => <SettingsPanel arg="what-even-is-this" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());
  });
});

describe("no open project (20L)", () => {
  it("turns a project page into General and says how to open one", async () => {
    seed();
    router.reset({ kind: "home", filter: "all" });
    install();
    render(() => <SettingsPanel arg="project-writing" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());
    expect(screen.getByText("Open a project to see its settings")).toBeInTheDocument();
    expect(screen.getByText("Applies to all projects")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Project" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Writing" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Backup" })).toBeNull();
  });
});

describe("This project pages (20I–20K)", () => {
  it("names the open project in the scope line and in the sidebar", async () => {
    seed();
    install();
    render(() => <SettingsPanel arg="project" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Project" })).toBeInTheDocument());
    expect(await screen.findByText("Only in Adaptive Retrieval.")).toBeInTheDocument();
    expect(screen.getByText(/Saved with the project\./)).toBeInTheDocument();
    expect(screen.getByText("All projects")).toBeInTheDocument();
    expect(screen.getByText("This project")).toBeInTheDocument();
  });

  it("rolls a failed project save back and shows a clear error", async () => {
    seed();
    install({ failProject: true });
    render(() => <ProjectPane />);
    const field = await screen.findByRole("textbox", { name: "Field of study" });
    await waitFor(() => expect(field).toHaveValue("Informatics"));
    fireEvent.input(field, { target: { value: "Physics" } });
    fireEvent.blur(field);
    expect(await screen.findByRole("alert")).toHaveTextContent("disk full");
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Informatics"));
    expect(projectSettingsOf("p1")?.field).toBe("Informatics");
    expect(world.projectWrites).toEqual([{ projectId: "p1", change: { setting: "field", value: "Physics" } }]);
  });

  it("never writes project B when a save of project A is still running", async () => {
    seed();
    let release!: (v: ProjectSettings) => void;
    const pending = new Promise<ProjectSettings>((r) => (release = r));
    install({
      projectUpdate: (_pid, _change, next) => {
        world.projectSettings.p1 = next;
        return pending;
      },
    });
    render(() => <ProjectPane />);
    const field = await screen.findByRole("textbox", { name: "Field of study" });
    await waitFor(() => expect(field).toHaveValue("Informatics"));
    fireEvent.click(screen.getByRole("button", { name: /Status: Writing/ }));
    fireEvent.click(await screen.findByText("Submitted"));
    await waitFor(() =>
      expect(world.projectWrites).toEqual([{ projectId: "p1", change: { setting: "status", value: "submitted" } }]),
    );
    router.reset({ kind: "project", projectId: "p2", view: "library" });
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Design"));
    release(world.projectSettings.p1!);
    await tick();
    expect(world.projectWrites.every((w) => w.projectId === "p1")).toBe(true);
    expect(projectSettingsOf("p2")?.status).toBe("writing");
    expect(projectSettingsOf("p2")?.field).toBe("Design");
    expect(projectSettingsOf("p1")?.status).toBe("submitted");
    expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Design");
  });

  it("New projects warns about a cloud folder and shows the default folder", async () => {
    const settings: Settings = {
      ...structuredClone(SETTINGS),
      general: { ...structuredClone(SETTINGS.general), default_project_location: "/Users/lena/Dropbox/Thesis" },
    };
    resetSettingsStoreForTests(structuredClone(settings), { ...PROFILE });
    resetProjectSettingsForTests();
    setBootstrapForTests(bootstrapFixture({ settings: structuredClone(settings), profile: { ...PROFILE } }));
    setProjectsForTests([projA, projB], COUNTS);
    install({ settings: structuredClone(settings) });
    const first = render(() => <NewProjectsPane />);
    expect(
      await screen.findByText(
        "/Users/lena/Dropbox/Thesis · This folder is in Dropbox. Live sync can damage the version history of your projects.",
      ),
    ).toBeInTheDocument();
    first.unmount();

    seed();
    install();
    const second = render(() => <NewProjectsPane />);
    expect(await screen.findByText("~/Thesis")).toBeInTheDocument();
    second.unmount();
  });

  it("Editor explains wrap, live preview and spell-check languages", async () => {
    seed();
    install();
    const first = render(() => <EditorPane />);
    expect(await screen.findByText("Soft-wraps at the pane edge — the .typ source is never changed.")).toBeInTheDocument();
    expect(screen.getByText("When the PDF preview recompiles.")).toBeInTheDocument();
    expect(screen.getByText("A project can have its own.")).toBeInTheDocument();
    first.unmount();
  });

  it("a general page never calls the project command and a project page never calls settings_update", async () => {
    seed();
    install();
    const first = render(() => <NewProjectsPane />);
    const backup = await screen.findByRole("switch", { name: "Back up to GitHub" });
    fireEvent.click(backup);
    await waitFor(() => expect(world.settingsWrites.length).toBeGreaterThan(0));
    expect(world.projectWrites).toEqual([]);
    first.unmount();

    seed();
    install();
    const second = render(() => <ProjectPane />);
    const field = await screen.findByRole("textbox", { name: "Field of study" });
    await waitFor(() => expect(field).toHaveValue("Informatics"));
    fireEvent.input(field, { target: { value: "Physics" } });
    fireEvent.blur(field);
    await waitFor(() => expect(world.projectWrites).toEqual([{ projectId: "p1", change: { setting: "field", value: "Physics" } }]));
    expect(world.settingsWrites).toEqual([]);
    expect(world.profileWrites).toEqual([]);
    second.unmount();
  });

  it("shows the two Writing overrides, changes them through project_settings_update and takes them back", async () => {
    seed();
    install();
    render(() => <ProjectWritingPane />);
    expect(await screen.findByText("Same as all projects (English)")).toBeInTheDocument();
    expect(screen.getByText("Same as all projects (University submission)")).toBeInTheDocument();
    expect(screen.getByText("0.15.1 (pinned)")).toBeInTheDocument();

    const changes = screen.getAllByRole("button", { name: "Change" });
    fireEvent.click(changes[0]!);
    await waitFor(() =>
      expect(world.projectWrites.at(-1)).toEqual({
        projectId: "p1",
        change: { setting: "spell_languages", value: ["en_US"] },
      }),
    );
    await waitFor(() => expect(screen.getByText(/Only here:/)).toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Use general setting" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Use general setting" }));
    await waitFor(() =>
      expect(world.projectWrites.at(-1)).toEqual({
        projectId: "p1",
        change: { setting: "spell_languages", value: null },
      }),
    );
    await waitFor(() => expect(screen.getByText("Same as all projects (English)")).toBeInTheDocument());

    const exportChange = screen.getAllByRole("button", { name: "Change" }).at(-1)!;
    fireEvent.click(exportChange);
    await waitFor(() =>
      expect(world.projectWrites.at(-1)).toEqual({
        projectId: "p1",
        change: { setting: "default_preset", value: "submission" },
      }),
    );
    expect(world.settingsWrites).toEqual([]);
  });

  it("starts an export override with a preset the project has", async () => {
    seed();
    install({
      exportPresets: [
        { id: "dept-copy", name: "Department copy", description: "", format: "pdf", tag: "PDF", is_default: false, diff_against: null },
      ],
    });
    const first = render(() => <ProjectWritingPane />);
    const change = (await screen.findAllByRole("button", { name: "Change" })).at(-1)!;
    fireEvent.click(change);
    await waitFor(() =>
      expect(world.projectWrites.at(-1)).toEqual({
        projectId: "p1",
        change: { setting: "default_preset", value: "dept-copy" },
      }),
    );
    expect(screen.getByText(/Only here:/)).toBeInTheDocument();
    first.unmount();

    seed();
    install();
    const second = render(() => <ProjectWritingPane />);
    const standard = (await screen.findAllByRole("button", { name: "Change" })).at(-1)!;
    fireEvent.click(standard);
    await waitFor(() =>
      expect(world.projectWrites.at(-1)).toEqual({
        projectId: "p1",
        change: { setting: "default_preset", value: "submission" },
      }),
    );
    second.unmount();
  });

  it("shows a quiet message for a read-only project and a broken thesis.toml", async () => {
    seed();
    install();
    setProjectsForTests([{ ...projA, read_only: true }, projB], COUNTS);
    const first = render(() => <ProjectPane />);
    expect(await screen.findByText("This project is read-only. Its settings can’t be changed here.")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
    first.unmount();

    seed();
    install({ failProjectGet: true });
    render(() => <ProjectWritingPane />);
    expect(await screen.findByText("This project’s settings can’t be read. Check thesis.toml in its folder.")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows the LaTeX compiler row for a LaTeX project, linked to Document Settings", async () => {
    seed();
    router.reset({ kind: "project", projectId: "p2", view: "library" });
    install();
    render(() => <ProjectWritingPane />);
    expect(await screen.findByText("XeLaTeX. Set in Document Settings, beside the preview.")).toBeInTheDocument();
    expect(screen.getByText("Open Document Settings")).toBeInTheDocument();
    expect(screen.queryByText("Typst version")).toBeNull();
  });
});

describe("settings search (20M)", () => {
  async function openSearch() {
    seed();
    install({ projectSettings: { p1: { ...P1, spell_languages: ["de_DE"] }, p2: { ...P2 } } });
    render(() => <SettingsPanel arg="editor" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "Editor" })).toBeInTheDocument());
    await tick();
    const input = screen.getByRole("searchbox", { name: "Search settings" });
    return input;
  }
  const pages = () =>
    [...document.querySelectorAll<HTMLElement>("[data-result-page]")]
      .filter((el) => {
        for (let n: HTMLElement | null = el; n; n = n.parentElement) {
          if (n.style.display === "none" || /(^|\s)_hidden_/.test(n.className)) return false;
        }
        return true;
      })
      .map((e) => e.textContent);
  const query = async (input: HTMLElement, q: string) => {
    fireEvent.input(input, { target: { value: q } });
    await tick();
    await tick();
  };

  it("groups results by all projects and this project, marks words and says each page", async () => {
    const input = await openSearch();
    await query(input, "language");
    expect(screen.getByText("4 settings · 3 for all projects, 1 only in Adaptive Retrieval")).toBeInTheDocument();
    expect(screen.getByText("This project · Adaptive Retrieval")).toBeInTheDocument();
    expect(pages()).toEqual(expect.arrayContaining(["General", "New projects", "Editor", "Writing"]));
    expect(pages()).toHaveLength(4);
    const marks = [...document.querySelectorAll("mark")].map((m) => m.textContent?.toLowerCase());
    expect(marks).toContain("language");
    expect(document.querySelector('[role="separator"]')).not.toBeNull();
  });

  it("finds every row of every page by its title", async () => {
    setUpdaterStatusForTests({ state: { state: "up_to_date" }, current: "0.10.0", last_checked: null });
    const input = await openSearch();
    const rows: Array<[string, string]> = [
      ["Check for updates automatically", "General"],
      ["Show launch quote", "General"],
      ["Language", "General"],
      ["App icon", "General"],
      ["Open last project on launch", "General"],
      ["Reset onboarding", "General"],
      ["Project folder", "New projects"],
      ["Writing language", "New projects"],
      ["Writing engine", "New projects"],
      ["Typst version", "New projects"],
      ["Citation style", "New projects"],
      ["Back up to GitHub", "New projects"],
      ["Font", "Editor"],
      ["Line numbers", "Editor"],
      ["Wrap long lines", "Editor"],
      ["Live preview", "Editor"],
      ["Spell-check languages", "Editor"],
      ["Citation autocomplete", "Editor"],
      ["Show cite key under paper titles", "Editor"],
      ["Cite key pattern", "Citations & library"],
      ["Keep refs.bib in sync", "Citations & library"],
      ["Fetch open-access PDFs automatically", "Citations & library"],
      ["Unpaywall email", "Citations & library"],
      ["PDF cache", "Citations & library"],
      ["Crossref", "Citations & library"],
      ["arXiv", "Citations & library"],
      ["Semantic Scholar", "Citations & library"],
      ["Import from Zotero…", "Citations & library"],
      ["Rebuild search index", "Citations & library"],
      ["Managed TeX Live 2026", "LaTeX"],
      ["Use my own TeX installation", "LaTeX"],
      ["Default folder", "Export"],
      ["File name", "Export"],
      ["Default preset", "Export"],
      ["Open PDF after export", "Export"],
      ["Name", "Account"],
      ["University", "Account"],
      ["Field of study", "Account"],
      ["Degree", "Account"],
      ["Email", "Account"],
      ["Connect GitHub", "Account"],
      ["Free up space", "Account"],
      ["Kind", "Project"],
      ["Due date", "Project"],
      ["Page limit", "Project"],
      ["Status", "Project"],
      ["Look, parts and citation style", "Project"],
      ["Default export", "Writing"],
      ["Repository", "Backup"],
      ["What’s backed up", "Backup"],
      ["Advanced", "Backup"],
    ];
    for (const [title, page] of rows) {
      await query(input, title);
      expect(pages(), title).toContain(page);
    }
  });

  it("finds rows with everyday words, old page names and recovers after no result", async () => {
    const input = await openSearch();
    await query(input, "deadline");
    expect(screen.getByText("Due date")).toBeInTheDocument();
    expect(pages()).toContain("Project");

    await query(input, "german");
    expect(pages()).toEqual(expect.arrayContaining(["Writing", "Editor", "New projects"]));

    await query(input, "backup");
    expect(pages()).toEqual(expect.arrayContaining(["New projects", "Backup"]));
    expect(screen.getAllByRole("switch", { name: "Back up to GitHub" }).length).toBeGreaterThanOrEqual(2);

    await query(input, "sync");
    expect(pages()).toContain("Backup");
    expect(screen.getAllByRole("switch", { name: "Back up to GitHub" }).length).toBeGreaterThanOrEqual(1);
    expect(screen.getByRole("button", { name: "Back up now" })).toBeInTheDocument();

    await query(input, "library & pdfs");
    expect(pages()).toContain("Citations & library");
    expect(screen.getByRole("switch", { name: "Fetch open-access PDFs automatically" })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Crossref" })).toBeInTheDocument();

    await query(input, "zzzz");
    expect(screen.getByText("No settings for “zzzz”")).toBeInTheDocument();
    expect(screen.getByText("Search looks in both groups. Without an open project it looks in All projects only.")).toBeInTheDocument();

    await query(input, "language");
    expect(pages()).toHaveLength(4);
  });
});

describe("review fixes A (bugs)", () => {
  it("A1: search-field arrows stay in the text; ArrowDown goes to the first page once", async () => {
    seed();
    install();
    render(() => <SettingsPanel arg="general" close={() => {}} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());
    const input = screen.getByRole("searchbox", { name: "Search settings" });
    input.focus();
    for (const key of ["ArrowLeft", "ArrowRight", "Home", "End", "ArrowUp"]) {
      fireEvent.keyDown(input, { key });
      expect(document.activeElement, key).toBe(input);
    }
    // Real bubbling event from the input: bindSearch moves to the FIRST page;
    // the nav handler must ignore it (before the fix it moved once more to New projects).
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "General" }));
  });

  it("A2: shows cached project values, re-reads on mount and on projects://changed", async () => {
    seed();
    install();
    const first = render(() => <ProjectPane />);
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Informatics"));
    // All Projects / sync / restore changes thesis.toml while the page is open.
    world.projectSettings.p1 = { ...P1, field: "Physics", status: "submitted" };
    await emit("projects://changed", null);
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Physics"));
    expect(screen.getByRole("button", { name: /Status: Submitted/ })).toBeInTheDocument();
    first.unmount();

    // Reopen: show the cached value at once, then always re-read Rust.
    let release!: (v: ProjectSettings) => void;
    const pending = new Promise<ProjectSettings>((r) => (release = r));
    world.projectGet = () => pending;
    world.projectSettings.p1 = { ...P1, field: "Chemistry", status: "writing" };
    render(() => <ProjectPane />);
    expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Physics");
    release({ ...P1, field: "Chemistry", status: "writing" });
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Field of study" })).toHaveValue("Chemistry"));
  });

  it("A3: two saves in flight — an older answer paints nothing, the newest paints its data", async () => {
    seed();
    let gets = 0;
    const waiting: Array<{ resolve: (v: ProjectSettings) => void; reject: (e: unknown) => void }> = [];
    install({
      projectGet: (pid) => {
        gets++;
        return world.projectSettings[pid] ?? P1;
      },
    });
    world.projectUpdate = () => new Promise<ProjectSettings>((resolve, reject) => waiting.push({ resolve, reject }));
    await loadProjectSettings("p1");
    expect(gets).toBe(1);

    const older = updateProjectSetting("p1", { setting: "field", value: "First" });
    await tick();
    const newest = updateProjectSetting("p1", { setting: "field", value: "Second" });
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Second");

    // Newest answers first, then the older one answers late.
    waiting[1]!.resolve({ ...P1, field: "Second" });
    await newest;
    waiting[0]!.resolve({ ...P1, field: "First" });
    await older;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Second");
    expect(gets, "an older answer starts no reload").toBe(1);

    // Other order: older answers first (ignored), newest paints last.
    const a = updateProjectSetting("p1", { setting: "field", value: "Alpha" });
    await tick();
    const b = updateProjectSetting("p1", { setting: "field", value: "Beta" });
    await tick();
    waiting[2]!.resolve({ ...P1, field: "Alpha" });
    await a;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Beta");
    waiting[3]!.resolve({ ...P1, field: "Beta" });
    await b;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Beta");
    expect(gets).toBe(1);
  });

  it("A3: when the newest save fails, re-read Rust instead of keeping another save's optimistic value", async () => {
    seed();
    let gets = 0;
    const waiting: Array<{ resolve: (v: ProjectSettings) => void; reject: (e: unknown) => void }> = [];
    install({
      projectGet: (pid) => {
        gets++;
        return world.projectSettings[pid] ?? P1;
      },
    });
    world.projectUpdate = () => new Promise<ProjectSettings>((resolve, reject) => waiting.push({ resolve, reject }));
    await loadProjectSettings("p1");

    const older = updateProjectSetting("p1", { setting: "field", value: "First" });
    await tick();
    const newest = updateProjectSetting("p1", { setting: "field", value: "Second" });
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Second");

    // Older fails first (paints nothing), then the newest fails: re-read Rust.
    waiting[0]!.reject({ kind: "Io", message: "disk full", detail: null });
    await older;
    waiting[1]!.reject({ kind: "Io", message: "disk full", detail: null });
    await newest;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("Informatics");
    expect(gets).toBe(2);

    // Newest fails first while the older is still running: Rust now has "FromRust".
    const c = updateProjectSetting("p1", { setting: "field", value: "Gamma" });
    await tick();
    const d = updateProjectSetting("p1", { setting: "field", value: "Delta" });
    await tick();
    world.projectSettings.p1 = { ...P1, field: "FromRust" };
    waiting[3]!.reject({ kind: "Io", message: "disk full", detail: null });
    await d;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("FromRust");
    waiting[2]!.resolve({ ...P1, field: "Gamma" });
    await c;
    await tick();
    expect(projectSettingsOf("p1")?.field).toBe("FromRust");
  });

  it("A4: LaTeX compiler row says no compiler claim while unknown and the ready gate waits for it", async () => {
    expect(latexCompilerHint(null, (n) => `${n}. Set in Document Settings.`, "Set in Document Settings.")).toBe(
      "Set in Document Settings.",
    );
    expect(latexCompilerHint("xelatex", (n) => `${n}. Set in Document Settings.`, "Set in Document Settings.")).toBe(
      "XeLaTeX. Set in Document Settings.",
    );
    const base = {
      hasProject: true,
      readOnly: false,
      broken: false,
      hasData: true,
      loading: false,
      isLatex: true,
      compilerLoading: true,
      overviewLoaded: true,
    };
    expect(writingPageReady(base)).toBe(false);
    expect(writingPageReady({ ...base, compilerLoading: false })).toBe(true);

    seed();
    router.reset({ kind: "project", projectId: "p2", view: "library" });
    let release!: (v: unknown) => void;
    const pending = new Promise((r) => (release = r));
    install({ frontmatter: () => pending });
    render(() => <ProjectWritingPane />);
    expect(await screen.findByText("Set in Document Settings, beside the preview.")).toBeInTheDocument();
    expect(screen.queryByText(/XeLaTeX/)).toBeNull();
    release({
      template: { id: "plain", name: "Plain", version: "1" },
      fields: [],
      front_matter: [],
      chapter_count: 0,
      typography: {},
      parse_error: null,
      path: "template.typ",
      rev: 1,
      latex: { spec: { compiler: "lualatex" }, version: "tex-2026", versions: ["tex-2026"] },
    });
    expect(await screen.findByText("LuaLaTeX. Set in Document Settings, beside the preview.")).toBeInTheDocument();
  });

  it("A5: Today uses the local date shortly after midnight in Germany", async () => {
    const previous = process.env.TZ;
    process.env.TZ = "Europe/Berlin";
    try {
      setBootstrapForTests(bootstrapFixture({ frozen_now: "2027-03-15T23:30:00Z" }));
      const picked: Array<string | null> = [];
      render(() => <DueCalendar value={null} onPick={(iso) => picked.push(iso)} />);
      fireEvent.click(screen.getByRole("button", { name: "Today" }));
      expect(picked).toEqual(["2027-03-16"]);
    } finally {
      if (previous === undefined) delete process.env.TZ;
      else process.env.TZ = previous;
    }
  });

  it("A6: New projects shows Rust's bundled Typst version, no Change button, and a plain subtitle", () => {
    seed();
    resetSettingsStoreForTests({ ...SETTINGS }, { ...PROFILE });
    setBootstrapForTests(
      bootstrapFixture({ settings: { ...SETTINGS }, profile: { ...PROFILE }, default_typst_version: "0.16.2" }),
    );
    install();
    const first = render(() => <NewProjectsPane />);
    expect(screen.getByText("0.16.2")).toBeInTheDocument();
    expect(screen.getByText("Comes with Paper Writer. Each project keeps its own.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Change…" })).toBeNull();
    first.unmount();
  });

  it("A7: Writing uses the project's own preset names and lists all of them", async () => {
    seed();
    install({
      exportPresets: [
        ...PRESET_DTOS,
        { id: "dept-copy", name: "Department copy", description: "", format: "pdf", tag: "PDF", is_default: false, diff_against: null },
      ],
    });
    world.projectSettings.p1 = { ...P1, default_preset: "dept-copy" };
    render(() => <ProjectWritingPane />);
    const trigger = await screen.findByRole("button", { name: "Default export: Department copy" });
    expect(trigger).toBeInTheDocument();
    expect(screen.queryByText(/dept-copy/)).toBeNull();
    fireEvent.click(trigger);
    expect(await screen.findByRole("menuitemradio", { name: /University submission/ })).toBeInTheDocument();
    expect(screen.getByRole("menuitemradio", { name: /Supervisor review/ })).toBeInTheDocument();
    expect(screen.getByRole("menuitemradio", { name: /Department copy/ })).toBeInTheDocument();
  });
});

describe("search reacts to later text changes", () => {
  it("searches and marks the current title and subtitle, not the first ones", async () => {
    const [query, setQuery] = createSignal("fresh");
    const [title, setTitle] = createSignal("Old title");
    const [subtitle, setSubtitle] = createSignal("Old subtitle");
    const search = createSettingsSearch(query);
    const Provider = search.Provider;
    const { container } = render(() => (
      <Provider>
        <SSection title="Section">
          <SRow title={title()} subtitle={subtitle()} />
        </SSection>
      </Provider>
    ));
    const row = () => container.querySelector<HTMLElement>('[class*="_row_"]')!;
    expect(row().className).toMatch(/hidden/);

    setTitle("Fresh title");
    await tick();
    expect(row().className).not.toMatch(/hidden/);
    expect(container.querySelector("mark")?.textContent).toBe("Fresh");

    setQuery("second");
    await tick();
    expect(row().className).toMatch(/hidden/);
    setSubtitle("Second line");
    await tick();
    expect(row().className).not.toMatch(/hidden/);
    expect(container.querySelector("mark")?.textContent).toBe("Second");
  });
});

describe("review fixes B (looks and structure)", () => {
  it("B8: rows without a leading control are direct siblings, not one wrapper each", () => {
    render(() => (
      <SSection title="Section">
        <SRow title="First" />
        <SRow title="Second" leading={<span>lead</span>} />
      </SSection>
    ));
    const rows = document.querySelector<HTMLElement>('[class*="_rows_"]')!;
    expect(rows.children).toHaveLength(2);
    expect(rows.children[0]!.className).toContain("_row_");
    expect(rows.children[1]!.className).toContain("_withLeading_");
  });

  it("B11: a deep-linked search focuses the field so its ring and clear button show", async () => {
    seed();
    install();
    requestSettingsSearch("language");
    render(() => <SettingsPanel arg="editor" close={() => {}} />);
    const input = await screen.findByRole("searchbox", { name: "Search settings" });
    await waitFor(() => expect(document.activeElement).toBe(input));
    expect(input).toHaveValue("language");
  });
});

describe("keyboard and screen readers", () => {
  it("moves through the sidebar with arrows, names every item and closes on Esc", async () => {
    seed();
    install();
    const close = vi.fn();
    render(() => <SettingsPanel arg="general" close={close} />);
    await waitFor(() => expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument());
    const general = screen.getByRole("button", { name: "General" });
    const next = screen.getByRole("button", { name: "New projects" });
    expect(screen.getByRole("button", { name: "Project" })).toBeInTheDocument();
    general.focus();
    fireEvent.keyDown(general, { key: "ArrowDown" });
    expect(document.activeElement).toBe(next);
    fireEvent.keyDown(next, { key: "ArrowUp" });
    expect(document.activeElement).toBe(general);
    fireEvent.keyDown(general, { key: "End" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Backup" }));

    const input = screen.getByRole("searchbox", { name: "Search settings" });
    fireEvent.input(input, { target: { value: "line" } });
    await tick();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(input).toHaveValue("");
    expect(close).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Escape" });
    expect(close).toHaveBeenCalledTimes(1);
  });
});
