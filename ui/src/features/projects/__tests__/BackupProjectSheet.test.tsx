import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { toast } from "~/components/Toast";
import { clearMocks, mockCommands } from "~/ipc/mock";
import type { SyncSettings } from "~/ipc/client";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import { resetSyncStoreForTests } from "~/features/sync/store";
import { setBootstrapForTests } from "~/shell/stores";
import { BackupProjectSheetHost, openBackupProjectSheet } from "../backupProjectSheet";

const ACCOUNT = { login: "lenahoffmann", name: "Lena Hoffmann", avatar_url: null, needs_reconnect: false };
const BOOTSTRAP = bootstrapFixture({ github: ACCOUNT, frozen_now: "2026-11-05T13:36:00Z", demo: false });

const SETTINGS: SyncSettings = {
  project_id: "p1",
  repository: null,
  backup: true,
  github_connected: true,
  status: {
    project_id: "p1",
    state: "local-only",
    last_push_at: null,
    ahead_by: 0,
    reason: null,
    next_retry_at: null,
    queued: false,
    milestones_backed_up: 0,
    conflicts: 0,
    large_files: [],
  },
};

const BROWSER = {
  status: "needs-browser" as const,
  owner: "lenahoffmann",
  name: "when-to-retrieve",
  new_repo_url: "https://github.com/new?name=when-to-retrieve",
  access_url: "https://github.com/apps/paper-writer/installations/new",
  installed: false,
  repo_exists: true,
};

const seed = { projectId: "p1", title: "When to Retrieve", repoName: "when-to-retrieve" };

afterEach(() => {
  clearMocks();
  resetSyncStoreForTests();
  toast.list().forEach((t) => toast.dismiss(t.id));
});

describe("00K back up this project", () => {
  it("creates the repository and closes once GitHub is ready", async () => {
    setBootstrapForTests(BOOTSTRAP);
    const targets: unknown[] = [];
    mockCommands({
      sync_connect: (a) => {
        targets.push(a.target);
        return {
          status: "ready",
          repo: {
            owner: "lenahoffmann",
            name: "when-to-retrieve",
            private: true,
            clone_url: "https://github.com/lenahoffmann/when-to-retrieve.git",
            html_url: "https://github.com/lenahoffmann/when-to-retrieve",
            updated_at: null,
          },
        };
      },
      sync_settings: () => SETTINGS,
    });

    render(() => <BackupProjectSheetHost />);
    openBackupProjectSheet(seed);
    expect(await screen.findByText("Keep a copy on GitHub")).toBeInTheDocument();
    await waitFor(() =>
      expect(targets).toEqual([{ kind: "create", name: "when-to-retrieve", is_private: true }]),
    );
    await waitFor(() => expect(toast.list().some((t) => t.title === "Backed up to GitHub")).toBe(true));
  });

  it("shows the two browser steps and “Later” keeps the history on this Mac", async () => {
    setBootstrapForTests(BOOTSTRAP);
    const calls: string[] = [];
    mockCommands({
      sync_connect: () => BROWSER,
      sync_disconnect: () => {
        calls.push("disconnect");
        return SETTINGS;
      },
      sync_settings: () => SETTINGS,
    });

    render(() => <BackupProjectSheetHost />);
    openBackupProjectSheet(seed);
    expect(await screen.findByText("Give Paper Writer access to this repository")).toBeInTheDocument();
    expect(screen.getByText("We’ll continue automatically once both steps are done.")).toBeInTheDocument();
    expect(screen.getByText("when-to-retrieve", { selector: "code" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Later" }));
    await waitFor(() => expect(calls).toEqual(["disconnect"]));
    await waitFor(() => expect(screen.queryByText("Keep a copy on GitHub")).not.toBeInTheDocument());
  });

  it("shows the quiet no-keyring line under a session-only account", async () => {
    setBootstrapForTests(BOOTSTRAP);
    mockCommands({});
    render(() => <BackupProjectSheetHost />);
    openBackupProjectSheet({
      ...seed,
      account: { ...ACCOUNT, keychain: "session-missing" as const },
      setup: BROWSER,
    });
    expect(await screen.findByText("There’s no keyring on this computer to remember it.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "How to fix this" })).toBeInTheDocument();
    expect(screen.getByText("@lenahoffmann · signed in until you quit")).toBeInTheDocument();
  });

  it("deep-links the design state without calling GitHub", async () => {
    setBootstrapForTests(BOOTSTRAP);
    mockCommands({});
    render(() => <BackupProjectSheetHost />);
    openBackupProjectSheet({ ...seed, account: ACCOUNT, setup: BROWSER });
    expect(await screen.findByText("Create the repository on GitHub")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open again" })).toBeInTheDocument();
  });
});
