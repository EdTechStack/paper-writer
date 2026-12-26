//! Issue 4 §4 + §6: GitHub backup, multi-device sync, open from GitHub
//! (owned by the `sync` slice). Thin wrappers over `services::sync`.
//!
//! Screens: 10B Settings › Sync & Backup, sidebar footer cloud, History subtitle (05A),
//! 05D sync conflict banner + review sheet, 00J Open from GitHub.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tauri::{State, ipc::Channel};
use tauri_specta::Event;
use tw_core::{
    AppResult, ProjectId,
    project::{ProjectKind, ProjectSummary},
};

use crate::services::sync as svc;
use crate::state::AppState;

// ── Backup status ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum BackupState {
    /// Connected, nothing running ("Backed up 4 min ago" / "3 versions waiting").
    Idle,
    /// Fetching, merging or pushing right now (cloud glyph accent).
    Pushing,
    /// Last attempt failed (`reason`); retried automatically at `next_retry_at` (orange).
    Failed,
    /// The project has a remote but GitHub isn't signed in (or the sign-in expired).
    NotConnected,
    /// "Only on this Mac": no remote configured. Full local history still works.
    LocalOnly,
    /// The repository exists but Paper Writer can't reach it yet: finish the browser
    /// steps (Settings › Sync & Backup offers them; `sync_connect`).
    NeedsAccess,
}

/// A file left out of the backup because GitHub rejects it (> 50 MB).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LargeFile {
    pub path: String,
    pub bytes: u64,
}

/// `vcs://backup`: emitted on every backup/sync state change; also the result of
/// `backup_status` / `backup_now`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "vcs://backup")]
pub struct BackupStatusEvent {
    pub project_id: String,
    pub state: BackupState,
    /// Last successful push (any device's push isn't known; this Mac's).
    pub last_push_at: Option<DateTime<Utc>>,
    /// Local commits not on GitHub yet ("Nothing waiting" when 0).
    pub ahead_by: u32,
    /// Plain-language failure ("You're offline. Backup will continue when you're back online.").
    pub reason: Option<String>,
    /// `failed`: when the next automatic retry runs (1, 5, 15 min backoff).
    pub next_retry_at: Option<DateTime<Utc>>,
    /// Waiting for the network (offline queue).
    pub queued: bool,
    /// Milestones on GitHub ("2 milestones on GitHub").
    pub milestones_backed_up: u32,
    /// Files with an unresolved sync conflict (> 0 → 05D banner "Review").
    pub conflicts: u32,
    /// Files excluded from the backup because they are too large (inline notice).
    pub large_files: Vec<LargeFile>,
}

// ── Settings › Sync & Backup (10B) ──────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RepositoryInfo {
    pub owner: String,
    pub name: String,
    /// `https://github.com/<owner>/<name>` (opened with `github_open_url`).
    pub html_url: String,
    /// `github.com/<owner>/<name>` as shown in the row.
    pub display: String,
    /// `None` = unknown (offline, or not reachable with the current sign-in).
    pub private: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SyncSettings {
    pub project_id: String,
    /// `None` = "Only on this Mac".
    pub repository: Option<RepositoryInfo>,
    /// "Back up to GitHub" (`thesis.toml [vcs] backup`).
    pub backup: bool,
    pub github_connected: bool,
    pub status: BackupStatusEvent,
}

/// "Connect later" / "Change…": what the project's backup should use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ConnectTarget {
    /// Create `<owner>/<name>` and push the whole history.
    Create { name: String, is_private: bool },
    /// Relink to an existing repository (`clone_url` from `github_list_repos`) and push.
    Existing { url: String },
}

// ── Open from GitHub (00J) ──────────────────────────────────────────────────

/// A thesis repository on GitHub (contains `thesis.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RemoteProject {
    pub owner: String,
    pub name: String,
    pub html_url: String,
    pub private: bool,
    pub updated_at: Option<String>,
    /// From the remote `thesis.toml` (title falls back to the repository name).
    pub title: String,
    pub kind: Option<ProjectKind>,
    /// `typst` | `latex`.
    pub engine: Option<String>,
    /// Already on this Mac ("Already on this Mac"; 00J opens it directly).
    pub local_project: Option<ProjectId>,
    /// Where `sync_open_remote` clones it (`~/Thesis/<name>`, "Saves to …").
    pub target_path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RemoteProjectList {
    pub projects: Vec<RemoteProject>,
    /// When the list was fetched from GitHub (cached between refreshes).
    pub fetched_at: Option<DateTime<Utc>>,
    /// The list is the cache because GitHub couldn't be reached.
    pub stale: bool,
}

