/**
 * Onboarding state (Issue 1 §8). One store for the whole flow so steps can read
 * each other's answers (11G summarises everything). Every answer that must
 * survive a relaunch is persisted right away:
 *
 *   - `Profile` (11B) → `profile_update`
 *   - `Settings.onboarding.{step, backup_choice, pending_repo, done}` → `settings_update`
 *
 * Writes are serialised (one in flight, latest wins) because `settings_update`
 * replaces the whole document.
 */
import { createSignal } from "solid-js";
import { createStore, produce } from "solid-js/store";
import {
  call,
  commands,
  type Bootstrap,
  type Degree,
  type GithubAccount,
  type OnboardingState,
  type PendingRepo,
  type Profile,
  type ProjectKind,
  type RepoSetup,
  type Settings,
  type UniversityMatch,
} from "~/ipc/client";

export type BackupChoice = "github" | "local";

/** 11C choice: Typst, LaTeX, or both installed. */
export type EngineChoice = "typst" | "latex" | "both";

const ENGINE_CHOICES: readonly EngineChoice[] = ["typst", "latex", "both"];
export const isEngineChoice = (v: unknown): v is EngineChoice => ENGINE_CHOICES.includes(v as EngineChoice);

/** `github_create_repo` answered "needs the browser" (11F two-step panel). */
export type BrowserSetup = Extract<RepoSetup, { status: "needs-browser" }>;

export type OnboardingData = {
  /** Draft of `profile.toml` (11B). */
  profile: Profile;
  /** Live result of `templates_match_university` for `profile.university`. */
  match: UniversityMatch | null;
  /** 11C choice. Persisted so a relaunch at 11D installs the right components. */
  engine: EngineChoice;
  /** 11E choice, persisted when the user moves on (`null` = decide later). */
  backupChoice: BackupChoice | null;
  /** "Decide later" was chosen on 11E in this session (skips 11F; not persisted). */
  decidedLater: boolean;
  /** Signed-in GitHub account (device flow on 11E / 11F). */
  account: GithubAccount | null;
  /** 11F draft. */
  repo: { name: string; isPrivate: boolean; autoBackup: boolean };
  /** Repo prepared on 11F that the first project binds to. */
  pendingRepo: PendingRepo | null;
  /** 11F browser steps in progress (create on github.com, give the app access). Not persisted. */
  browser: BrowserSetup | null;
  /** Which browser steps the user already opened on github.com (drives the "next step" highlight). */
  browserOpened: { create: boolean; access: boolean };
  /**
   * Filled by the "Bring your papers" step (step 7, `steps/BringYourPapers`). 11G shows
   * "N papers imported from <source>" when set, "Empty — add papers anytime" otherwise.
   */
  library: { imported: number; source: string } | null;
};

const empty = (): OnboardingData => ({
  profile: {},
  match: null,
  engine: "typst",
  backupChoice: null,
  decidedLater: false,
  account: null,
  repo: { name: "", isPrivate: true, autoBackup: true },
  pendingRepo: null,
  browser: null,
  browserOpened: { create: false, access: false },
  library: null,
});

/** `StagedLibraryImport.source` → 11G wording (matches `steps/BringYourPapers` SOURCE_LABEL). */
const STAGED_SOURCE: Record<string, string> = { zotero: "Zotero", bibtex: "a BibTeX file", folder: "a PDF folder" };

const [data, setData] = createStore<OnboardingData>(empty());
export { data as onboarding, setData as setOnboarding };

// ── Fixture mode (deep links) ────────────────────────────────────────────────
// `--screen 11X` seeds the store with the design's state; side effects (IPC
// writes, installs, autofocus) are skipped so the snapshot is deterministic.
let fixture = false;
export const isFixture = () => fixture;
export function setFixture(on: boolean) {
  fixture = on;
}
/** Field drawn with the focus ring in a deep-link screenshot (11B university, 11F repository). */
export const [fixtureFocus, setFixtureFocus] = createSignal<"university" | "repo" | null>(null);

// ── Init from bootstrap ──────────────────────────────────────────────────────
let settingsDoc: Settings = {};
let initialised = false;

/** Load persisted answers once (idempotent). */
export function initOnboarding(b: Bootstrap | null, force = false) {
  if (initialised && !force) return;
  initialised = true;
  settingsDoc = structuredCloneSafe(b?.settings ?? {});
  const ob = settingsDoc.onboarding ?? {};
  const profile = { ...(b?.profile ?? {}) };
  setData({
    ...empty(),
    profile,
    engine: isEngineChoice(ob.engine) ? ob.engine : "typst",
    backupChoice: ob.backup_choice === "github" || ob.backup_choice === "local" ? ob.backup_choice : null,
    account: b?.github ?? null,
    pendingRepo: ob.pending_repo ?? null,
    // A step-7 import staged before a relaunch still shows on 11G.
    library: ob.library_import
      ? { imported: ob.library_import.items, source: STAGED_SOURCE[ob.library_import.source] ?? ob.library_import.source }
      : null,
  });
  setData("repo", "name", ob.pending_repo?.name ?? defaultRepoName(profile.degree));
  if (ob.pending_repo) {
    setData("repo", {
      isPrivate: ob.pending_repo.private,
      autoBackup: ob.pending_repo.auto_backup,
    });
  }
}

/** Test hook: forget everything. */
export function resetOnboardingForTests() {
  initialised = false;
  fixture = false;
  setFixtureFocus(null);
  settingsDoc = {};
  setData(empty());
}

function structuredCloneSafe<T>(v: T): T {
  return JSON.parse(JSON.stringify(v)) as T;
}

// ── Persistence ──────────────────────────────────────────────────────────────
let chain: Promise<unknown> = Promise.resolve();

