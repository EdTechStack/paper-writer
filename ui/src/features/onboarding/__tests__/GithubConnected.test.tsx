import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { setReducedMotionOverride } from "~/design/motion";
import type { Bootstrap, RepoInfo, RepoSetup, Settings } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";
import "..";
import { OnboardingView } from "../Onboarding";
import { resetInstallForTests } from "../install";
import { onboarding, resetOnboardingForTests, setFixture, setOnboarding } from "../state";
import { GithubConnected } from "../steps/GithubConnected";
import { VersionControl } from "../steps/VersionControl";

const account = { login: "lenahoffmann", name: "Lena Hoffmann", avatar_url: null, needs_reconnect: false };

const repo: RepoInfo = {
  owner: "lenahoffmann",
  name: "masters-thesis",
  private: true,
  clone_url: "https://github.com/lenahoffmann/masters-thesis.git",
  html_url: "https://github.com/lenahoffmann/masters-thesis",
  updated_at: "2026-11-05T10:00:00Z",
};

const needsBrowser: RepoSetup = {
  status: "needs-browser",
  owner: "lenahoffmann",
  name: "masters-thesis",
  new_repo_url: "https://github.com/new?owner=%40me&name=masters-thesis&visibility=private",
  access_url: "https://github.com/apps/paper-writer/installations/new",
  installed: false,
  repo_exists: false,
};

function setup(create: () => RepoSetup, waitResult: () => Promise<RepoInfo>) {
  const saved: Settings[] = [];
  const opened: string[] = [];
  const waits: unknown[] = [];
  let cancelled = 0;
  const settings: Settings = { onboarding: { done: false, step: "github-connected", backup_choice: "github" } };
  const b: Bootstrap = {
    profile: { name: "Lena Hoffmann", degree: "master" },
    settings,
    recent_project: null,
    components: { components: [], latest_typst: "0.15.1", typst_ready: false, offline: false },
    github: account,
    demo: true,
    screen: null,
    frozen_now: null,
    app_version: "0.1.0",
    platform: "macos",
    default_folder: "~/Thesis",
    default_typst_version: "0.15.1",
    shortcuts: {},
  };
  let stored = settings;
  mockCommands({
    settings_get: () => stored,
    profile_get: () => b.profile,
    github_account: () => account,
    settings_update: ({ settings }) => {
      saved.push(settings as Settings);
      stored = settings as Settings;
      return settings;
    },
    github_check_name: () => ({ status: "available" }),
    github_create_repo: () => create(),
    github_wait_repo_access: (args) => {
      waits.push(args.name);
      return waitResult();
    },
    github_cancel_wait: () => {
      cancelled++;
      return null;
    },
    github_open_url: ({ url }) => {
      opened.push(url as string);
      return null;
    },
  });
  setBootstrapForTests(b);
  router.reset({ kind: "onboarding", step: "github-connected" });
  render(() => <OnboardingView route={router.current()} />);
  return { saved, opened, waits, cancelled: () => cancelled };
}