/// Streamed while `sync_open_remote` downloads a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum CloneProgress {
    Downloading { received_objects: u32, total_objects: u32, received_bytes: u64 },
    CheckingOut,
    Done,
}

// ── Sync conflicts (05D) ─────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ConflictFile {
    pub path: String,
    /// "Chapter 3" (outline) or the file name.
    pub title: String,
    /// Number of conflicting paragraphs ("Paragraph 1 of 2").
    pub hunks: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SyncConflicts {
    pub project_id: String,
    pub files: Vec<ConflictFile>,
    /// This Mac's last change ("today, 15:10").
    pub mine_at: Option<DateTime<Utc>>,
    /// The other device's change ("today, 14:52 · via GitHub").
    pub theirs_at: Option<DateTime<Utc>>,
}

/// A word (or whitespace/punctuation run). `changed` = differs from the common
/// ancestor (green underline).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct WordSpan {
    pub text: String,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ConflictHunk {
    pub index: u32,
    /// 1-based first line of the hunk in this Mac's file.
    pub line: u32,
    pub mine: Vec<WordSpan>,
    pub theirs: Vec<WordSpan>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ConflictDetail {
    pub path: String,
    pub title: String,
    pub hunks: Vec<ConflictHunk>,
    pub mine_at: Option<DateTime<Utc>>,
    pub theirs_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum SyncConflictChoice {
    KeepMine,
    KeepTheirs,
    /// Mine, with the other version added below as a comment block.
    KeepBoth,
}

// ── Commands ─────────────────────────────────────────────────────────────────

/// Current backup state (History subtitle, sidebar cloud, 10B).
#[tauri::command]
#[specta::specta]
pub async fn backup_status(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<BackupStatusEvent> {
    svc::status(&state, project_id).await
}

/// "Back up now" (10B, ⌘K): fetch → merge → push, ignoring the policy and the backoff.
/// Failures are reported in the returned status, not as an error.
#[tauri::command]
#[specta::specta]
pub async fn backup_now(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<BackupStatusEvent> {
    svc::backup_now(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_settings(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<SyncSettings> {
    svc::settings(&state, project_id).await
}

/// "Back up to GitHub": on/off (`thesis.toml [vcs] backup`).
#[tauri::command]
#[specta::specta]
pub async fn sync_set_backup(
    state: State<'_, AppState>,
    project_id: ProjectId,
    enabled: bool,
) -> AppResult<SyncSettings> {
    svc::set_backup(&state, project_id, enabled).await
}

/// "Connect later" (create a repository and push the whole history) and "Change…"
/// (relink). `needs-browser` → the browser steps, then `github_wait_repo_access` and
/// `sync_connect` again with `existing`.
#[tauri::command]
#[specta::specta]
pub async fn sync_connect(
    state: State<'_, AppState>,
    project_id: ProjectId,
    target: ConnectTarget,
) -> AppResult<github::RepoSetup> {
    svc::connect(&state, project_id, target).await
}

/// "Only on this Mac": forget the remote (GitHub keeps its copy).
#[tauri::command]
#[specta::specta]
pub async fn sync_disconnect(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<SyncSettings> {
    svc::disconnect(&state, project_id).await
}

/// 00J: the user's own thesis repositories (topic `paper-writer` or `thesis.toml`).
#[tauri::command]
#[specta::specta]
pub async fn sync_github_projects(state: State<'_, AppState>) -> AppResult<RemoteProjectList> {
    svc::github_projects(&state).await
}

/// Open a GitHub project: clone into `~/Thesis/<name>` on first open, register, open.
#[tauri::command]
#[specta::specta]
pub async fn sync_open_remote(
    state: State<'_, AppState>,
    owner: String,
    name: String,
    on_progress: Channel<CloneProgress>,
) -> AppResult<ProjectSummary> {
    svc::open_remote(&state, owner, name, move |p| {
        let _ = on_progress.send(p);
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_conflicts(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<SyncConflicts> {
    svc::conflicts(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_conflict_detail(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
) -> AppResult<ConflictDetail> {
    svc::conflict_detail(&state, project_id, path).await
}

/// Resolve one file. When the last file is resolved: merge commit + push. Returns what's left.
#[tauri::command]
#[specta::specta]
pub async fn sync_resolve(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    choice: SyncConflictChoice,
) -> AppResult<SyncConflicts> {
    svc::resolve(&state, project_id, path, choice).await
}

/// Settings › Sync & Backup › Advanced "Show project folder in Finder".
#[tauri::command]
#[specta::specta]
pub async fn sync_reveal_git_folder(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<()> {
    let root = state.store.require_project(project_id)?.path;
    tauri_plugin_opener::reveal_item_in_dir(root).map_err(|e| {
        tw_core::AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER))
            .with_detail(e.to_string())
    })
}
