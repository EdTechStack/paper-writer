//! Issue 4 §1.5/§9: quiet GitHub backup + multi-device sync (owned by the `sync` slice).
//!
//! - `SyncState`: per-project backup state (last push, retry/backoff, offline queue),
//!   emitted as `vcs://backup` ([`BackupStatusEvent`]).
//! - [`backup`]: the backup engine (cadence, fetch/ff/merge/conflict, retry, quit budget).
//! - [`remote_projects`]: 00J list, clone on open.
//! - Git work lives in `crates/vcs` (`remote.rs`, `sync.rs`, `clone.rs`); GitHub REST in
//!   `crates/github`.

pub mod backup;
pub mod remote_projects;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tw_core::{
    AppError, AppResult, ErrorKind, ProjectId, product,
    project::{EngineKind, Project, ProjectSummary},
};

use crate::commands::sync::{
    BackupStatusEvent, CloneProgress, ConflictDetail, ConnectTarget, RemoteProjectList, SyncConflictChoice,
    SyncConflicts, SyncSettings,
};
use crate::services::blocking;
use crate::state::AppState;

/// Backup/sync state of every project touched this session.
#[derive(Default)]
pub struct SyncState {
    projects: Mutex<HashMap<ProjectId, backup::SyncCtx>>,
    ticker: AtomicBool,
    /// New pending work (a commit/version/settings change) wakes the scheduler.
    /// Shared with every `SyncCtx` so a finished run can arm its retry.
    wake: Arc<tokio::sync::Notify>,
}

impl SyncState {
    /// A commit (autosave, version, milestone) or a settings change may need a push.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// The project's sync context (created once per run), and start the scheduler.
    pub(crate) fn ctx(self: &Arc<Self>, state: &AppState, project_id: ProjectId) -> AppResult<backup::SyncCtx> {
        if let Some(c) = self.projects.lock().expect("sync projects").get(&project_id).cloned() {
            return Ok(c);
        }
        let root = state.store.require_project(project_id)?.path;
        let ctx = backup::SyncCtx {
            project_id,
            root: root.clone(),
            store: state.store.clone(),
            github: state.github.clone(),
            notifier: state.notifier(),
            write: state.write.clone(),
            vcs: state.vcs.clone(),
            author: state.vcs.project(project_id).author().unwrap_or_else(|| crate::services::vcs::author(state)),
            runtime: Arc::default(),
            wake: self.wake.clone(),
        };
        // Large files never reach a commit, even before the first backup.
        if let Ok(large) = vcs::sync::exclude_large_files(&root, vcs::sync::LARGE_FILE_LIMIT) {
            ctx.runtime.lock().expect("sync runtime").large_files =
                large.into_iter().map(|(path, bytes)| crate::commands::sync::LargeFile { path, bytes }).collect();
        }
        let c = self.projects.lock().expect("sync projects").entry(project_id).or_insert(ctx).clone();
        self.ensure_ticker();
        self.wake();
        Ok(c)
    }

    fn ensure_ticker(self: &Arc<Self>) {
        if self.ticker.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        crate::services::write::spawn(async move {
            loop {
                let Some(s) = weak.upgrade() else { break };
                // No pending push = no timer; commits/settings changes wake us.
                match s.next_wake() {
                    Some(at) => {
                        let wait = (at - chrono::Utc::now()).to_std().unwrap_or_default();
                        tokio::select! {
                            _ = tokio::time::sleep(wait) => {}
                            _ = s.wake.notified() => continue,
                        }
                    }
                    None => {
                        s.wake.notified().await;
                        continue;
                    }
                }
                let all: Vec<backup::SyncCtx> = s.projects.lock().expect("sync projects").values().cloned().collect();
                let now = chrono::Utc::now();
                for ctx in all {
                    if ctx.due(now) {
                        let _ = ctx.run(true).await;
                    }
                }
            }
        });
    }

    /// Earliest backup deadline across projects (`None` = nothing pending).
    fn next_wake(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        let now = chrono::Utc::now();
        self.projects.lock().expect("sync projects").values().filter_map(|ctx| ctx.next_due(now)).min()
    }
}