function enqueue(run: () => Promise<unknown>): Promise<void> {
  const next = chain.then(run, run);
  chain = next.catch(() => undefined);
  return next.then(() => undefined);
}

/**
 * Merge `patch` into `Settings.onboarding` and persist. The document is
 * re-read first (`settings_update` replaces it whole), so changes made
 * elsewhere meanwhile (Settings panel, "Reset onboarding") are never
 * overwritten with a stale copy.
 */
export function saveOnboarding(patch: Partial<OnboardingState>): Promise<void> {
  settingsDoc = { ...settingsDoc, onboarding: { ...(settingsDoc.onboarding ?? {}), ...patch } };
  if (fixture) return Promise.resolve();
  return enqueue(async () => {
    const fresh = await call(commands.settingsGet());
    const base = fresh.ok ? fresh.data : settingsDoc;
    const doc: Settings = { ...base, onboarding: { ...(base.onboarding ?? {}), ...patch } };
    settingsDoc = structuredCloneSafe(doc);
    const r = await call(commands.settingsUpdate(doc));
    if (!r.ok) console.warn("[onboarding] settings_update failed", r.error);
  });
}

/**
 * Refresh from Rust after `initOnboarding(bootstrap)`: the bootstrap is from
 * launch and may be stale (e.g. Settings › "Reset onboarding" mid-session, or a
 * profile edited in Settings). Fields the user already changed are kept.
 */
export async function refreshOnboarding(): Promise<void> {
  if (fixture) return;
  const before = structuredCloneSafe(data.profile);
  const choiceBefore = data.backupChoice;
  const repoBefore = data.pendingRepo;
  const accountBefore = data.account;
  const [s, p, a] = await Promise.all([
    call(commands.settingsGet()),
    call(commands.profileGet()),
    call(commands.githubAccount()),
  ]);
  if (fixture) return;
  // Anything the user changed while we were fetching wins over the fetched copy.
  if (s.ok && data.backupChoice === choiceBefore && data.pendingRepo === repoBefore) {
    const ob = s.data.onboarding ?? {};
    setData({
      backupChoice: ob.backup_choice === "github" || ob.backup_choice === "local" ? ob.backup_choice : null,
      pendingRepo: ob.pending_repo ?? null,
    });
  }
  if (p.ok && JSON.stringify(before) === JSON.stringify(data.profile)) {
    setData("profile", { ...p.data });
    if (!data.pendingRepo) setData("repo", "name", defaultRepoName(p.data.degree));
  }
  if (a.ok && data.account === accountBefore) setData("account", a.data);
}

/** Persist the profile draft (11B). */
export function saveProfile(): Promise<void> {
  if (fixture) return Promise.resolve();
  const p = structuredCloneSafe(data.profile);
  return enqueue(async () => {
    const r = await call(commands.profileUpdate(p));
    if (!r.ok) console.warn("[onboarding] profile_update failed", r.error);
  });
}

export function persistedOnboarding(): OnboardingState {
  return settingsDoc.onboarding ?? {};
}

export function updateProfile(patch: Partial<Profile>) {
  setData(
    "profile",
    produce((p) => Object.assign(p, patch)),
  );
}

// ── Derived values ───────────────────────────────────────────────────────────
export function firstName(): string | null {
  const name = data.profile.name?.trim();
  return name ? (name.split(/\s+/)[0] ?? null) : null;
}

/** 11F default repository name from the degree (`masters-thesis`). */
export function defaultRepoName(degree: Degree | null | undefined): string {
  switch (degree) {
    case "bachelor":
      return "bachelors-thesis";
    case "master":
      return "masters-thesis";
    case "phd":
      return "phd-dissertation";
    default:
      return "thesis";
  }
}

/** Project kind for the first project (11G → 00C prefill). */
export function kindFromDegree(degree: Degree | null | undefined): ProjectKind | undefined {
  switch (degree) {
    case "bachelor":
      return "bachelors-thesis";
    case "master":
      return "masters-thesis";
    case "phd":
      return "phd-dissertation";
    default:
      return undefined;
  }
}

/**
 * Template (and variant) for the first project: LaTeX Thesis / Blank LaTeX
 * for LaTeX, else the matched university template when it fits.
 */
export function templateFor(
  match: UniversityMatch | null,
  degree: Degree | null | undefined,
  engine: EngineChoice = "typst",
) {
  if (engine === "latex") {
    const variant = degree === "bachelor" ? "bachelor" : "master";
    return { templateId: "latex-thesis", templateVariant: variant };
  }
  if (match && (degree === "master" || degree === "bachelor")) {
    return { templateId: match.template_id, templateVariant: degree };
  }
  if (match && !degree) return { templateId: match.template_id, templateVariant: "master" };
  return { templateId: "plain-report", templateVariant: null };
}

/**
 * Components a setup installs (11C → 11D). LaTeX brings TeX Live + the LaTeX
 * Thesis; "Both" also keeps the Typst engine, citation styles and the matched
 * Typst template.
 */
export function componentIdsFor(engine: EngineChoice, match: UniversityMatch | null): string[] {
  const typst = ["typst-engine", "fonts-thesis", "styles-csl"];
  const latex = ["fonts-thesis", "tex", "template:latex-thesis"];
  if (engine === "latex") return latex;
  const matched = match ? [`template:${match.template_id}`] : [];
  if (engine === "both") return ["typst-engine", "fonts-thesis", "tex", "styles-csl", ...matched, "template:latex-thesis"];
  return [...typst, ...matched];
}

/** Typst-only ids (kept for callers/tests that predate the engine choice). */
export function typstComponentIds(match: UniversityMatch | null): string[] {
  return componentIdsFor("typst", match);
}
