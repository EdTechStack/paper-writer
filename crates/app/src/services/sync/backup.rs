//! Backup engine (Issue 4 §1.5/§9): quiet cadence (2 min after the last commit,
//! immediately after a milestone, on quit, on "Back up now"), fetch → fast-forward /
//! merge / conflict → push, retry with backoff (1, 5, 15 min), offline queue,
//! large-file exclusion.
//!
//! Everything here works on a [`SyncCtx`] (owned handles, no `AppState`), so the ticker,
//! the quit hook and the tests drive the same code.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use github::GithubService;
use serde::{Deserialize, Serialize};
use store::Store;
use tw_core::{AppError, AppResult, ErrorKind, ProjectId, fsutil, project::Project};
use vcs::sync::Integrate;

use crate::commands::sync::{BackupState, BackupStatusEvent, LargeFile};
use crate::services::vcs::VcsState;
use crate::services::write::WriteSessions;
use crate::state::Notifier;

/// `.thesis/backup.json`: per-clone backup memory (gitignored).
pub const PERSIST_FILE: &str = ".thesis/backup.json";
/// Quiet period after the last commit before an automatic push.
pub const DEBOUNCE: Duration = Duration::from_secs(120);
/// Retry delays after the 1st, 2nd, 3rd+ failure.
pub const BACKOFF: [Duration; 3] = [Duration::from_secs(60), Duration::from_secs(300), Duration::from_secs(900)];
pub const QUIT_BUDGET: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Persisted {
    pub last_push_at: Option<DateTime<Utc>>,
    /// `milestone/*` tags known to be on GitHub.
    #[serde(default)]
    pub pushed_tags: Vec<String>,
    /// The GitHub repository exists but the app can't reach it yet (`<owner>/<name>`).
    #[serde(default)]
    pub needs_access: Option<String>,
    #[serde(default)]
    pub repo_private: Option<bool>,
}

