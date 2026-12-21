/**
 * Sync & backup store (Issue 4): per-project settings, backup status
 * (`vcs://backup`), conflicts, remote project list and the shared "Review
 * conflict" overlay signal. Mutations are optimistic where the value is local;
 * errors roll back and surface inline / as a toast.
 */
import { Channel } from "@tauri-apps/api/core";
import { createSignal } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { toast } from "~/components/Toast";
import { settings as settingsSlot } from "~/shell/slots";
import {
  call,
  commands,
  events,
  inTauri,
  type AppError,
  type BackupStatusEvent,
  type CloneProgress,
  type ConnectTarget,
  type ProjectSummary,
  type RemoteProject,
  type RemoteProjectList,
  type RepoSetup,
  type ConflictDetail,
  type SyncConflictChoice,
  type SyncConflicts,
  type SyncSettings,
} from "~/ipc/client";
import { relativeTime } from "~/features/projects/format";
import { t } from "~/i18n";
import { openProject } from "~/features/projects/actions";
import { projectById, refetchProjects, rememberProject } from "~/shell/stores";
import { backupSummary } from "./model";

type Entry<T> = { data: T | null; error: AppError | null; loading: boolean };

// ── Per-project state ────────────────────────────────────────────────────────

const [settingsByProject, setSettingsByProject] = createStore<Record<string, Entry<SyncSettings>>>({});
const [statusByProject, setStatusByProject] = createStore<Record<string, BackupStatusEvent>>({});
const [conflictsByProject, setConflictsByProject] = createStore<Record<string, Entry<SyncConflicts>>>({});

export const syncSettingsEntry = (projectId: string): Entry<SyncSettings> | undefined => settingsByProject[projectId];
export const syncSettings = (projectId: string): SyncSettings | null => settingsByProject[projectId]?.data ?? null;
export const backupStatus = (projectId: string): BackupStatusEvent | null => statusByProject[projectId] ?? null;
export const conflictsEntry = (projectId: string): Entry<SyncConflicts> | undefined => conflictsByProject[projectId];
export const conflictsOf = (projectId: string): SyncConflicts | null => conflictsByProject[projectId]?.data ?? null;

function setStatus(status: BackupStatusEvent) {
  setStatusByProject(status.project_id, reconcile(status));
}

/** Load `sync_settings` (status included) for 10B and the sidebar cloud. */
export async function loadSyncSettings(projectId: string, force = false): Promise<SyncSettings | null> {
  const cur = settingsByProject[projectId];
  if (cur?.data && !force) return cur.data;
  setSettingsByProject(projectId, { data: cur?.data ?? null, error: null, loading: true });
  const r = await call(commands.syncSettings(projectId));
  if (r.ok) {
    setSettingsByProject(projectId, { data: r.data, error: null, loading: false });
    setStatus(r.data.status);
    return r.data;
  }
  setSettingsByProject(projectId, { data: cur?.data ?? null, error: r.error, loading: false });
  return null;
}

/** Fetch `backup_status` once per project (events keep it fresh afterwards). */
const statusInflight = new Map<string, Promise<BackupStatusEvent | null>>();
export function ensureBackupStatus(projectId: string): Promise<BackupStatusEvent | null> {
  const cached = statusByProject[projectId];
  if (cached) return Promise.resolve(cached);
  const running = statusInflight.get(projectId);
  if (running) return running;
  const p = call(commands.backupStatus(projectId)).then((r) => {
    statusInflight.delete(projectId);
    if (!r.ok) return null;
    setStatus(r.data);
    return r.data;
  });
  statusInflight.set(projectId, p);
  return p;
}

export async function refreshBackupStatus(projectId: string): Promise<BackupStatusEvent | null> {
  const r = await call(commands.backupStatus(projectId));
  if (!r.ok) return null;
  setStatus(r.data);
  return r.data;
}

// ── Backup actions ──────────────────────────────────────────────────────────

export type ActionResult = { ok: boolean; message?: string };

/** "Back up now": runs fetch → merge → back up, ignoring the schedule. */
export async function backupNow(projectId: string): Promise<BackupStatusEvent | null> {
  const prev = statusByProject[projectId];
  if (prev) setStatus({ ...prev, state: "pushing", reason: null });
  const r = await call(commands.backupNow(projectId));
  if (!r.ok) {
    toast.show({
      title: t("sync.store.backupFailedTitle"),
      meta: r.error.message,
      tone: "error",
      actions: [{ label: t("sync.store.tryAgain"), onClick: () => void backupNow(projectId) }],
    });
    if (prev) setStatus(prev);
    return null;
  }
  setStatus(r.data);
  afterStatusChange(prev, r.data);
  return r.data;
}