describe("11F with a GitHub App (needs-browser)", () => {
  beforeAll(() => setReducedMotionOverride(true));
  afterAll(() => setReducedMotionOverride(null));
  beforeEach(() => {
    resetOnboardingForTests();
    resetInstallForTests();
  });
  afterEach(() => clearMocks());

  it("opens GitHub for the next step, highlights it, then advances once access is granted", async () => {
    let grant!: (r: RepoInfo) => void;
    const access = new Promise<RepoInfo>((r) => (grant = r));
    const { saved, opened, waits } = setup(
      () => needsBrowser,
      () => access,
    );

    fireEvent.click(await screen.findByRole("button", { name: "Create repository & continue" }));

    expect(await screen.findByText("Create the repository on GitHub")).toBeInTheDocument();
    expect(screen.getByText("Give Paper Writer access to this repository")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Repository name" })).toBeNull();
    await waitFor(() => expect(waits).toEqual(["masters-thesis"]));
    // Step 1 opens right away (the user just asked to create the repository) …
    await waitFor(() => expect(opened).toEqual([needsBrowser.new_repo_url]));
    // … so the big button is now the next thing to do: step 2.
    const giveAccess = await screen.findByRole("button", { name: "Give access on GitHub" });
    expect(screen.getByText("Next")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open again" })).toBeInTheDocument();

    fireEvent.click(giveAccess);
    await waitFor(() => expect(opened).toEqual([needsBrowser.new_repo_url, needsBrowser.access_url]));
    expect(await screen.findByRole("button", { name: "Check again" })).toBeInTheDocument();
    expect(screen.getByText(/Waiting for you to finish on GitHub/)).toHaveTextContent(
      "github.com/lenahoffmann/masters-thesis",
    );
    expect(screen.queryByText("Next")).toBeNull();

    grant(repo);
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "import-library" }));
    expect(onboarding.pendingRepo).toMatchObject({ owner: "lenahoffmann", name: "masters-thesis", private: true });
    expect(onboarding.browser).toBeNull();
    await waitFor(() =>
      expect(saved.at(-1)?.onboarding).toMatchObject({
        backup_choice: "github",
        pending_repo: { name: "masters-thesis", clone_url: repo.clone_url },
      }),
    );
  });

  it("Cancel stops waiting and returns to the form", async () => {
    const { cancelled } = setup(
      () => needsBrowser,
      () => new Promise<RepoInfo>(() => {}),
    );
    fireEvent.click(await screen.findByRole("button", { name: "Create repository & continue" }));
    expect(await screen.findByText("Create the repository on GitHub")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("textbox", { name: "Repository name" })).toBeInTheDocument();
    await waitFor(() => expect(cancelled()).toBe(1));
    expect(router.current()).toEqual({ kind: "onboarding", step: "github-connected" });
  });

  it("skips straight to giving access when the repository already exists", async () => {
    const { opened } = setup(
      () => ({ ...needsBrowser, installed: true, repo_exists: true }),
      () => new Promise<RepoInfo>(() => {}),
    );
    fireEvent.click(await screen.findByRole("button", { name: "Create repository & continue" }));
    expect(await screen.findByText("Done")).toBeInTheDocument();
    await waitFor(() => expect(opened).toEqual([needsBrowser.access_url]));
    expect(screen.queryByRole("button", { name: "Create repository on GitHub" })).toBeNull();
    expect(await screen.findByRole("button", { name: "Check again" })).toBeInTheDocument();
  });

  it("ready: continues right away", async () => {
    setup(
      () => ({ status: "ready", repo }),
      () => Promise.reject(new Error("not called")),
    );
    fireEvent.click(await screen.findByRole("button", { name: "Create repository & continue" }));
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "import-library" }));
    expect(onboarding.pendingRepo?.clone_url).toBe(repo.clone_url);
  });
});

describe("backup copy (11E/11F)", () => {
  afterEach(() => resetOnboardingForTests());

  it("11E says nothing about versions and has no export toggle", () => {
    resetOnboardingForTests();
    setBootstrapForTests(bootstrapFixture({ github: account, frozen_now: "2026-11-05T13:36:00Z", demo: true }));
    render(() => <VersionControl next={() => {}} back={() => {}} />);
    expect(screen.getByText("Never lose your work")).toBeInTheDocument();
    expect(screen.getByText(/Everything you write, note and highlight is kept in history/)).toBeInTheDocument();
    expect(screen.getByText("Open your project on another Mac")).toBeInTheDocument();
    expect(screen.queryByText(/version/i, { selector: "legend, span, div" })).not.toBeInTheDocument();
  });

  it("11F shows the quiet no-keyring line under a session-only account", () => {
    resetOnboardingForTests();
    setFixture(true);
    setOnboarding({
      account: { ...account, keyring: "session-missing" },
      repo: { name: "masters-thesis", isPrivate: true, autoBackup: true },
    });
    render(() => <GithubConnected next={() => {}} back={() => {}} />);
    expect(screen.getByText("There’s no keyring on this computer to remember it.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "How to fix this" })).toBeInTheDocument();
    expect(screen.getByText("@lenahoffmann · signed in until you quit")).toBeInTheDocument();
  });

  it("11F removes the export-version toggle and updates the copy", () => {
    resetOnboardingForTests();
    setFixture(true);
    setOnboarding({ account, repo: { name: "masters-thesis", isPrivate: true, autoBackup: true } });
    render(() => <GithubConnected next={() => {}} back={() => {}} />);
    expect(screen.getByText("A few minutes after you change something")).toBeInTheDocument();
    expect(screen.getByText("Only you can see your writing and notes")).toBeInTheDocument();
    expect(screen.queryByText("Save a version when you export a PDF")).not.toBeInTheDocument();
    expect(screen.queryByText("Every hour while you work")).not.toBeInTheDocument();
  });
});
