//! git2 version history for Paper Writer (overview §5, Issue 4 §1).
//!
//! All history is plain git on `main` in the project folder; meaning is carried in
//! commit trailers ([`trailers`]) so any git tool still works.
//!
//! - [`repo`]: `init` ("Create thesis", `Thesis-Version: 1`), author signature, stale `index.lock` cleanup.
//! - [`trailers`]: `Thesis-*` trailer parse/format, commit kinds.
//! - [`commit`]: autosave / version / library / import / restore commits (stage only changed paths,
//!   never `exports/` or `.thesis/`), word deltas, changed paths.
//! - [`history`]: revwalk paging with per-commit stats, version numbering.
//! - [`milestone`]: annotated `milestone/vNN` tags with export metadata.
//! - [`restore`]: checkout paths of a commit into the working tree.
//! - [`remote`]: remote, fetch, push, ahead/behind (owner: slice `sync`).
//! - [`sync`]: fast-forward / three-way merge / conflict state (owner: slice `sync`).
//! - [`clone`]: clone from GitHub (owner: slice `sync`).

use chrono::{DateTime, Utc};
use tw_core::AppError;

pub mod area;
pub mod clone;
pub mod commit;
pub mod history;
pub mod migrate;
pub mod milestone;
pub mod remote;
pub mod repo;
pub mod restore;
pub mod sync;
pub mod trailers;

pub use area::Area;
pub use commit::{
    ChangeSet, ChangeStatus, CommitInfo, CommitRequest, FileChange, Scope, WordDelta, changed_paths, changed_since,
    changes, commit, commit_paths, word_delta,
};
pub use history::{
    LogEntry, LogPage, LogQuery, compare, entry, entry_of, file_at, label_of, labels, latest_label, latest_version,
    log, max_version, next_version, resolve, resolve_area,
};
pub use migrate::{MigrateOutcome, migrate};
pub use milestone::{Milestone, MilestoneInfo, create_milestone, milestone_tag, milestones, next_number};
pub use remote::{Credentials, RemoteCounts, fetch, push, remote_counts, remote_url, remove_remote, set_remote};
pub use repo::{InitOutcome, clean_stale_index_lock, configure, head_id, head_message, init, open};
pub use restore::{RestoreOutcome, area_restore_paths, checkout_area, checkout_paths, restore_paths};
pub use trailers::{Kind, Trailers};

pub const DEFAULT_BRANCH: &str = "main";
pub const REMOTE: &str = "origin";
pub const INITIAL_MESSAGE: &str = "Create thesis\n\nThesis-Version: 1\n";
/// Trailer that numbers user-visible versions (History "v1", "v2", …; Issue 4).
pub const VERSION_TRAILER: &str = trailers::VERSION;

/// Paths that are never staged (also in `.gitignore`; enforced here too).
pub const NEVER_STAGE: &[&str] = &["exports/", ".thesis/", "library/pdf/"];

pub(crate) fn git_err(context: &str) -> impl FnOnce(git2::Error) -> AppError + '_ {
    move |e| AppError::internal(context.to_string()).with_detail(e.message().to_string())
}

/// Run a git call that reads the working folder. The app and other programs replace files at any
/// time; git gives up when a file changes between its look at the size and the read, so look again.
pub fn settled<T>(mut read: impl FnMut() -> Result<T, git2::Error>) -> Result<T, git2::Error> {
    use git2::ErrorClass::{Filesystem, Os};
    for _ in 0..5 {
        match read() {
            Err(e) if matches!(e.class(), Os | Filesystem) => std::thread::sleep(std::time::Duration::from_millis(40)),
            done => return done,
        }
    }
    read()
}

/// Commit author. `None` fields fall back to the user's git config, then to "Paper Writer".
#[derive(Debug, Clone, Default)]
pub struct Author {
    pub name: Option<String>,
    pub email: Option<String>,
    /// Fixed commit time (demo seed / tests); `None` = now.
    pub time: Option<DateTime<Utc>>,
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::path::Path;

    use super::Author;

    pub fn project(dir: &Path) {
        std::fs::create_dir_all(dir.join("chapters")).unwrap();
        std::fs::create_dir_all(dir.join(".thesis")).unwrap();
        std::fs::create_dir_all(dir.join("exports")).unwrap();
        std::fs::write(dir.join(".gitignore"), tw_core::project::GITIGNORE).unwrap();
        std::fs::write(dir.join("thesis.toml"), "schema = 1\n").unwrap();
        std::fs::write(dir.join("main.typ"), "= Hello\n").unwrap();
        std::fs::write(dir.join("chapters/01-introduction.typ"), "= Intro\n").unwrap();
        std::fs::write(dir.join(".thesis/thumb.png"), "png").unwrap();
        std::fs::write(dir.join("exports/thesis.pdf"), "pdf").unwrap();
    }

    pub fn author() -> Author {
        Author { name: Some("Lena Hoffmann".into()), email: Some("lena@example.org".into()), time: None }
    }

    /// Bare repository with `main` as HEAD, independent of the machine's
    /// `init.defaultBranch` (libgit2 defaults to `master` when it is unset).
    pub fn bare_repo(dir: &Path) {
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(crate::DEFAULT_BRANCH).unwrap();
        opts.bare(true);
        crate::repo::configure(&git2::Repository::init_opts(dir, &opts).unwrap()).unwrap();
    }

    /// A project with its initial commit, in a temp dir.
    pub fn repo() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir);
        super::init(&dir, &author()).unwrap();
        (tmp, dir)
    }
}

#[cfg(test)]
mod tests {
    use super::settled;
    use git2::{Error, ErrorClass, ErrorCode};

    #[test]
    fn settled_reads_again_when_a_file_changed_and_passes_other_errors_on() {
        // What git says when a file got shorter between its look at the size and the read.
        let changed = || Error::new(ErrorCode::GenericError, ErrorClass::Os, "error reading file for hashing");
        let mut calls = 0;
        let read = settled(|| {
            calls += 1;
            if calls < 4 { Err(changed()) } else { Ok(calls) }
        });
        assert_eq!(read.unwrap(), 4);

        assert!(settled(|| Err::<(), _>(changed())).is_err(), "gives up in the end");

        let mut calls = 0;
        let missing = settled(|| {
            calls += 1;
            Err::<(), _>(Error::new(ErrorCode::NotFound, ErrorClass::Reference, "no such branch"))
        });
        assert!(missing.is_err());
        assert_eq!(calls, 1);
    }
}