/// `typst` | `latex` for the 00J cards and 10B rows.
pub fn enum_name(kind: &EngineKind) -> String {
    match kind {
        EngineKind::Typst => "typst",
        EngineKind::Latex => "latex",
    }
    .to_string()
}

/// `https://github.com/o/n(.git)` → `(o, n)`.
pub fn parse_github_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://github.com/").or_else(|| url.strip_prefix("git@github.com:"))?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let (owner, name) = rest.split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/')).then(|| (owner.to_string(), name.to_string()))
}

pub fn repository_info(url: &str) -> Option<crate::commands::sync::RepositoryInfo> {
    let (owner, name) = parse_github_url(url)?;
    Some(crate::commands::sync::RepositoryInfo {
        html_url: format!("https://github.com/{owner}/{name}"),
        display: format!("github.com/{owner}/{name}"),
        owner,
        name,
        private: None,
    })
}

/// Current status without touching the network.
pub async fn status(state: &AppState, project_id: ProjectId) -> AppResult<BackupStatusEvent> {
    let ctx = state.sync.ctx(state, project_id)?;
    blocking(move || Ok(ctx.status())).await
}

/// "Back up now": fetch → merge → push, ignoring the policy and the backoff.
pub async fn backup_now(state: &AppState, project_id: ProjectId) -> AppResult<BackupStatusEvent> {
    let ctx = state.sync.ctx(state, project_id)?;
    Ok(ctx.run(true).await)
}

/// Before a version commit: never stage a file GitHub rejects (> 50 MB).
pub async fn before_version(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    let ctx = state.sync.ctx(state, project_id)?;
    blocking(move || {
        ctx.refresh_large_files();
        Ok(())
    })
    .await
}

/// A version (or a milestone) was just saved: let the policy push it now.
pub fn after_version(state: &AppState, project_id: ProjectId) {
    state.sync.wake();
    let Ok(ctx) = state.sync.ctx(state, project_id) else { return };
    crate::services::write::spawn(async move { ctx.after_version().await });
}

/// Project opened: fetch and integrate GitHub's changes in the background (§4.2).
pub fn on_open(state: &AppState, project_id: ProjectId) {
    // The demo world is offline and frozen (snapshots must not change).
    if state.frozen_now().is_some() {
        return;
    }
    let Ok(ctx) = state.sync.ctx(state, project_id) else { return };
    state.sync.wake();
    crate::services::write::spawn(async move {
        ctx.run(false).await;
        ctx.emit();
    });
}

/// Quit (after the autosave): push what is waiting within the 5 s budget.
pub fn on_quit_blocking(sync: &SyncState, budget: Duration) {
    let started = std::time::Instant::now();
    let all: Vec<backup::SyncCtx> = sync.projects.lock().expect("sync projects").values().cloned().collect();
    for ctx in all {
        let left = budget.saturating_sub(started.elapsed());
        if left.is_zero() {
            tracing::warn!("backup on quit: time budget exhausted");
            break;
        }
        ctx.push_on_quit(left);
    }
}

pub async fn settings(state: &AppState, project_id: ProjectId) -> AppResult<SyncSettings> {
    let summary = state.store.require_project(project_id)?;
    let root = summary.path.clone();
    let project = blocking(move || Project::open(&root)).await?;
    let status = status(state, project_id).await?;
    let vcs = &project.manifest.vcs;
    Ok(SyncSettings {
        project_id: project_id.to_string(),
        repository: vcs.remote.as_deref().and_then(repository_info),
        backup: vcs.backup,
        github_connected: state.github.is_connected(),
        status,
    })
}

async fn edit_manifest(
    state: &AppState,
    project_id: ProjectId,
    f: impl FnOnce(&mut Project) + Send + 'static,
) -> AppResult<ProjectSummary> {
    let root = state.store.require_project(project_id)?.path;
    let store = state.store.clone();
    blocking(move || {
        let mut project = Project::open(&root)?;
        f(&mut project);
        project.save_manifest()?;
        store.reindex_and_upsert(&root)
    })
    .await
}

/// "Back up to GitHub" switch (`thesis.toml [vcs] backup`).
pub async fn set_backup(state: &AppState, project_id: ProjectId, enabled: bool) -> AppResult<SyncSettings> {
    edit_manifest(state, project_id, move |p| p.manifest.vcs.backup = enabled).await?;
    state.sync.wake();
    settings(state, project_id).await
}

