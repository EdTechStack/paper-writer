import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import type { MenuItem } from "~/components/Menu";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { dispatch } from "~/shell/actions";
import { settings } from "~/shell/slots";
import { COMMAND_BY_ID } from "~/shell/keyboardMap";
import { appMenuEntries } from "~/shell/menuModel";
import { setProjectsForTests } from "~/shell/stores";
import { COUNTS, DEMO, project } from "~/features/projects/__tests__/fixtures";
import { menuEntries } from "~/features/projects/ProjectsHome";
import { openProjectSettings } from "~/features/projects/actions";
import { ProjectSwitcher, switcherRows } from "~/features/projects/ProjectSwitcher";
import { paletteItemVisible } from "~/features/palette/sections";
import { backupNotice } from "~/shell/backupNotices";
import type { AdoptDetection } from "~/ipc/client";
import { adoptRequest, closeAdoptSheet } from "~/features/adopt/request";
import "../index";

afterEach(() => {
  cleanup();
  clearMocks();
  settings.close();
  closeAdoptSheet();
  router.reset({ kind: "home", filter: "all" });
});

const DETECTION: AdoptDetection = {
  path: "/tmp/lena/Thesis/foreign-latex",
  path_display: "~/Thesis/foreign-latex",
  registered: null,
  title: "Foreign LaTeX",
  kind: "masters-thesis",
  main_candidates: ["main.tex"],
  main: "main.tex",
  compiler: "pdflatex",
  compiler_reason: "magic-comment",
  bibliography: "biber",
  chapters: ["ch1.tex"],
  bib_files: ["refs.bib"],
  bib_entries: 1,
};

