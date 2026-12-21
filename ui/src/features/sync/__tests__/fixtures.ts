import type {
  BackupStatusEvent,
  ConflictDetail,
  RemoteProject,
  RemoteProjectList,
  SyncConflicts,
  SyncSettings,
} from "~/ipc/client";
import { bootstrapFixture } from "~/features/projects/__tests__/fixtures";

export const SEED_NOW = new Date("2026-11-05T13:36:00Z");

export function status(over: Partial<BackupStatusEvent> = {}): BackupStatusEvent {
  return {
    project_id: "p1",
    state: "idle",
    last_push_at: "2026-11-05T13:32:00Z",
    ahead_by: 0,
    reason: null,
    next_retry_at: null,
    queued: false,
    milestones_backed_up: 2,
    conflicts: 0,
    large_files: [],
    ...over,
  };
}

export function settings(over: Partial<SyncSettings> = {}): SyncSettings {
  return {
    project_id: "p1",
    repository: {
      owner: "lenahoffmann",
      name: "masters-thesis",
      html_url: "https://github.com/lenahoffmann/masters-thesis",
      display: "github.com/lenahoffmann/masters-thesis",
      private: true,
    },
    backup: true,
    github_connected: true,
    status: status(),
    ...over,
  };
}

export const CONFLICTS: SyncConflicts = {
  project_id: "p1",
  files: [{ path: "chapters/03-retrieval.typ", title: "Chapter 3", hunks: 2 }],
  mine_at: "2026-11-05T13:10:00Z",
  theirs_at: "2026-11-05T12:52:00Z",
};

export const CONFLICT_DETAIL: ConflictDetail = {
  path: "chapters/03-retrieval.typ",
  title: "Chapter 3",
  mine_at: "2026-11-05T13:10:00Z",
  theirs_at: "2026-11-05T12:52:00Z",
  hunks: [
    {
      index: 0,
      line: 24,
      mine: [
        { text: "Lattice-Sequence commits to ", changed: false },
        { text: "one passage", changed: true },
        { text: " for the whole output.", changed: false },
      ],
      theirs: [
        { text: "Lattice-Sequence commits to ", changed: false },
        { text: "one retrieved passage", changed: true },
        { text: " for the whole output.", changed: false },
      ],
    },
    {
      index: 1,
      line: 42,
      mine: [{ text: "The retriever is frozen.", changed: true }],
      theirs: [{ text: "The retriever and generator are frozen.", changed: true }],
    },
  ],
};

export const EMPTY_CONFLICTS: SyncConflicts = { project_id: "p1", files: [], mine_at: null, theirs_at: null };

export const REMOTE: RemoteProject = {
  owner: "jkeller",
  name: "masters-thesis",
  html_url: "https://github.com/jkeller/masters-thesis",
  private: true,
  updated_at: "2026-11-04T16:00:00Z",
  title: "Neural Ranking for Legal Document Search",
  kind: "masters-thesis",
  engine: "typst",
  local_project: null,
  target_path: "/tmp/lena/Thesis/masters-thesis",
};

export const OWN_REMOTE: RemoteProject = {
  ...REMOTE,
  owner: "lenahoffmann",
  title: "When to Retrieve",
  html_url: "https://github.com/lenahoffmann/masters-thesis",
};

export const OWN_LIST: RemoteProjectList = {
  projects: [OWN_REMOTE],
  fetched_at: "2026-11-05T13:30:00Z",
  stale: false,
};

export const ACCOUNT = {
  login: "lenahoffmann",
  name: "Lena Hoffmann",
  avatar_url: null,
  needs_reconnect: false,
};

export const BOOTSTRAP = bootstrapFixture({ github: ACCOUNT, frozen_now: "2026-11-05T13:36:00Z", demo: false });
