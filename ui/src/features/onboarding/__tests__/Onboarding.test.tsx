import { fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { setReducedMotionOverride } from "~/design/motion";
import type { Bootstrap, Settings } from "~/ipc/client";
import { clearMocks, mockCommands } from "~/ipc/mock";
import { router } from "~/shell/router";
import { setBootstrapForTests } from "~/shell/stores";
import "..";
import { OnboardingView } from "../Onboarding";
import { resetInstallForTests } from "../install";
import { onboarding, resetOnboardingForTests } from "../state";

function bootstrapAt(step: string | null, extra: Partial<Settings["onboarding"]> = {}): Bootstrap {
  return {
    profile: { name: "Lena Hoffmann", university: "University of Münster", field: "Computer Science", degree: "master" },
    settings: { onboarding: { done: false, step, ...extra } },
    recent_project: null,
    components: { components: [], latest_typst: "0.15.1", typst_ready: false, offline: false },
    github: null,
    demo: true,
    screen: null,
    frozen_now: null,
    app_version: "0.1.0",
    platform: "macos",
    default_folder: "~/Thesis",
    default_typst_version: "0.15.1",
    shortcuts: {},
  };
}

function setup(step: string | null, extra?: Partial<Settings["onboarding"]>, opts: { stored?: Settings } = {}) {
  const saved: Settings[] = [];
  const profiles: unknown[] = [];
  const b = bootstrapAt(step, extra);
  // What Rust currently has on disk (may differ from the launch-time bootstrap).
  let stored: Settings = opts.stored ?? b.settings;
  mockCommands({
    settings_get: () => stored,
    profile_get: () => b.profile,
    github_account: () => null,
    settings_update: ({ settings }) => {
      saved.push(settings as Settings);
      stored = settings as Settings;
      return settings;
    },
    profile_update: ({ profile }) => {
      profiles.push(profile);
      return profile;
    },
    templates_match_university: () => ({
      template_id: "uni-ms-thesis",
      label: "Münster template available",
      unofficial: true,
      disclaimer: "Community template, not endorsed by the University of Münster.",
      university: "University of Münster",
    }),
    components_plan: () => ({ items: [], download_size: 43 << 20, installed_size: 0, offline: false }),
    components_status: () => ({ components: [], latest_typst: "0.15.1", typst_ready: false, offline: false }),
    components_install: () => null,
  });
  setBootstrapForTests(b);
  router.reset({ kind: "onboarding", step: step ?? "welcome" });
  render(() => <OnboardingView route={router.current()} />);
  return { saved, profiles };
}

const lastStep = (saved: Settings[]) => saved.at(-1)?.onboarding?.step;

describe("OnboardingView", () => {
  beforeAll(() => setReducedMotionOverride(true));
  afterAll(() => setReducedMotionOverride(null));
  beforeEach(() => {
    resetOnboardingForTests();
    resetInstallForTests();
  });
  afterEach(() => clearMocks());

  it("resumes at the persisted step with the matching dot", () => {
    setup("writing-engine");
    expect(screen.getByRole("heading", { name: "How do you want to write?" })).toBeInTheDocument();
    const dots = screen.getByRole("progressbar", { name: "Setup progress" });
    expect(dots).toHaveAttribute("aria-valuemax", "8");
    expect(dots).toHaveAttribute("aria-valuenow", "3");
    expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument();
  });

  it("offers LaTeX and Both for real and persists the engine", async () => {
    const { saved } = setup("writing-engine");
    expect(screen.queryByText("Coming soon")).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: /^LaTeX/ }));
    expect(screen.getByRole("radio", { name: /^LaTeX/ })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "installing" }));
    await waitFor(() => expect(saved.at(-1)?.onboarding?.engine).toBe("latex"));
  });

  it("has no Back on the first step", () => {
    setup(null);
    expect(screen.getByRole("heading", { name: "Welcome to Paper Writer" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  });

  it("Enter = primary: advances from a text field and persists step + profile", async () => {
    const { saved, profiles } = setup("about-you");
    const name = screen.getByRole("textbox", { name: "Full name" });
    fireEvent.input(name, { target: { value: "Lena H." } });
    fireEvent.keyDown(name, { key: "Enter" });
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "writing-engine" }));
    await waitFor(() => expect(lastStep(saved)).toBe("writing-engine"));
    expect(profiles.at(-1)).toMatchObject({ name: "Lena H." });
  });

  it("Esc does nothing; Back reverses", async () => {
    const { saved } = setup("writing-engine");
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(router.current()).toEqual({ kind: "onboarding", step: "writing-engine" });
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "about-you" }));
    await waitFor(() => expect(lastStep(saved)).toBe("about-you"));
  });

  it("starts cleanly after Settings › Reset onboarding (stale bootstrap, fresh settings on disk)", async () => {
    const stored: Settings = { general: { show_launch_quote: false }, onboarding: { done: false, step: null } };
    // Launch-time bootstrap still says done; the user reset onboarding mid-session.
    const { saved } = setup(null, { done: true }, { stored });
    expect(screen.getByRole("heading", { name: "Welcome to Paper Writer" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Get started" }));
    await waitFor(() => expect(lastStep(saved)).toBe("about-you"));
    const doc = saved.at(-1)!;
    expect(doc.onboarding?.done).toBe(false);
    expect(doc.general?.show_launch_quote).toBe(false);
  });

  it("“Only on this Mac” skips 11F and persists the choice", async () => {
    const { saved } = setup("version-control");
    fireEvent.click(screen.getByRole("radio", { name: /Only on this Mac/ }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => expect(router.current()).toEqual({ kind: "onboarding", step: "import-library" }));
    expect(onboarding.backupChoice).toBe("local");
    await waitFor(() => expect(saved.at(-1)?.onboarding).toMatchObject({ backup_choice: "local", step: "import-library" }));
    expect(screen.getByRole("progressbar", { name: "Setup progress" })).toHaveAttribute("aria-valuemax", "7");
  });
});
