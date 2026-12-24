/**
 * Deep links 11A–11G + 11P (Issue 3 step 7) (`--screen 11X`): deterministic onboarding states that
 * match the Paper artboards (with the Münster copy, overview §1.4). The store
 * is seeded *before* the route opens (fixture mode: no IPC writes, no
 * installs, no network, no autofocus), so the snapshot needs no network.
 */
import { UNOFFICIAL_DISCLAIMER } from "~/components";
import type { Bootstrap, ComponentStatus, GithubAccount, UniversityMatch } from "~/ipc/client";
import type { Route } from "~/shell/router";
import { registerScreen, type ScreenContext } from "~/shell/screens";
import { setFlowForTests } from "./deviceFlow";
import { resetInstallForTests, setInstall } from "./install";
import { setWaitForTests } from "./repoAccess";
import { DEMO_ZOTERO, setFixtureZoteroScan } from "./steps/BringYourPapers";
import {
  componentIdsFor,
  initOnboarding,
  setFixture,
  setFixtureFocus,
  setOnboarding,
  type EngineChoice,
} from "./state";

const MB = 1 << 20;

export const DEMO_MATCH: UniversityMatch = {
  template_id: "uni-ms-thesis",
  label: "Münster template available",
  unofficial: true,
  disclaimer: UNOFFICIAL_DISCLAIMER,
  university: "University of Münster",
};

export const DEMO_ACCOUNT: GithubAccount = {
  login: "lenahoffmann",
  name: "Lena Hoffmann",
  avatar_url: null,
  needs_reconnect: false,
};

function component(id: string, label: string, detail: string | null, version: string, size: number): ComponentStatus {
  return { id, label, detail, version, installed_version: null, size, installed_size: size * 2, bundled: false, state: { phase: "not-installed" } };
}

/** The four Typst 11D rows (sizes as in the demo manifest: 12 + 28 + 1 + 2 MB) plus LaTeX. */
function demoComponents(b: Bootstrap | null): ComponentStatus[] {
  const typst = b?.components.latest_typst ?? "0.15.1";
  const tex =
    b?.components.components.find((c) => c.id === "tex") ??
    component("tex", "TeX Live", "pdfLaTeX · XeLaTeX · LuaLaTeX · biber", "2026", 205 * MB);
  return [
    component("typst-engine", "Typst compiler", "Turns your text into a PDF", typst, 12 * MB),
    component("fonts-thesis", "Thesis fonts", "Libertinus, New Computer Modern", "1", 28 * MB),
    component("styles-csl", "Citation styles", "IEEE, APA, Chicago", "1", 1 * MB),
    component("template:uni-ms-thesis", "Münster thesis template", "Title page, margins and fonts set up for you", "0.1.0+tw.1", 2 * MB),
    { ...tex, detail: tex.detail ?? "pdfLaTeX · XeLaTeX · LuaLaTeX · biber" },
    component("template:latex-thesis", "LaTeX Thesis template", "Title page, margins and fonts set up for you", "0.1.0+tw.1", 2 * MB),
  ];
}

/** Common seed: Lena's profile (demo world), Münster match, nothing chosen yet. */
function seed(ctx: ScreenContext, engine: EngineChoice = "typst") {
  setFixture(true);
  resetInstallForTests();
  setFlowForTests({ phase: "idle" });
  setWaitForTests({ phase: "idle" });
  setFixtureFocus(null);
  initOnboarding(ctx.bootstrap, true);
  setOnboarding({
    profile: {
      name: "Lena Hoffmann",
      university: "University of Münster",
      field: "Computer Science",
      degree: "master",
      writing_language: "english",
    },
    match: DEMO_MATCH,
    engine,
    backupChoice: null,
    decidedLater: false,
    account: null,
    pendingRepo: null,
    browser: null,
    browserOpened: { create: false, access: false },
    library: null,
  });
  setOnboarding("repo", { name: "masters-thesis", isPrivate: true, autoBackup: true });
  const items = demoComponents(ctx.bootstrap);
  setInstall("plan", {
    items,
    download_size: items.reduce((n, c) => n + c.size, 0),
    installed_size: items.reduce((n, c) => n + c.installed_size, 0),
    offline: false,
  });
}

const at = (step: string): Route => ({ kind: "onboarding", step });

function screen(
  code: string,
  step: string,
  description: string,
  extra?: (ctx: ScreenContext) => void,
  engine: EngineChoice = "typst",
) {
  registerScreen(code, {
    description,
    route: (ctx) => {
      seed(ctx, engine);
      extra?.(ctx);
      return at(step);
    },
  });
}

/** The LaTeX 11D rows: fonts done, TeX Live downloading, LaTeX Thesis waiting. */
function latexInstallRows(ctx: ScreenContext) {
  const items = demoComponents(ctx.bootstrap);
  const row = (id: string) => {
    const c = items.find((x) => x.id === id)!;
    return { id: c.id, label: c.label, detail: c.detail, version: c.version, size: c.size };
  };
  const fonts = row("fonts-thesis");
  const tex = row("tex");
  const template = row("template:latex-thesis");
  const bytes = Math.round(tex.size * 0.58);
  const remaining = tex.size - bytes + template.size;
  return {
    rows: [
      { ...fonts, state: { phase: "installed" as const } },
      { ...tex, state: { phase: "downloading" as const, bytes, total: tex.size } },
      { ...template, state: { phase: "not-installed" as const } },
    ],
    running: true,
    // About 2 minutes left.
    bytesPerSec: remaining / 120,
  };
}