fn record_remote(root: &std::path::Path, url: &str) -> AppResult<()> {
    vcs::set_remote(root, url)?;
    let mut project = Project::open(root)?;
    project.manifest.vcs.remote = Some(url.to_string());
    project.save_manifest()
}

/// "Connect later" (create a repository and push the whole history) and "Change…"
/// (relink an existing repository, then push).
pub async fn connect(state: &AppState, project_id: ProjectId, target: ConnectTarget) -> AppResult<github::RepoSetup> {
    if !state.github.is_connected() {
        return Err(AppError::auth("Connect GitHub in Settings › All projects › Account first"));
    }
    let root = state.store.require_project(project_id)?.path;
    let setup = match target {
        ConnectTarget::Create { name, is_private } => create_repo(state, &root, &name, is_private).await?,
        ConnectTarget::Existing { url } => {
            let (owner, name) = parse_github_url(&url)
                .ok_or_else(|| AppError::invalid("Enter a GitHub repository URL like github.com/you/masters-thesis"))?;
            let repo =
                state.github.repo(&owner, &name).await?.ok_or_else(|| {
                    AppError::not_found(format!("That repository isn't available to {}", product::NAME))
                })?;
            github::RepoSetup::Ready { repo }
        }
    };
    let repo = match &setup {
        github::RepoSetup::Ready { repo } => repo,
        github::RepoSetup::NeedsBrowser { owner, name, .. } => {
            backup::mark_needs_access(&root, &format!("{owner}/{name}"))?;
            return Ok(setup);
        }
    };
    let url = repo.clone_url.clone();
    let root2 = root.clone();
    let store = state.store.clone();
    blocking(move || {
        record_remote(&root2, &url)?;
        store.reindex_and_upsert(&root2).map(|_| ())
    })
    .await?;
    state.projects_changed();
    // Push the whole local history (the repository may be empty).
    let ctx = state.sync.ctx(state, project_id)?;
    ctx.run(true).await;
    Ok(setup)
}

