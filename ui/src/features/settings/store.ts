/**
 * Settings + profile mirrors for the Settings panel (overview §6): changes are
 * applied locally first, persisted with `settings_update` / `profile_update`,
 * and rolled back (with an inline error) if Rust refuses them.
 */
import { createSignal, untrack } from "solid-js";
import { call, commands, type AppError, type Profile, type Result, type Settings } from "~/ipc/client";
import { bootstrap } from "~/shell/stores";
import { isAllPane, isProjectPane, type PaneId } from "./panes";

const [settingsDoc, setSettingsDoc] = createSignal<Settings>({});
const [profileDoc, setProfileDoc] = createSignal<Profile>({});
const [loaded, setLoaded] = createSignal(false);
export { loaded as settingsLoaded, profileDoc, settingsDoc };

/** Seed from the bootstrap (instant), then refresh from Rust. */
export async function loadSettings(): Promise<void> {
  const b = untrack(bootstrap);
  if (b && !untrack(loaded)) {
    setSettingsDoc(b.settings);
    setProfileDoc(b.profile);
  }
  const [s, p] = await Promise.all([call(commands.settingsGet()), call(commands.profileGet())]);
  if (s.ok) setSettingsDoc(s.data);
  if (p.ok) setProfileDoc(p.data);
  setLoaded(true);
}

/**
 * Optimistic document update. `apply` is applied immediately; on error the
 * document is restored if nothing else changed it meanwhile (otherwise it is
 * re-fetched so the UI never shows a value Rust didn't accept).
 */
function createDocUpdater<T>(
  get: () => T,
  set: (v: T) => void,
  persist: (next: T, prev: T) => Promise<Result<T>>,
  refetch: () => Promise<Result<T>>,
) {
  let seq = 0;
  return async (apply: (doc: T) => T, onError?: (e: AppError) => void): Promise<Result<T>> => {
    const prev = untrack(get);
    const next = apply(prev);
    const mine = ++seq;
    set(next);
    const r = await persist(next, prev);
    if (r.ok) {
      if (mine === seq) set(r.data);
      return r;
    }
    if (untrack(get) === next) set(prev);
    else {
      const fresh = await refetch();
      if (fresh.ok) set(fresh.data);
    }
    onError?.(r.error);
    return r;
  };
}

/**
 * The panel's copy may be older than the file on disk: onboarding persists its
 * own progress (`settings.onboarding`) independently. Unless this update
 * changed the onboarding section itself (e.g. "Reset onboarding"), keep the
 * on-disk onboarding state so we never resurrect a stale `done: false`.
 */
async function persistSettings(next: Settings, prev: Settings): Promise<Result<Settings>> {
  if (next.onboarding === prev.onboarding) {
    const current = await call(commands.settingsGet());
    if (current.ok) next = { ...next, onboarding: current.data.onboarding };
  }
  return call(commands.settingsUpdate(next));
}

export const updateSettings = createDocUpdater<Settings>(
  settingsDoc,
  setSettingsDoc,
  persistSettings,
  () => call(commands.settingsGet()),
);

export const updateProfile = createDocUpdater<Profile>(
  profileDoc,
  setProfileDoc,
  (v) => call(commands.profileUpdate(v)),
  () => call(commands.profileGet()),
);

/** Shallow-merge helper for one settings section. */
export function patchGeneral(patch: NonNullable<Settings["general"]>) {
  return (s: Settings): Settings => ({ ...s, general: { ...s.general, ...patch } });
}

/** Deep links: show the Graphics section even when the platform preview is not Linux. */
const [graphicsForced, setGraphicsForced] = createSignal(false);
export const graphicsSectionForced = graphicsForced;
export function requestGraphicsSection() {
  setGraphicsForced(true);
}

/** Deep links: scroll the General pane to its end after it opens. */
const [scrollEnd, setScrollEnd] = createSignal(false);
export function requestSettingsScrollEnd() {
  setScrollEnd(true);
}
export function consumeSettingsScrollEnd(): boolean {
  if (!scrollEnd()) return false;
  setScrollEnd(false);
  return true;
}

/** "⌘," opens the last page used; a project page only while a project is open. */
const [lastPage, setLastPage] = createSignal<PaneId>("general");
const [lastAllPage, setLastAllPage] = createSignal<PaneId>("general");
export function noteSettingsPage(id: PaneId) {
  setLastPage(id);
  if (isAllPane(id)) setLastAllPage(id);
}
export function lastSettingsPage(hasProject: boolean): PaneId {
  const page = lastPage();
  return !hasProject && isProjectPane(page) ? lastAllPage() : page;
}

/** Deep links (20M): open the panel with a search already typed. */
const [pendingSearch, setPendingSearch] = createSignal<string | null>(null);
export function requestSettingsSearch(query: string) {
  setPendingSearch(query);
}
export function consumeSettingsSearch(): string | null {
  const q = pendingSearch();
  if (q !== null) setPendingSearch(null);
  return q;
}

/** Test hook. */
export function resetSettingsStoreForTests(s: Settings = {}, p: Profile = {}) {
  setSettingsDoc(s);
  setProfileDoc(p);
  setLoaded(false);
  setGraphicsForced(false);
  setScrollEnd(false);
  setLastPage("general");
  setLastAllPage("general");
  setPendingSearch(null);
}

/** Readable message for an inline error. */
export function errorText(e: AppError): string {
  return e.kind === "Io" ? `Couldn't save: ${e.message}` : e.message || "Couldn't save the change.";
}
