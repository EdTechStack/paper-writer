/**
 * "This project" settings mirror (Issue 13 §4): one entry per project id,
 * filled by `project_settings_get` and changed optimistically through
 * `project_settings_update`. Every save carries the id of the page that
 * started it, so switching projects mid-save never writes another project and
 * never paints one project's answer over the other.
 *
 * Staleness (review fix A2/A3): the cached value shows at once, but every page
 * mount and every `projects://changed` re-reads Rust. With two saves in flight
 * an older answer paints nothing; the newest answer paints its data; when the
 * newest save fails the page re-reads Rust and falls back to the last value
 * Rust confirmed.
 */
import { createStore } from "solid-js/store";
import {
  call,
  commands,
  events,
  type AppError,
  type ProjectSettingChange,
  type ProjectSettings,
  type Result,
} from "~/ipc/client";
import { router } from "~/shell/router";
import { projectById, refetchProjects, type ProjectsState } from "~/shell/stores";

type Entry = { data: ProjectSettings | null; error: AppError | null; loading: boolean };

const [entries, setEntries] = createStore<Record<string, Entry>>({});
const confirmed: Record<string, ProjectSettings | null> = {};
const writeSeq: Record<string, number> = {};
const readSeq: Record<string, number> = {};
const pendingWrites: Record<string, number> = {};

export type ProjectSettingsEntry = Entry;

const copy = (p: ProjectSettings | null | undefined): ProjectSettings | null =>
  p ? { ...p, spell_languages: p.spell_languages ? [...p.spell_languages] : null } : null;

/** The open project (project or reader route); null on All Projects, onboarding, … */
export function openProjectId(): string | null {
  const r = router.current();
  return r.kind === "project" || r.kind === "reader" ? r.projectId : null;
}

/** Short name of a project for "This project" and the scope line. */
export function projectShortName(p: Pick<ProjectsState["list"][number], "short_title" | "title"> | undefined): string {
  return p?.short_title ?? p?.title ?? "";
}

export function projectSettingsEntry(id: string | null | undefined): Entry | undefined {
  return id ? entries[id] : undefined;
}

export function projectSettingsOf(id: string | null | undefined): ProjectSettings | null {
  return id ? (entries[id]?.data ?? null) : null;
}

/**
 * Keep showing the cached value at once, then always re-read Rust. A read
 * never paints over a save that is in flight or over a newer read.
 */
export async function loadProjectSettings(id: string | null | undefined, _force = false): Promise<ProjectSettings | null> {
  if (!id) return null;
  const cur = entries[id];
  const read = (readSeq[id] = (readSeq[id] ?? 0) + 1);
  setEntries(id, { data: cur?.data ?? null, error: null, loading: true });
  const r = await call(commands.projectSettingsGet(id));
  const pending = (pendingWrites[id] ?? 0) > 0;
  const latestRead = (readSeq[id] ?? 0) === read;
  if (r.ok) {
    if (!pending && latestRead) {
      confirmed[id] = copy(r.data);
      setEntries(id, { data: copy(r.data), error: null, loading: false });
    }
    return r.data;
  }
  if (!pending && latestRead) {
    setEntries(id, { data: cur?.data ?? null, error: r.error, loading: false });
  }
  return cur?.data ?? null;
}

/** Local optimistic projection of one change. */
export function applyProjectChange(prev: ProjectSettings, change: ProjectSettingChange): ProjectSettings {
  switch (change.setting) {
    case "kind":
      return { ...prev, kind: change.value };
    case "field":
      return { ...prev, field: change.value?.trim() || null };
    case "due":
      return { ...prev, due: change.value ?? null };
    case "page_limit":
      return { ...prev, page_limit: change.value ?? null };
    case "status":
      return { ...prev, status: change.value };
    case "spell_languages":
      return { ...prev, spell_languages: change.value ?? null };
    case "default_preset":
      return { ...prev, default_preset: change.value ?? null };
  }
}

/**
 * Save one change of project `projectId` (captured by the caller). The page
 * shows the optimistic value until this returns; on failure it re-reads Rust
 * (or the last confirmed value) and `onError` gets the reason.
 */
export async function updateProjectSetting(
  projectId: string,
  change: ProjectSettingChange,
  onError?: (e: AppError) => void,
): Promise<Result<ProjectSettings>> {
  const current = entries[projectId]?.data;
  const mine = (writeSeq[projectId] = (writeSeq[projectId] ?? 0) + 1);
  pendingWrites[projectId] = (pendingWrites[projectId] ?? 0) + 1;
  if (current) setEntries(projectId, "data", applyProjectChange(copy(current)!, change));
  let r: Result<ProjectSettings>;
  try {
    r = await call(commands.projectSettingsUpdate(projectId, change));
  } finally {
    pendingWrites[projectId] = Math.max(0, (pendingWrites[projectId] ?? 1) - 1);
  }
  const latest = () => (writeSeq[projectId] ?? 0) === mine;
  if (r.ok) {
    // Only the newest save paints its answer; an older answer paints nothing.
    if (latest()) {
      confirmed[projectId] = copy(r.data);
      setEntries(projectId, { data: copy(r.data), error: null, loading: false });
      // Due date, kind and status show on All Projects at once.
      if (change.setting === "due" || change.setting === "kind" || change.setting === "status") {
        void refetchProjects();
      }
    }
    return r;
  }
  onError?.(r.error);
  if (latest()) {
    // The newest save failed: ask Rust what is true now instead of guessing
    // from an optimistic value that may include another failed save.
    const fresh = await call(commands.projectSettingsGet(projectId));
    if (latest()) {
      if (fresh.ok) {
        confirmed[projectId] = copy(fresh.data);
        setEntries(projectId, { data: copy(fresh.data), error: null, loading: false });
      } else {
        const fallback = copy(confirmed[projectId] ?? null);
        setEntries(projectId, { data: fallback, error: fresh.error, loading: false });
      }
    }
  }
  return r;
}

/** Re-read the open project's settings whenever `projects://changed` fires. */
export function onProjectsChanged(callback: () => void): () => void {
  let unlisten: (() => void) | undefined;
  let stopped = false;
  void events.projectsChanged
    .listen(() => callback())
    .then((un) => {
      if (stopped) un();
      else unlisten = un;
    })
    .catch(() => {});
  return () => {
    stopped = true;
    unlisten?.();
  };
}

/** Test hook. */
export function resetProjectSettingsForTests() {
  for (const key of Object.keys(entries)) setEntries(key, undefined as unknown as Entry);
  for (const key of Object.keys(confirmed)) delete confirmed[key];
  for (const key of Object.keys(writeSeq)) delete writeSeq[key];
  for (const key of Object.keys(readSeq)) delete readSeq[key];
  for (const key of Object.keys(pendingWrites)) delete pendingWrites[key];
}

/** The project summary for a project page (also used for its short name). */
export function projectSummaryFor(id: string | null | undefined) {
  return id ? projectById(id) : undefined;
}