pub fn load_persisted(root: &Path) -> Persisted {
    std::fs::read(root.join(PERSIST_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_persisted(root: &Path, p: &Persisted) -> AppResult<()> {
    let path = root.join(PERSIST_FILE);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let bytes = serde_json::to_vec_pretty(p).map_err(|e| AppError::internal(e.to_string()))?;
    fsutil::write_atomic(&path, &bytes)?;
    Ok(())
}

/// Remember a successful push (also used by the demo seed: "backed up 4 min ago").
pub fn record_push(root: &Path, at: DateTime<Utc>) -> AppResult<()> {
    let mut p = load_persisted(root);
    p.last_push_at = Some(at);
    p.pushed_tags = milestone_tags(root);
    p.needs_access = None;
    save_persisted(root, &p)
}

/// New project whose repository still needs the browser steps (`services::backup`).
pub fn mark_needs_access(root: &Path, repo: &str) -> AppResult<()> {
    let mut p = load_persisted(root);
    p.needs_access = Some(repo.to_string());
    save_persisted(root, &p)
}

fn head_time(root: &Path) -> Option<DateTime<Utc>> {
    let repo = git2::Repository::open(root).ok()?;
    let id = repo.head().ok()?.target()?;
    let commit = repo.find_commit(id).ok()?;
    Utc.timestamp_opt(commit.time().seconds(), 0).single()
}

fn milestone_tags(root: &Path) -> Vec<String> {
    let Ok(repo) = git2::Repository::open(root) else { return vec![] };
    let mut tags: Vec<String> = repo
        .tag_names(Some(&format!("{}*", vcs::milestone::TAG_PREFIX)))
        .map(|t| t.iter().flatten().map(str::to_string).collect())
        .unwrap_or_default();
    tags.sort();
    tags
}

/// Local milestones whose tag is not on GitHub for the same commit.
fn unpushed_milestones(root: &Path) -> u32 {
    let Ok(repo) = git2::Repository::open(root) else { return 0 };
    let remote = vcs::remote::remote_milestones(&repo);
    let Ok(names) = repo.tag_names(Some(&format!("{}*", vcs::milestone::TAG_PREFIX))) else { return 0 };
    names
        .iter()
        .flatten()
        .filter(|name| {
            let Some(number) =
                name.strip_prefix(vcs::milestone::TAG_PREFIX).and_then(|n| n.trim_start_matches('v').parse().ok())
            else {
                return false;
            };
            let Ok(reference) = repo.find_reference(&format!("refs/tags/{name}")) else { return false };
            let Ok(commit) = reference.peel_to_commit() else { return false };
            remote.get(&number) != Some(&commit.id().to_string())
        })
        .count() as u32
}

/// What the cadence looks at.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyInput {
    /// "Back up to GitHub" in `thesis.toml [vcs]`.
    pub enabled: bool,
    /// Commits not on GitHub.
    pub ahead: u32,
    pub unpushed_milestones: u32,
    pub last_commit_at: Option<DateTime<Utc>>,
    pub next_retry_at: Option<DateTime<Utc>>,
    /// A merge conflict state is open: pushing is impossible until it is resolved,
    /// so the scheduler must not keep a timer (a resolution wakes it).
    pub conflict: bool,
    pub now: DateTime<Utc>,
}

/// Should the ticker push now? ("Back up now" and quit ignore this.)
pub fn push_due(p: &PolicyInput) -> bool {
    next_push_at(p).is_some_and(|at| at <= p.now)
}

/// When the scheduler must wake for this project (`None` = nothing pending, no timer).
pub fn next_push_at(p: &PolicyInput) -> Option<DateTime<Utc>> {
    if !p.enabled || p.conflict || (p.ahead == 0 && p.unpushed_milestones == 0) {
        return None;
    }
    // A milestone is a deliberate moment: push now (unless a retry backoff is running).
    if p.unpushed_milestones > 0 {
        return Some(p.next_retry_at.filter(|t| *t > p.now).unwrap_or(p.now));
    }
    // Otherwise wait for the quiet period after the last commit (debounced).
    let debounce = chrono::Duration::from_std(DEBOUNCE).unwrap_or_default();
    let at = match p.last_commit_at {
        Some(t) => t + debounce,
        None => p.now,
    };
    let at = p.next_retry_at.map_or(at, |retry| at.max(retry));
    Some(at.max(p.now))
}

/// Delay before the next automatic try after `failures` failures in a row.
pub fn backoff(failures: u32) -> Duration {
    BACKOFF[(failures.max(1) as usize - 1).min(BACKOFF.len() - 1)]
}

/// Runtime state of one project (this session).
#[derive(Debug, Clone, Default)]
pub struct Runtime {
    pub running: bool,
    pub failures: u32,
    pub next_retry_at: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub queued: bool,
    pub large_files: Vec<LargeFile>,
    /// A fetch already happened this session (on open).
    pub fetched: bool,
}

/// Owned handles for background sync work.
#[derive(Clone)]
pub struct SyncCtx {
    pub project_id: ProjectId,
    pub root: PathBuf,
    pub store: Arc<Store>,
    pub github: Arc<GithubService>,
    pub notifier: Arc<dyn Notifier>,
    pub write: Arc<WriteSessions>,
    pub vcs: Arc<VcsState>,
    pub author: vcs::Author,
    pub runtime: Arc<Mutex<Runtime>>,
    /// Wakes the sync scheduler when retry state or credentials change.
    pub wake: Arc<tokio::sync::Notify>,
}

/// GitHub HTTPS remotes need the token; local remotes (demo, tests) don't.
pub fn needs_token(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://") || url.starts_with("git@")
}

impl SyncCtx {
    fn rt(&self) -> std::sync::MutexGuard<'_, Runtime> {
        self.runtime.lock().expect("sync runtime")
    }

    fn remote(&self) -> Option<String> {
        vcs::remote_url(&self.root).ok().flatten()
    }

    fn backup_enabled(&self) -> bool {
        Project::open(&self.root).map(|p| p.manifest.vcs.backup).unwrap_or(true)
    }

    fn head_is_milestone(&self) -> bool {
        let Ok(repo) = git2::Repository::open(&self.root) else { return false };
        let Some(head) = repo.head().ok().and_then(|h| h.target()) else { return false };
        let Ok(names) = repo.tag_names(Some(&format!("{}*", vcs::milestone::TAG_PREFIX))) else { return false };
        names.iter().flatten().any(|name| {
            repo.find_reference(&format!("refs/tags/{name}"))
                .ok()
                .and_then(|r| r.peel_to_commit().ok())
                .is_some_and(|c| c.id() == head)
        })
    }

    /// Current status (no network).
    pub fn status(&self) -> BackupStatusEvent {
        let rt = self.rt().clone();
        let persisted = load_persisted(&self.root);
        let counts = vcs::remote_counts(&self.root).unwrap_or_default();
        let conflicts = vcs::sync::load_state(&self.root).map(|s| s.open_files().len() as u32).unwrap_or(0);
        let remote = self.remote();
        let state = match &remote {
            None if persisted.needs_access.is_some() => BackupState::NeedsAccess,
            None => BackupState::LocalOnly,
            Some(_) if rt.running => BackupState::Pushing,
            Some(_) if persisted.needs_access.is_some() => BackupState::NeedsAccess,
            Some(url) if needs_token(url) && !self.github.is_connected() => BackupState::NotConnected,
            Some(_) if rt.reason.is_some() => BackupState::Failed,
            Some(_) => BackupState::Idle,
        };
        // Before the first backup of this clone (demo world, fresh clone): HEAD is on
        // GitHub with nothing ahead, so its commit time is the best "backed up … ago".
        let last_push_at = persisted.last_push_at.or_else(|| {
            (remote.is_some() && counts.ahead == 0 && counts.behind == 0).then(|| head_time(&self.root)).flatten()
        });
        BackupStatusEvent {
            project_id: self.project_id.to_string(),
            state,
            last_push_at,
            ahead_by: if remote.is_some() { counts.ahead } else { 0 },
            reason: rt.reason.clone(),
            next_retry_at: rt.next_retry_at,
            queued: rt.queued,
            milestones_backed_up: counts.milestones,
            conflicts,
            large_files: rt.large_files.clone(),
        }
    }

    pub fn emit(&self) -> BackupStatusEvent {
        let s = self.status();
        self.notifier.backup_status(s.clone());
        s
    }

    /// `.gitignore` the files GitHub would reject (called before every version commit).
    pub fn refresh_large_files(&self) {
        let root = self.root.clone();
        if let Ok(large) = vcs::sync::exclude_large_files(&root, vcs::sync::LARGE_FILE_LIMIT) {
            self.rt().large_files = large.into_iter().map(|(path, bytes)| LargeFile { path, bytes }).collect();
        }
    }

    /// A commit (or milestone) was just saved. Quiet autosaves wait for the debounce;
    /// a milestone on HEAD is backed up right away.
    pub async fn after_version(&self) {
        if !self.backup_enabled() || self.remote().is_none() {
            return;
        }
        if self.head_is_milestone() || self.wants_push(Utc::now()) {
            self.run(true).await;
        }
    }

    /// Would a push be allowed right now (policy, backoff, sign-in)?
    pub fn wants_push(&self, now: DateTime<Utc>) -> bool {
        let Some(url) = self.remote() else { return false };
        if needs_token(&url) && !self.github.is_connected() {
            return false;
        }
        self.due(now)
    }

    /// Should the ticker run [`Self::run`] now?
    pub fn due(&self, now: DateTime<Utc>) -> bool {
        self.policy_input(now).is_some_and(|p| push_due(&p))
    }

    /// When this project needs a push (`None` = nothing pending, no timer).
    pub fn next_due(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.policy_input(now).and_then(|p| next_push_at(&p))
    }

    /// Snapshot for the policy (git counts only; cheap enough for the scheduler).
    fn policy_input(&self, now: DateTime<Utc>) -> Option<PolicyInput> {
        let url = self.remote()?;
        if needs_token(&url) && !self.github.is_connected() {
            return None;
        }
        let rt = self.rt().clone();
        if rt.running || !self.backup_enabled() {
            return None;
        }
        let counts = vcs::remote_counts(&self.root).unwrap_or_default();
        Some(PolicyInput {
            enabled: true,
            ahead: counts.ahead,
            unpushed_milestones: unpushed_milestones(&self.root),
            last_commit_at: head_time(&self.root),
            next_retry_at: rt.next_retry_at,
            conflict: vcs::sync::load_state(&self.root).is_some(),
            now,
        })
    }

    async fn credentials(&self, url: &str) -> AppResult<Option<vcs::Credentials>> {
        if !needs_token(url) {
            return Ok(None);
        }
        let token = self.github.access_token().await?;
        Ok(Some(vcs::Credentials::github_token(token)))
    }

    /// Flush buffers and commit everything pending (an autosave) before git touches files.
    async fn settle(&self) -> AppResult<()> {
        if let Some(s) = self.write.existing(self.project_id) {
            s.flush().await?;
        }
        let vcs = self.vcs.clone();
        let id = self.project_id;
        crate::services::blocking(move || vcs.settle_blocking(id).map(|_| ())).await
    }

    /// Fetch + integrate (+ push when `push`). Errors are recorded in the status; the
    /// returned status is the final one.
    pub async fn run(&self, push: bool) -> BackupStatusEvent {
        // Nothing to do (no repository, or the sign-in that the HTTPS remote needs is gone).
        let Some(url) = self.remote() else { return self.status() };
        if needs_token(&url) && !self.github.is_connected() {
            return self.status();
        }
        {
            let mut rt = self.rt();
            if rt.running {
                drop(rt);
                return self.status();
            }
            rt.running = true;
        }
        self.emit();
        let result = self.run_inner(push).await;
        {
            let mut rt = self.rt();
            rt.running = false;
            match &result {
                Ok(()) => {
                    rt.failures = 0;
                    rt.next_retry_at = None;
                    rt.reason = None;
                    rt.queued = false;
                }
                Err(e) => {
                    rt.failures += 1;
                    rt.next_retry_at = Some(Utc::now() + backoff(rt.failures));
                    rt.queued = e.kind == ErrorKind::Network && e.message == vcs::remote::OFFLINE;
                    rt.reason = Some(match e.kind {
                        ErrorKind::Network if rt.queued => vcs::remote::OFFLINE.to_string(),
                        _ => e.message.clone(),
                    });
                    tracing::warn!(project = %self.project_id, error = %e, failures = rt.failures, "backup failed");
                }
            }
        }
        let status = self.emit();
        // The run may have armed a retry (started outside the ticker: open, version,
        // "Back up now") or cleared one. Either way the scheduler must recompute.
        self.wake.notify_one();
        status
    }

    async fn run_inner(&self, push: bool) -> AppResult<()> {
        let Some(url) = self.remote() else { return Ok(()) };
        // Large files never reach a commit.
        let root = self.root.clone();
        let large =
            crate::services::blocking(move || vcs::sync::exclude_large_files(&root, vcs::sync::LARGE_FILE_LIMIT))
                .await
                .unwrap_or_default();
        self.rt().large_files = large.into_iter().map(|(path, bytes)| LargeFile { path, bytes }).collect();
        self.settle().await?;
        let creds = self.credentials(&url).await?;
        self.fetch_integrate(creds.clone()).await?;
        if !push || vcs::sync::load_state(&self.root).is_some() {
            return Ok(());
        }
        let root = self.root.clone();
        let c2 = creds.clone();
        let pushed = crate::services::blocking(move || vcs::push(&root, c2.as_ref())).await;
        match pushed {
            Err(e) if e.kind == ErrorKind::Conflict => {
                // GitHub moved on since the fetch: merge once more, then push.
                self.fetch_integrate(creds.clone()).await?;
                if vcs::sync::load_state(&self.root).is_some() {
                    return Ok(());
                }
                let root = self.root.clone();
                crate::services::blocking(move || vcs::push(&root, creds.as_ref())).await?;
            }
            other => other?,
        }
        record_push(&self.root, Utc::now())?;
        Ok(())
    }

    async fn fetch_integrate(&self, creds: Option<vcs::Credentials>) -> AppResult<()> {
        let root = self.root.clone();
        let author = self.author.clone();
        let vcs_state = self.vcs.clone();
        let id = self.project_id;
        let outcome = crate::services::blocking(move || {
            vcs::fetch(&root, creds.as_ref())?;
            // Serialize with autosaves/versions of this project.
            let pv = vcs_state.project(id);
            let _g = pv.git_lock();
            vcs::sync::integrate(&root, &author)
        })
        .await?;
        self.rt().fetched = true;
        let changed = match outcome {
            Integrate::FastForward { changed } | Integrate::Merged { changed, .. } => changed,
            Integrate::Conflicts(_) | Integrate::NoRemote | Integrate::UpToDate => vec![],
        };
        if !changed.is_empty() {
            if let Some(s) = self.write.existing(self.project_id) {
                s.handle_external(changed.clone()).await;
            }
            let root = self.root.clone();
            let store = self.store.clone();
            let _ = crate::services::blocking(move || store.reindex_if_registered(&root).map(|_| ())).await;
        }
        Ok(())
    }

    /// Quit: push what's waiting (when backup is on) within `budget`. Blocking.
    pub fn push_on_quit(&self, budget: Duration) {
        let Some(url) = self.remote() else { return };
        if !self.backup_enabled() || vcs::sync::load_state(&self.root).is_some() {
            return;
        }
        let counts = vcs::remote_counts(&self.root).unwrap_or_default();
        if counts.ahead == 0 && unpushed_milestones(&self.root) == 0 {
            return;
        }
        let creds = if needs_token(&url) {
            match tauri::async_runtime::block_on(self.github.access_token()) {
                Ok(t) => Some(vcs::Credentials::github_token(t)),
                Err(_) => return,
            }
        } else {
            None
        };
        let root = self.root.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let r = vcs::push(&root, creds.as_ref()).and_then(|_| record_push(&root, Utc::now()));
            let _ = tx.send(r);
        });
        match rx.recv_timeout(budget) {
            Ok(Ok(())) => tracing::info!(project = %self.project_id, "backed up on quit"),
            Ok(Err(e)) => tracing::warn!(project = %self.project_id, error = %e, "backup on quit failed"),
            Err(_) => tracing::warn!(project = %self.project_id, "backup on quit: time budget exhausted"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 5, h, m, 0).unwrap()
    }

    fn input(enabled: bool) -> PolicyInput {
        PolicyInput {
            enabled,
            ahead: 1,
            unpushed_milestones: 0,
            last_commit_at: Some(at(13, 0)),
            next_retry_at: None,
            conflict: false,
            now: at(13, 2),
        }
    }

    #[test]
    fn quiet_cadence_pushes_two_minutes_after_the_last_commit() {
        let mut p = input(true);
        p.now = at(13, 1);
        assert!(!push_due(&p), "still inside the quiet period");
        p.now = at(13, 2);
        assert!(push_due(&p), "two minutes after the last commit");
        p.now = at(14, 0);
        p.ahead = 0;
        assert!(!push_due(&p), "nothing waiting");
        p.ahead = 1;
        p.last_commit_at = None;
        assert!(push_due(&p), "no commit clock known");
    }

    #[test]
    fn milestone_pushes_immediately_and_off_never_pushes() {
        let mut p = input(true);
        p.now = at(13, 0);
        p.unpushed_milestones = 1;
        assert!(push_due(&p), "milestones do not wait for the quiet period");
        p.enabled = false;
        assert!(!push_due(&p), "Back up to GitHub off");
    }

    #[test]
    fn unresolved_conflict_waits_for_a_resolution_wake() {
        // A run succeeds without pushing while a conflict state is open: no timer
        // may be armed, or the ticker spins on a deadline that never moves.
        let mut p = input(true);
        p.conflict = true;
        assert!(!push_due(&p), "no spin while the conflict is open");
        assert_eq!(next_push_at(&p), None, "no timer: only a resolution wake");
        p.unpushed_milestones = 1;
        assert_eq!(next_push_at(&p), None, "milestones wait for the conflict too");
        p.conflict = false;
        assert!(push_due(&p), "resolved: the ticker pushes on the next wake");
    }

    #[test]
    fn retry_waits_for_backoff() {
        let mut p = input(true);
        p.next_retry_at = Some(at(13, 3));
        assert!(!push_due(&p));
        p.now = at(13, 3);
        assert!(push_due(&p));
        assert_eq!(backoff(1), Duration::from_secs(60));
        assert_eq!(backoff(2), Duration::from_secs(300));
        assert_eq!(backoff(3), Duration::from_secs(900));
        assert_eq!(backoff(9), Duration::from_secs(900));
    }

    #[test]
    fn scheduler_wakes_only_for_pending_work() {
        let p = input(true);
        // One commit ahead, last commit 13:00: wake at 13:02, no earlier.
        assert_eq!(next_push_at(&p), Some(at(13, 2)));
        let mut idle = p.clone();
        idle.ahead = 0;
        assert_eq!(next_push_at(&idle), None, "clean tree: no timer at all");
        idle.enabled = false;
        idle.ahead = 1;
        assert_eq!(next_push_at(&idle), None, "backup off: no timer");
        // Retry backoff is later than the debounce.
        let mut retry = p.clone();
        retry.next_retry_at = Some(at(13, 5));
        assert_eq!(next_push_at(&retry), Some(at(13, 5)));
        // A milestone is due now; a running backoff still pushes it to the retry time.
        let mut milestone = p.clone();
        milestone.unpushed_milestones = 1;
        milestone.last_commit_at = Some(at(13, 1));
        assert_eq!(next_push_at(&milestone), Some(at(13, 2)));
        milestone.next_retry_at = Some(at(13, 4));
        assert_eq!(next_push_at(&milestone), Some(at(13, 4)));
    }

    #[test]
    fn persisted_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load_persisted(tmp.path()), Persisted::default());
        mark_needs_access(tmp.path(), "lena/masters-thesis").unwrap();
        assert_eq!(load_persisted(tmp.path()).needs_access.as_deref(), Some("lena/masters-thesis"));
        record_push(tmp.path(), at(13, 32)).unwrap();
        let p = load_persisted(tmp.path());
        assert_eq!(p.last_push_at, Some(at(13, 32)));
        assert_eq!(p.needs_access, None);
    }
}