/** Notify once per transition (a repeated failure doesn't stack toasts). */
function afterStatusChange(prev: BackupStatusEvent | undefined, next: BackupStatusEvent) {
  if (next.state === "failed" && prev?.state !== "failed") {
    toast.show({
      title: t("sync.store.failedToastTitle"),
      meta: next.reason ?? t("sync.store.safeOnMac"),
      tone: "error",
      actions: [{ label: t("sync.store.backUpNow"), onClick: () => void backupNow(next.project_id) }],
    });
  } else if (prev?.state === "failed" && next.state === "idle" && next.last_push_at) {
    toast.show({ title: t("sync.store.backedUp"), meta: backupSummary(next, new Date()), tone: "success" });
  }
}

export async function setBackup(projectId: string, enabled: boolean): Promise<ActionResult> {
  const cur = syncSettings(projectId);
  if (!cur) return { ok: false, message: t("sync.store.loading") };
  setSettingsByProject(projectId, "data", { ...cur, backup: enabled });
  const r = await call(commands.syncSetBackup(projectId, enabled));
  if (r.ok) {
    setSettingsByProject(projectId, "data", r.data);
    setStatus(r.data.status);
    return { ok: true };
  }
  setSettingsByProject(projectId, "data", cur);
  return { ok: false, message: r.error.message };
}

/** "Change…": relink to an existing GitHub repository or create one. */
export async function connectRepository(
  projectId: string,
  target: ConnectTarget,
): Promise<{ ok: true; setup: RepoSetup } | { ok: false; message: string }> {
  const r = await call(commands.syncConnect(projectId, target));
  if (!r.ok) return { ok: false, message: r.error.message };
  await loadSyncSettings(projectId, true);
  return { ok: true, setup: r.data };
}

/** "Only on this Mac": forget the remote; GitHub keeps its copy. */
export async function disconnectRepository(projectId: string): Promise<ActionResult> {
  const r = await call(commands.syncDisconnect(projectId));
  if (!r.ok) return { ok: false, message: r.error.message };
  setSettingsByProject(projectId, { data: r.data, error: null, loading: false });
  setStatus(r.data.status);
  return { ok: true };
}

export function revealGitFolder(projectId: string) {
  void call(commands.syncRevealGitFolder(projectId)).then((r) => {
    if (!r.ok) toast.show({ title: t("sync.store.openFolderFailed"), meta: r.error.message, tone: "error" });
  });
}

export function openRepository(url: string) {
  void call(commands.githubOpenUrl(url));
}

// ── Conflicts (05D) ─────────────────────────────────────────────────────────

export async function loadConflicts(projectId: string, force = false): Promise<SyncConflicts | null> {
  const cur = conflictsByProject[projectId];
  if (cur?.data && !force) return cur.data;
  setConflictsByProject(projectId, { data: cur?.data ?? null, error: null, loading: true });
  const r = await call(commands.syncConflicts(projectId));
  if (r.ok) {
    const data = r.data;
    setConflictsByProject(projectId, { data, error: null, loading: false });
    const st = statusByProject[projectId];
    if (st && st.conflicts !== data.files.length) setStatus({ ...st, conflicts: data.files.length });
    return data;
  }
  setConflictsByProject(projectId, { data: cur?.data ?? null, error: r.error, loading: false });
  return null;
}

/** One file's conflicting paragraphs (05D). */
export async function loadConflictDetail(projectId: string, path: string): Promise<ConflictDetail> {
  const r = await call(commands.syncConflictDetail(projectId, path));
  if (r.ok) return r.data;
  throw new Error(r.error.message);
}

export async function resolveConflict(
  projectId: string,
  path: string,
  choice: SyncConflictChoice,
): Promise<{ ok: true; conflicts: SyncConflicts } | { ok: false; message: string }> {
  const r = await call(commands.syncResolve(projectId, path, choice));
  if (!r.ok) return { ok: false, message: r.error.message };
  setConflictsByProject(projectId, { data: r.data, error: null, loading: false });
  const st = statusByProject[projectId];
  if (st) setStatus({ ...st, conflicts: r.data.files.length });
  return { ok: true, conflicts: r.data };
}

