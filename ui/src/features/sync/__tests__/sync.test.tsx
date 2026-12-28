import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { toast } from "~/components/Toast";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { ConnectTarget } from "~/ipc/client";
import { bootstrapFixture, COUNTS, project } from "~/features/projects/__tests__/fixtures";
import { resetSettingsStoreForTests } from "~/features/settings/store";
import { router } from "~/shell/router";
import { setBootstrapForTests, setProjectsForTests } from "~/shell/stores";
import { BackupIndicator } from "../BackupIndicator";
import { SyncBanners } from "../Banners";
import { ConflictSheetHost, prose } from "../ConflictSheet";
import { OpenFromGithubHost } from "../OpenFromGithub";
import { closeOpenFromGithub, openOpenFromGithub } from "../openFromGithubRequest";
import { SyncPane } from "../SyncPane";
import {
  openConflictReview,
  resetSyncStoreForTests,
  setConflictsForTests,
  setRemoteListsForTests,
  setSyncSettingsForTests,
  setSyncStatusForTests,
} from "../store";
import {
  BOOTSTRAP,
  CONFLICTS,
  CONFLICT_DETAIL,
  EMPTY_CONFLICTS,
  OWN_LIST,
  settings,
  status,
} from "./fixtures";

const tick = () => new Promise((r) => setTimeout(r, 0));

afterEach(() => {
  clearMocks();
  resetSyncStoreForTests();
  resetSettingsStoreForTests();
  toast.list().forEach((t) => toast.dismiss(t.id));
});

describe("10B Sync & Backup", () => {
  it("shows the account, repository and backup switch", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncSettingsForTests("p1", settings());
    router.reset({ kind: "project", projectId: "p1", view: "library" });

    const calls: Array<[string, unknown]> = [];
    mockCommands({
      sync_set_backup: (a) => {
        const enabled = a.enabled as boolean;
        calls.push(["backup", enabled]);
        return settings({ backup: enabled });
      },
    });

    render(() => <SyncPane />);
    expect(await screen.findByText("github.com/lenahoffmann/masters-thesis")).toBeInTheDocument();
    expect(screen.getByText("Backed up 4 min ago")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Back up to GitHub" })).toHaveAttribute("aria-checked", "true");
    // 20K: the "Only on this Mac" panel never shows together with a working backup.
    expect(screen.queryByText("Only on this Mac")).toBeNull();

    fireEvent.click(screen.getByRole("switch", { name: "Back up to GitHub" }));
    await waitFor(() => expect(calls).toEqual([["backup", false]]));
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Back up to GitHub" })).toHaveAttribute("aria-checked", "false"),
    );
  });

  it("backs up now from the status row and shows the what's-backed-up copy", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncSettingsForTests("p1", settings());
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    let calls = 0;
    mockCommands({
      backup_now: () => {
        calls += 1;
        return status({ last_push_at: "2026-11-05T13:35:00Z" });
      },
    });

    render(() => <SyncPane />);
    expect(await screen.findByText("What’s backed up")).toBeInTheDocument();
    expect(screen.getByText("Your writing, notes, highlights and paper list. PDFs stay on this Mac.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back up now" }));
    await waitFor(() => expect(calls).toBe(1));
  });

  it("explains “Only on this Mac” when no repository is set up", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncSettingsForTests(
      "p1",
      settings({ repository: null, status: status({ state: "local-only", last_push_at: null }) }),
    );
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    render(() => <SyncPane />);

    expect(await screen.findByText("When backup is off or not set up")).toBeInTheDocument();
    expect(screen.getByText("Only on this Mac")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up…" })).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Back up to GitHub" })).not.toBeInTheDocument();
  });
});

describe("sidebar cloud", () => {
  it("has the backup details in its accessible name", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncStatusForTests(status());
    router.reset({ kind: "project", projectId: "p1", view: "manuscript" });
    render(() => <BackupIndicator />);
    const button = await screen.findByRole("button", { name: /Backup: Backed up 4 min ago/ });
    expect(button).toBeInTheDocument();
  });

  it("crosses the cloud out for “Only on this Mac”", () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncStatusForTests(status({ state: "local-only", last_push_at: null }));
    router.reset({ kind: "project", projectId: "p1", view: "manuscript" });
    render(() => <BackupIndicator />);
    const button = screen.getByRole("button", { name: /Backup: Only on this Mac/ });
    expect(button).toHaveAttribute("data-tone", "off");
  });
});

describe("conflict prose", () => {
  it("removes nested label markup until stable and keeps plain angle brackets", () => {
    expect(prose("<scr<label>ipt>x")).toBe("x");
    expect(prose("see @citekey")).toBe("see");
    expect(prose("<label>note")).toBe("note");
    expect(prose("a < b and c > d")).toBe("a < b and c > d");
  });
});

