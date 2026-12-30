//! GitHub backup for a newly created project (Issue 1 §7.3, §8.3): bind the repo
//! prepared during onboarding (11F) or the one chosen in the sheet, or create a
//! private `<slug>`; set it as `origin`; push in the background. Progress goes to
//! `vcs://status` (`creating-repo` → `pushing` → `pushed` | `failed` | `needs-access`).
//!
//! `needs-access`: the GitHub App can't create (or reach) the repository without the
//! user in the browser. The project stays local (git history works) and the UI shows
//! [`NEEDS_ACCESS`]; project creation is never blocked.

use std::path::PathBuf;
use std::sync::Arc;

use github::{GithubService, RepoSetup};
use store::Store;
use tw_core::{AppResult, ErrorKind, ProjectId, project::Project, settings::PendingRepo};

use crate::events::VcsStatus;
use crate::services::blocking;
use crate::state::Notifier;

/// Where the remote comes from.
#[derive(Debug, Clone)]
pub enum RemoteChoice {
    /// An existing repository URL (chosen in the sheet or prepared on 11F).
    Existing { url: String, pending: Option<PendingRepo> },
    /// Create a new repository named after the project folder.
    Create { name: String, private: bool },
}

pub struct BackupJob {
    pub project_id: ProjectId,
    pub root: PathBuf,
    pub choice: RemoteChoice,
}

/// Shown (toast) when a new project's backup needs the browser steps.
pub const NEEDS_ACCESS: &str =
    "Backup needs access to a GitHub repository — finish in Settings › This project › Backup";

enum Outcome {
    Pushed(String),
    NeedsAccess { owner: String, name: String },
}

fn status(n: &Arc<dyn Notifier>, id: ProjectId, state: &str, message: Option<String>) {
    n.vcs_status(VcsStatus { project_id: id.to_string(), state: state.into(), message });
}

/// Spawn the backup on the async runtime; never blocks the caller.
pub fn spawn(job: BackupJob, github: Arc<GithubService>, store: Arc<Store>, notifier: Arc<dyn Notifier>) {
    tauri::async_runtime::spawn(async move {
        let id = job.project_id;
        let root = job.root.clone();
        match run(job, &github, &store, &notifier).await {
            Ok(Outcome::Pushed(url)) => status(&notifier, id, "pushed", Some(url)),
            Ok(Outcome::NeedsAccess { owner, name }) => {
                tracing::info!(project = %id, "backup needs repository access in the browser");
                let _ = crate::services::sync::backup::mark_needs_access(&root, &format!("{owner}/{name}"));
                status(&notifier, id, "needs-access", Some(NEEDS_ACCESS.into()));
            }
            Err(e) => {
                tracing::warn!(project = %id, error = %e, "backup failed");
                status(&notifier, id, "failed", Some(e.message));
            }
        }
    });
}

async fn run(
    job: BackupJob,
    github: &GithubService,
    store: &Store,
    notifier: &Arc<dyn Notifier>,
) -> AppResult<Outcome> {
    let id = job.project_id;
    let (url, pending) = match job.choice {
        RemoteChoice::Existing { url, pending } => (url, pending),
        RemoteChoice::Create { name, private } => {
            status(notifier, id, "creating-repo", Some(name.clone()));
            let mut attempt = name.clone();
            let mut n = 2;
            let repo = loop {
                match github.create_repo(&attempt, private).await {
                    Ok(RepoSetup::Ready { repo }) => break repo,
                    Ok(RepoSetup::NeedsBrowser { owner, name, .. }) => {
                        return Ok(Outcome::NeedsAccess { owner, name });
                    }
                    Err(e) if e.kind == ErrorKind::Conflict && n <= 9 => {
                        attempt = format!("{name}-{n}");
                        n += 1;
                    }
                    Err(e) => return Err(e),
                }
            };
            (repo.clone_url, None)
        }
    };

    // Record the remote in thesis.toml (files are the truth) and in git.
    let root = job.root.clone();
    let url2 = url.clone();
    blocking(move || {
        vcs::set_remote(&root, &url2)?;
        let mut project = Project::open(&root)?;
        project.manifest.vcs.remote = Some(url2.clone());
        if let Some(p) = &pending {
            project.manifest.vcs.backup = p.auto_backup;
        }
        project.save_manifest()?;
        Ok(())
    })
    .await?;
    let _ = store.reindex_if_registered(&job.root);

    status(notifier, id, "pushing", None);
    let token = github.access_token().await?;
    let root = job.root.clone();
    blocking(move || {
        // Never back up a file GitHub rejects (> 50 MB).
        let _ = vcs::sync::exclude_large_files(&root, vcs::sync::LARGE_FILE_LIMIT);
        vcs::push(&root, Some(&vcs::Credentials::github_token(token)))?;
        crate::services::sync::backup::record_push(&root, chrono::Utc::now())
    })
    .await?;
    Ok(Outcome::Pushed(url))
}