describe("Project Settings… command (review C12)", () => {
  it("is a command with no default key, in the File menu and the palette action list", () => {
    expect(COMMAND_BY_ID.get("project.settings")).toBeDefined();
    const c = COMMAND_BY_ID.get("project.settings")!;
    expect(c.defaults).toEqual({ mac: [], windows: [], linux: [] });
    expect(c.locked).toBeUndefined();
    expect(paletteItemVisible("action:project.settings", false)).toBe(false);
    expect(paletteItemVisible("action:project.settings", true)).toBe(true);
    expect(paletteItemVisible("action:settings.open", false)).toBe(true);
  });

  it("PC menu greys Project Settings out without an open project and enables it with one", () => {
    const item = () => {
      const file = appMenuEntries().find((e): e is MenuItem => "id" in e && e.id === "file")!;
      return file.submenu!.find((e): e is MenuItem => "id" in e && e.id === "project.settings")!;
    };
    router.reset({ kind: "home", filter: "all" });
    expect(item()).toMatchObject({ id: "project.settings", label: "Project Settings…", disabled: true });
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    expect(item()).toMatchObject({ disabled: false });
  });

  it("opens Settings › Project with the open project, and does nothing without one", () => {
    dispatch("project.settings");
    expect(settings.isOpen()).toBe(false);
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    dispatch("project.settings");
    expect(settings.isOpen()).toBe(true);
    expect(settings.arg()).toBe("project");
    settings.close();
  });

  it("All Projects right-click opens the clicked project first, then Settings › Project", () => {
    const p = project({ id: "p9", title: "Right-click target" });
    setProjectsForTests([p, ...DEMO], COUNTS);
    mockCommands({ projects_open: () => null });
    const entries = menuEntries(p);
    expect(entries.find((e) => "id" in e && e.id === "project-settings")).toMatchObject({
      label: "Project Settings…",
      disabled: false,
    });
    openProjectSettings(p);
    expect(router.current()).toMatchObject({ kind: "project", projectId: "p9" });
    expect(settings.isOpen()).toBe(true);
    expect(settings.arg()).toBe("project");
  });

  it("a read-only project opens the Set up sheet from All Projects, the command and the switcher", async () => {
    const p = project({ id: "p9", title: "Foreign LaTeX", path: DETECTION.path, engine: "latex", read_only: true });
    setProjectsForTests([p, ...DEMO], COUNTS);
    mockCommands({ adopt_detect: () => DETECTION, projects_open: () => null });

    openProjectSettings(p);
    await waitFor(() => expect(adoptRequest()?.detection.path).toBe(DETECTION.path));
    expect(settings.isOpen()).toBe(false);
    closeAdoptSheet();

    router.reset({ kind: "project", projectId: p.id, view: "library" });
    dispatch("project.settings");
    await waitFor(() => expect(adoptRequest()?.detection.path).toBe(DETECTION.path));
    expect(settings.isOpen()).toBe(false);
    closeAdoptSheet();

    const close = vi.fn();
    render(() => <ProjectSwitcher arg={undefined} close={close} />);
    fireEvent.click(screen.getByRole("menuitem", { name: "Project Settings…" }));
    await waitFor(() => expect(adoptRequest()?.detection.path).toBe(DETECTION.path));
    expect(close).toHaveBeenCalled();
    expect(settings.isOpen()).toBe(false);
  });

  it("needs-access notice opens the notice's project then its Backup page; missing/read-only goes to Account", async () => {
    const target = project({ id: "p9", title: "Backup target" });
    const gone = project({ id: "p7", title: "Missing project", missing: true });
    const foreign = project({ id: "p8", title: "Foreign LaTeX", engine: "latex", read_only: true });
    setProjectsForTests([target, gone, foreign, ...DEMO], COUNTS);
    mockCommands({ projects_open: () => null });
    router.reset({ kind: "project", projectId: "p1", view: "library" });

    const needs = backupNotice({ project_id: "p9", state: "needs-access", message: null });
    expect(String(needs?.meta)).toContain("Settings › This project › Backup");
    (needs?.actions?.[0] as { onClick: () => void } | undefined)?.onClick();
    await waitFor(() => expect(router.current()).toMatchObject({ kind: "project", projectId: "p9" }));
    expect(settings.isOpen()).toBe(true);
    expect(settings.arg()).toBe("project-backup");
    settings.close();

    // The project is open already: its view stays, only Settings opens.
    router.reset({ kind: "project", projectId: "p9", view: "library" });
    (needs?.actions?.[0] as { onClick: () => void } | undefined)?.onClick();
    await waitFor(() => expect(settings.isOpen()).toBe(true));
    expect(router.current()).toMatchObject({ kind: "project", projectId: "p9", view: "library" });
    settings.close();

    for (const id of ["p7", "p8"]) {
      const notice = backupNotice({ project_id: id, state: "needs-access", message: null });
      (notice?.actions?.[0] as { onClick: () => void } | undefined)?.onClick();
      await waitFor(() => expect(settings.isOpen()).toBe(true));
      expect(settings.arg()).toBe("account");
      settings.close();
    }

    const failed = backupNotice({ project_id: "p1", state: "failed", message: "reconnect your GitHub account" });
    (failed?.actions?.[0] as { onClick: () => void } | undefined)?.onClick();
    expect(settings.arg()).toBe("account");
  });

  it("switcher lists Project Settings… only with an open project and opens the project page", () => {
    setProjectsForTests(DEMO, COUNTS);
    const rows = switcherRows(DEMO, "p1", "", new Date("2026-11-05T13:36:00Z"));
    expect(rows.map((r) => r.id)).toContain("project-settings");
    expect(switcherRows(DEMO, null, "", new Date("2026-11-05T13:36:00Z")).map((r) => r.id)).not.toContain("project-settings");

    router.reset({ kind: "project", projectId: "p1", view: "library" });
    mockCommands({ projects_open: () => null });
    const close = vi.fn();
    render(() => <ProjectSwitcher arg={undefined} close={close} />);
    fireEvent.click(screen.getByRole("menuitem", { name: "Project Settings…" }));
    expect(close).toHaveBeenCalled();
    expect(settings.isOpen()).toBe(true);
    expect(settings.arg()).toBe("project");
  });
});