async fn create_repo(
    state: &AppState,
    root: &std::path::Path,
    name: &str,
    is_private: bool,
) -> AppResult<github::RepoSetup> {
    let name = name.trim();
    let mut attempt = name.to_string();
    let mut n = 2;
    loop {
        match state.github.create_repo(&attempt, is_private).await {
            Ok(github::RepoSetup::Ready { repo }) => return Ok(github::RepoSetup::Ready { repo }),
            Ok(setup @ github::RepoSetup::NeedsBrowser { .. }) => {
                if let github::RepoSetup::NeedsBrowser { owner, name, .. } = &setup {
                    backup::mark_needs_access(root, &format!("{owner}/{name}"))?;
                }
                return Ok(setup);
            }
            Err(e) if e.kind == ErrorKind::Conflict && n <= 9 => {
                attempt = format!("{name}-{n}");
                n += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

/// "Only on this Mac": forget the remote (GitHub keeps its copy; full local history stays).
pub async fn disconnect(state: &AppState, project_id: ProjectId) -> AppResult<SyncSettings> {
    let root = state.store.require_project(project_id)?.path;
    let store = state.store.clone();
    blocking(move || {
        vcs::remove_remote(&root)?;
        if let Ok(mut project) = Project::open(&root) {
            project.manifest.vcs.remote = None;
            project.save_manifest()?;
        }
        let mut p = backup::load_persisted(&root);
        p.needs_access = None;
        backup::save_persisted(&root, &p)?;
        store.reindex_and_upsert(&root).map(|_| ())
    })
    .await?;
    state.projects_changed();
    settings(state, project_id).await
}

pub async fn github_projects(state: &AppState) -> AppResult<RemoteProjectList> {
    remote_projects::github_projects(state).await
}

pub async fn open_remote(
    state: &AppState,
    owner: String,
    name: String,
    on_progress: impl Fn(CloneProgress) + Send + Sync + 'static,
) -> AppResult<ProjectSummary> {
    remote_projects::open_remote(state, owner, name, on_progress).await
}

/// A file the outline names "Chapter 3", else the file name.
fn file_title(root: &std::path::Path, path: &str) -> String {
    if let Ok(p) = Project::open(root)
        && let Some(i) = p.manifest.outline.chapters.iter().position(|c| c.file == path)
    {
        return format!("Chapter {}", i + 1); // "Chapter 3 changed in two places"
    }
    path.rsplit('/').next().unwrap_or(path).to_string()
}

pub async fn conflicts(state: &AppState, project_id: ProjectId) -> AppResult<SyncConflicts> {
    let root = state.store.require_project(project_id)?.path;
    blocking(move || {
        let Some(open) = vcs::sync::load_state(&root) else {
            return Ok(SyncConflicts {
                project_id: project_id.to_string(),
                files: vec![],
                mine_at: None,
                theirs_at: None,
            });
        };
        Ok(SyncConflicts {
            project_id: project_id.to_string(),
            files: open
                .open_files()
                .into_iter()
                .map(|f| crate::commands::sync::ConflictFile {
                    title: file_title(&root, &f.path),
                    path: f.path.clone(),
                    hunks: f.hunks,
                })
                .collect(),
            mine_at: Some(open.ours_time),
            theirs_at: Some(open.theirs_time),
        })
    })
    .await
}

pub async fn conflict_detail(state: &AppState, project_id: ProjectId, path: String) -> AppResult<ConflictDetail> {
    let root = state.store.require_project(project_id)?.path;
    blocking(move || {
        let open =
            vcs::sync::load_state(&root).ok_or_else(|| AppError::not_found("There's no sync conflict to resolve"))?;
        let _entry = open
            .files
            .iter()
            .find(|f| f.path == path)
            .ok_or_else(|| AppError::not_found("This file has no sync conflict"))?;
        let hunks = vcs::sync::conflict_hunks(&root, &path)?;
        Ok(ConflictDetail {
            path: path.clone(),
            title: file_title(&root, &path),
            hunks: hunks
                .into_iter()
                .enumerate()
                .map(|(i, h)| crate::commands::sync::ConflictHunk {
                    index: i as u32,
                    line: h.line,
                    mine: spans(&h.base, &h.ours),
                    theirs: spans(&h.base, &h.theirs),
                })
                .collect(),
            mine_at: Some(open.ours_time),
            theirs_at: Some(open.theirs_time),
        })
    })
    .await
}

fn spans(base: &str, side: &str) -> Vec<crate::commands::sync::WordSpan> {
    vcs::sync::merge3::word_spans(base, side)
        .into_iter()
        // Source line breaks are formatting, not paragraph breaks: the review
        // sheet flows both versions as inline text.
        .map(|(text, changed)| crate::commands::sync::WordSpan {
            text: text.replace("\r\n", " ").replace(['\n', '\r', '\t'], " "),
            changed,
        })
        .collect()
}

fn choice(c: SyncConflictChoice) -> vcs::sync::Choice {
    match c {
        SyncConflictChoice::KeepMine => vcs::sync::Choice::Mine,
        SyncConflictChoice::KeepTheirs => vcs::sync::Choice::Theirs,
        SyncConflictChoice::KeepBoth => vcs::sync::Choice::Both,
    }
}

/// Resolve one file; when the last file is resolved: merge commit, reload the editor, push.
pub async fn resolve(
    state: &AppState,
    project_id: ProjectId,
    path: String,
    picked: SyncConflictChoice,
) -> AppResult<SyncConflicts> {
    let ctx = state.sync.ctx(state, project_id)?;
    let root = ctx.root.clone();
    let author = ctx.author.clone();
    let outcome = blocking(move || vcs::sync::resolve(&root, &path, choice(picked), &author)).await?;
    let changed = match outcome {
        vcs::sync::Integrate::FastForward { changed } | vcs::sync::Integrate::Merged { changed, .. } => changed,
        _ => vec![],
    };
    if !changed.is_empty()
        && let Some(session) = state.write.existing(project_id)
    {
        session.handle_external(changed).await;
    }
    if vcs::sync::load_state(&ctx.root).is_none() {
        ctx.run(true).await;
    } else {
        ctx.emit();
    }
    conflicts(state, project_id).await
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