describe("05D conflict review", () => {
  it("shows both paragraphs and resolves the file with Keep mine", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setConflictsForTests("p1", CONFLICTS);
    const resolved: Array<{ path: string; choice: string }> = [];
    mockCommands({
      sync_conflicts: () => CONFLICTS,
      sync_conflict_detail: () => CONFLICT_DETAIL,
      sync_resolve: (a) => {
        resolved.push({ path: a.path as string, choice: a.choice as string });
        return EMPTY_CONFLICTS;
      },
    });

    render(() => <ConflictSheetHost />);
    openConflictReview("p1");
    expect(await screen.findByText("Chapter 3 changed in two places")).toBeInTheDocument();
    expect(await screen.findByText(/one retrieved passage/)).toBeInTheDocument();
    expect(screen.getByText("03-retrieval.typ")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Keep this Mac's version" }));
    await waitFor(() =>
      expect(resolved).toEqual([{ path: "chapters/03-retrieval.typ", choice: "keep-mine" }]),
    );
    await tick();
    expect(toast.list().some((t) => t.title === "Synced with GitHub")).toBe(true);
  });

  it("says so when there is nothing to review", async () => {
    setProjectsForTests([project()], COUNTS);
    mockCommands({ sync_conflicts: () => EMPTY_CONFLICTS });
    render(() => <ConflictSheetHost />);
    openConflictReview("p1");
    expect(await screen.findByText("You’re in sync")).toBeInTheDocument();
  });
});

describe("in-manuscript banners", () => {
  it("shows the 05D banner and counts the changed paragraphs", async () => {
    setProjectsForTests([project()], COUNTS);
    mockCommands({ sync_conflicts: () => CONFLICTS });
    render(() => <SyncBanners projectId="p1" />);
    expect(await screen.findByText("This chapter was also changed on another device.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Review" })).toBeInTheDocument();
  });
});

describe("00J Open from GitHub", () => {
  it("lists the user's repositories and opens one", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([], COUNTS);
    setRemoteListsForTests(OWN_LIST);
    const opened: Array<{ owner: string; name: string }> = [];
    mockCommands({
      sync_github_projects: () => OWN_LIST,
      sync_open_remote: (a) => {
        opened.push({ owner: a.owner as string, name: a.name as string });
        return project({ id: "p9", title: "When to Retrieve" });
      },
      projects_open: () => null,
      projects_list: () => ({ projects: [], counts: COUNTS }),
    });

    render(() => <OpenFromGithubHost />);
    openOpenFromGithub();
    expect(await screen.findByText("Open from GitHub")).toBeInTheDocument();
    expect(await screen.findByText("masters-thesis")).toBeInTheDocument();
    expect(screen.getByText("~/Thesis/masters-thesis")).toBeInTheDocument();

    fireEvent.click(screen.getByText("masters-thesis"));
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    await waitFor(() => expect(opened).toEqual([{ owner: "lenahoffmann", name: "masters-thesis" }]));
    closeOpenFromGithub();
  });

  it("asks the user to connect GitHub first", async () => {
    setBootstrapForTests(bootstrapFixture({ github: null }));
    setRemoteListsForTests(OWN_LIST);
    mockCommands({ sync_github_projects: () => OWN_LIST });
    render(() => <OpenFromGithubHost />);
    openOpenFromGithub();
    expect(await screen.findByText("Connect GitHub first")).toBeInTheDocument();
    closeOpenFromGithub();
  });
});

describe("connection actions", () => {
  it("relinks to an existing repository", async () => {
    setBootstrapForTests(BOOTSTRAP);
    setProjectsForTests([project()], COUNTS);
    setSyncSettingsForTests("p1", settings());
    router.reset({ kind: "project", projectId: "p1", view: "library" });
    const targets: ConnectTarget[] = [];
    mockCommands({
      github_list_repos: () => ({
        repos: [{ owner: "lenahoffmann", name: "other-thesis", private: true, clone_url: "https://github.com/lenahoffmann/other-thesis.git", html_url: "https://github.com/lenahoffmann/other-thesis", updated_at: null }],
        access_url: "https://github.com/apps/paper-writer/installations/new",
      }),
      sync_connect: (a) => {
        targets.push(a.target as ConnectTarget);
        return { status: "ready", repo: { owner: "lenahoffmann", name: "other-thesis", private: true, clone_url: "https://github.com/lenahoffmann/other-thesis.git", html_url: "https://github.com/lenahoffmann/other-thesis", updated_at: null } };
      },
      sync_settings: () => settings(),
    });

    render(() => <SyncPane />);
    fireEvent.click(await screen.findByRole("button", { name: "Change…" }));
    expect(await screen.findByText("Where your history is backed up")).toBeInTheDocument();
    fireEvent.click(await screen.findByText("lenahoffmann/other-thesis"));
    await waitFor(() =>
      expect(targets).toEqual([{ kind: "existing", url: "https://github.com/lenahoffmann/other-thesis.git" }]),
    );
  });
});
