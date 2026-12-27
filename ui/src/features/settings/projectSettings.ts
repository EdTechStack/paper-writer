/**
 * "This project" settings mirror (Issue 13 §4): one entry per project id,
 * filled by `project_settings_get` and changed optimistically through
 * `project_settings_update`. Every save carries the id of the page that
 * started it, so switching projects mid-save never writes another project and
 * never paints one project's answer over the other.
 */
import { createStore } from "solid-js/store";
import {
  call,
  commands,
  type AppError,
  type ProjectSettingChange,
  type ProjectSettings,
  type Result,
} from "~/ipc/client";
import { router } from "~/shell/router";
import { projectById, refetchProjects, type ProjectsState } from "~/shell/stores";

type Entry = { data: ProjectSettings | null; error: AppError | null; loading: boolean };

const [entries, setEntries] = createStore<Record<string, Entry>>({});
const seq: Record<string, number> = {};

export type ProjectSettingsEntry = Entry;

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

/** Load one project's settings (once, unless `force`). */
export async function loadProjectSettings(id: string | null | undefined, force = false): Promise<ProjectSettings | null> {
  if (!id) return null;
  const cur = entries[id];
  if (!force && cur?.data) return cur.data;
  if (!force && cur?.loading) return cur.data ?? null;
  setEntries(id, { data: cur?.data ?? null, error: null, loading: true });
  const r = await call(commands.projectSettingsGet(id));
  if (r.ok) {
    setEntries(id, { data: r.data, error: null, loading: false });
    return r.data;
  }
  setEntries(id, { data: cur?.data ?? null, error: r.error, loading: false });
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
 * keeps showing the old value until this returns; on failure the old value
 * comes back and `onError` gets the reason.
 */
export async function updateProjectSetting(
  projectId: string,
  change: ProjectSettingChange,
  onError?: (e: AppError) => void,
): Promise<Result<ProjectSettings>> {
  // Snapshot before the optimistic write: store proxies follow the live object.
  const prev = entries[projectId]?.data ? { ...entries[projectId]!.data! } : null;
  const mine = (seq[projectId] = (seq[projectId] ?? 0) + 1);
  if (prev) setEntries(projectId, "data", applyProjectChange(prev, change));
  const r = await call(commands.projectSettingsUpdate(projectId, change));
  if (r.ok) {
    if ((seq[projectId] ?? 0) === mine) {
      setEntries(projectId, { data: r.data, error: null, loading: false });
    } else {
      // A newer save is in flight; the server answer for this one is older.
      void loadProjectSettings(projectId, true);
    }
    // Due date, kind and status show on All Projects at once.
    if (change.setting === "due" || change.setting === "kind" || change.setting === "status") {
      void refetchProjects();
    }
    return r;
  }
  if ((seq[projectId] ?? 0) === mine && prev) setEntries(projectId, "data", prev);
  onError?.(r.error);
  return r;
}

/** Test hook. */
export function resetProjectSettingsForTests() {
  for (const key of Object.keys(entries)) setEntries(key, undefined as unknown as Entry);
  for (const key of Object.keys(seq)) delete seq[key];
}

/** The project summary for a project page (also used for its short name). */
export function projectSummaryFor(id: string | null | undefined) {
  return id ? projectById(id) : undefined;
}