function latexAllSetRows(ctx: ScreenContext) {
  const items = demoComponents(ctx.bootstrap);
  return componentIdsFor("latex", DEMO_MATCH)
    .map((id) => items.find((c) => c.id === id))
    .filter((c): c is ComponentStatus => !!c)
    .map((c) => ({
      id: c.id,
      label: c.label,
      detail: c.detail,
      version: c.version,
      size: c.size,
      state: { phase: "installed" as const },
    }));
}

export function registerOnboardingScreens() {
  screen("11A", "welcome", "Onboarding: Welcome");
  screen("11B", "about-you", "Onboarding: About you (university focused, Münster chip)", () => setFixtureFocus("university"));
  screen("11C", "writing-engine", "Onboarding: How do you want to write?");
  screen("11C-tex", "writing-engine", "Onboarding: Writing engine (LaTeX picked)", undefined, "latex");
  screen("11D", "installing", "Onboarding: Setting up Typst (mid-install, 18 of 28 MB)", (ctx) => {
    const [typst, fonts, styles, template] = demoComponents(ctx.bootstrap).map((c) => ({
      id: c.id,
      label: c.label,
      detail: c.detail,
      version: c.version,
      size: c.size,
      state: c.state,
    }));
    typst!.state = { phase: "installed" };
    fonts!.state = { phase: "downloading", bytes: 18 * MB, total: 28 * MB };
    // Remaining 10 + 1 + 2 MB at this rate = "About 30 seconds left".
    setInstall({ rows: [typst!, fonts!, styles!, template!], running: true, bytesPerSec: (13 * MB) / 30 });
  });
  screen("11D-tex", "installing", "Onboarding: Setting up LaTeX (mid-install, 64 of 110 MB)", (ctx) => {
    setInstall(latexInstallRows(ctx));
  }, "latex");
  screen("11E", "version-control", "Onboarding: Never lose your work");
  screen("11F", "github-connected", "Onboarding: Connected to GitHub (lenahoffmann)", () => {
    setOnboarding({ account: DEMO_ACCOUNT, backupChoice: "github" });
    setFixtureFocus("repo");
  });
  registerScreen("17B-onboarding", {
    description: "Onboarding: Connected to GitHub (Linux, no keyring)",
    route: (ctx) => {
      seed(ctx);
      // The keychain state comes from the backend demo seam (bootstrap account).
      setOnboarding({ account: ctx.bootstrap?.github ?? DEMO_ACCOUNT, backupChoice: "github" });
      setFixtureFocus("repo");
      return at("github-connected");
    },
  });
  screen("11F-browser", "github-connected", "Onboarding: GitHub browser steps (create repo, give access)", () => {
    setOnboarding({
      account: DEMO_ACCOUNT,
      backupChoice: "github",
      browser: {
        status: "needs-browser",
        owner: "lenahoffmann",
        name: "masters-thesis",
        new_repo_url:
          "https://github.com/new?owner=%40me&name=masters-thesis&visibility=private&description=Thesis+%E2%80%94+created+with+Thesis+Writer",
        access_url: "https://github.com/apps/paper-writer/installations/new",
        installed: false,
        repo_exists: false,
      },
      // The user created the repository; giving access is the next step.
      browserOpened: { create: true, access: false },
    });
    setWaitForTests({ phase: "waiting" });
  });
  screen("11P", "import-library", "Onboarding: Bring your papers (Zotero detected, 214 items)", () => {
    setFixtureZoteroScan(DEMO_ZOTERO);
    setOnboarding({ account: DEMO_ACCOUNT, backupChoice: "github" });
  });
  screen("11G", "all-set", "Onboarding: You're all set", (ctx) => {
    setOnboarding({
      account: DEMO_ACCOUNT,
      backupChoice: "github",
      pendingRepo: {
        owner: "lenahoffmann",
        name: "masters-thesis",
        private: true,
        clone_url: "https://github.com/lenahoffmann/masters-thesis.git",
        auto_backup: true,
      },
      // Design state after "Bring your papers" (step 7) imported from Zotero.
      library: { imported: 214, source: "Zotero" },
    });
    setInstall({
      rows: demoComponents(ctx.bootstrap).map((c) => ({
        id: c.id,
        label: c.label,
        detail: c.detail,
        version: c.version,
        size: c.size,
        state: { phase: "installed" as const },
      })),
    });
  });
  screen("11G-tex", "all-set", "Onboarding: All set (LaTeX)", (ctx) => {
    setOnboarding({
      account: DEMO_ACCOUNT,
      backupChoice: "github",
      pendingRepo: {
        owner: "lenahoffmann",
        name: "masters-thesis",
        private: true,
        clone_url: "https://github.com/lenahoffmann/masters-thesis.git",
        auto_backup: true,
      },
      library: { imported: 214, source: "Zotero" },
    });
    setInstall({ rows: latexAllSetRows(ctx) });
  }, "latex");
}