// Overlay signal shared by the 05D banner, the cloud menu and deep links.
const [reviewProject, setReviewProject] = createSignal<string | null>(null);
export const conflictReviewProject = reviewProject;
export function openConflictReview(projectId: string) {
  void loadConflicts(projectId, true).then(() => setReviewProject(projectId));
}
export function closeConflictReview() {
  setReviewProject(null);
}

// ── Remote project list (00J) ───────────────────────────────────────────────

type RemoteEntry = Entry<RemoteProjectList> & { fetched: boolean };
const remote = (): RemoteEntry => ({ data: null, error: null, loading: false, fetched: false });

const [githubList, setGithubList] = createStore<RemoteEntry>(remote());
export const githubProjects = () => githubList;

export async function loadGithubProjects(refresh = false): Promise<RemoteProjectList | null> {
  if (githubList.fetched && !refresh) return githubList.data;
  setGithubList({ loading: true, error: null });
  const r = await call(commands.syncGithubProjects());
  if (r.ok) setGithubList({ data: r.data, error: null, loading: false, fetched: true });
  else setGithubList({ error: r.error, loading: false, fetched: true });
  return r.ok ? r.data : null;
}

/**
 * Open a GitHub project: clone on first open (progress in one toast), register,
 * and navigate to the manuscript. Returns the registered project or null.
 */
export async function openRemoteProject(p: RemoteProject): Promise<ProjectSummary | null> {
  // Already registered on this Mac (00J row): no download.
  const known = p.local_project ? projectById(p.local_project) : undefined;
  if (known) {
    rememberProject(known);
    openProject(known);
    return known;
  }
  const id = toast.show({
    title: t("sync.open.opening", { title: p.title }),
    meta: p.target_path,
    tone: "info",
    duration: null,
  });
  const channel = new Channel<CloneProgress>();
  channel.onmessage = (e) => {
    if (e.state === "downloading") {
      toast.update(id, {
        meta:
          e.total_objects > 0
            ? t("sync.open.downloading", { done: e.received_objects, total: e.total_objects })
            : t("sync.open.downloadingUnknown"),
      });
    } else if (e.state === "checking-out") {
      toast.update(id, { meta: t("sync.open.settingUp") });
    }
  };
  const r = await call(commands.syncOpenRemote(p.owner, p.name, channel));
  if (!r.ok) {
    toast.update(id, {
      title: t("sync.open.openFailed", { title: p.title }),
      meta: r.error.message,
      tone: "error",
      duration: null,
      actions: [{ label: t("sync.open.tryAgain"), onClick: () => void openRemoteProject(p) }],
    });
    return null;
  }
  toast.dismiss(id);
  rememberProject(r.data);
  await refetchProjects();
  openProject(r.data);
  return r.data;
}

// ── Events ─────────────────────────────────────────────────────────────────

let listening = false;
/** Subscribe to `vcs://backup` once (Tauri only). */
export function listenSyncEvents() {
  if (listening || !inTauri) return;
  listening = true;
  // Event callbacks read the store at call time by design.
  // eslint-disable-next-line solid/reactivity
  void events.vcsBackup.listen((e) => {
    const next = e.payload;
    const prev = statusByProject[next.project_id];
    setStatus(next);
    afterStatusChange(prev, next);
  });
}

// ── Tests ───────────────────────────────────────────────────────────────────

export function setSyncStatusForTests(status: BackupStatusEvent) {
  setStatus(status);
}

export function setSyncSettingsForTests(projectId: string, data: SyncSettings | null) {
  setSettingsByProject(projectId, { data, error: null, loading: false });
  if (data) setStatus(data.status);
}

export function setConflictsForTests(projectId: string, data: SyncConflicts | null) {
  setConflictsByProject(projectId, { data, error: null, loading: false });
}

export function setRemoteListsForTests(own: RemoteProjectList | null) {
  setGithubList({ data: own, error: null, loading: false, fetched: true });
}

export function resetSyncStoreForTests() {
  for (const k of Object.keys(settingsByProject)) setSettingsByProject(k, undefined as unknown as Entry<SyncSettings>);
  for (const k of Object.keys(statusByProject)) setStatusByProject(k, undefined as unknown as BackupStatusEvent);
  for (const k of Object.keys(conflictsByProject)) setConflictsByProject(k, undefined as unknown as Entry<SyncConflicts>);
  setGithubList(remote());
  setReviewProject(null);
}

/** 10B "Manage…" opens Settings › Account (GitHub sign-in lives there). */
export function openAccountSettings() {
  settingsSlot.open("account");
}

export { relativeTime };
