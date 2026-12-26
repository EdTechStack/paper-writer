//! Repository bootstrap: `init`, author signature, HEAD helpers, stale `index.lock` cleanup.

use std::path::Path;
use std::time::Duration;

use git2::{IndexAddOption, Oid, Repository, RepositoryInitOptions, Signature, Time};
use tw_core::{AppError, AppResult, product};

use crate::trailers::{self, Trailers};
use crate::{Author, DEFAULT_BRANCH, INITIAL_MESSAGE, git_err};

const FALLBACK_NAME: &str = product::NAME;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutcome {
    /// HEAD commit id.
    pub head: String,
    /// `false` if the folder already was a repository with commits (nothing changed).
    pub created: bool,
}

/// Open the project's repository (`root/.git` only; never a parent folder).
pub fn open(root: &Path) -> AppResult<Repository> {
    Repository::open(root).map_err(|e| {
        AppError::not_found("This project has no version history yet").with_detail(e.message().to_string())
    })
}

/// `git init` on `main`, stage everything not ignored, commit "Create thesis".
/// Idempotent: an existing repository with a HEAD commit is left untouched.
pub fn init(root: &Path, author: &Author) -> AppResult<InitOutcome> {
    // `Repository::open` does not search parent folders, so this only matches `root/.git`.
    if let Ok(repo) = Repository::open(root)
        && let Ok(head) = repo.head().and_then(|h| h.peel_to_commit())
    {
        respect_case(&repo).map_err(git_err("Could not write git config"))?;
        return Ok(InitOutcome { head: head.id().to_string(), created: false });
    }
    let mut opts = RepositoryInitOptions::new();
    opts.initial_head(DEFAULT_BRANCH).map_err(git_err("Could not create the git repository"))?;
    opts.no_reinit(false);
    let repo = Repository::init_opts(root, &opts).map_err(git_err("Could not create the git repository"))?;
    configure(&repo).map_err(git_err("Could not write git config"))?;
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    // Never stage app-local folders, manifest backups or leftover TeX build products, even
    // when the folder's own `.gitignore` (kept untouched on adopt) doesn't exclude them.
    let mut skip = |path: &Path, _: &[u8]| -> i32 {
        let p = path.to_string_lossy();
        i32::from(crate::commit::never_staged(&p) || is_tex_build_product(&p))
    };
    index
        .add_all(["*"], IndexAddOption::DEFAULT, Some(&mut skip))
        .map_err(git_err("Could not stage the project files"))?;
    index.write().map_err(git_err("Could not write the git index"))?;
    let tree_id = index.write_tree().map_err(git_err("Could not write the git tree"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
    let sig = signature(&repo, author)?;
    let oid = repo
        .commit(Some("HEAD"), &sig, &sig, INITIAL_MESSAGE, &tree, &[])
        .map_err(git_err("Could not create the initial commit"))?;
    // Issue 4 §3.2: the first commit is milestone v1.
    if let Ok(commit) = repo.find_commit(oid) {
        let message = trailers::format("Create thesis", None, &Trailers::default());
        repo.tag("milestone/v1", commit.as_object(), &sig, &message, false)
            .map_err(git_err("Could not save the first milestone"))?;
    }
    tracing::info!(path = %root.display(), commit = %oid, "git repository initialized");
    Ok(InitOutcome { head: oid.to_string(), created: true })
}

/// Git for Windows turns `\n` into `\r\n` on checkout by default and refuses paths over
/// 260 characters. Neither may happen in a project of ours.
pub fn configure(repo: &Repository) -> Result<(), git2::Error> {
    if cfg!(windows) {
        let mut cfg = repo.config()?.open_level(git2::ConfigLevel::Local)?;
        cfg.set_bool("core.autocrlf", false)?;
        cfg.set_bool("core.longpaths", true)?;
    }
    respect_case(repo)
}

/// On Windows ARM, libgit2 (1.9.7) compares names wrong when it ignores case: a file in a folder
/// whose name starts with a non-ASCII letter ("Kapitel/Übung.typ") counts as deleted and new at
/// once, forever. Proven by `tests/round_trip.rs` there; x64 is fine.
fn respect_case(repo: &Repository) -> Result<(), git2::Error> {
    if cfg!(all(windows, target_arch = "aarch64")) {
        repo.config()?.open_level(git2::ConfigLevel::Local)?.set_bool("core.ignorecase", false)?;
    }
    Ok(())
}

/// Files TeX writes next to the sources when compiled outside the app.
fn is_tex_build_product(path: &str) -> bool {
    const EXT: &[&str] =
        &["aux", "log", "out", "toc", "lof", "lot", "bbl", "blg", "bcf", "fls", "fdb_latexmk", "xdv", "synctex.gz"];
    path.ends_with(".run.xml") || EXT.iter().any(|e| path.ends_with(&format!(".{e}")))
}

pub(crate) fn signature(repo: &Repository, author: &Author) -> AppResult<Signature<'static>> {
    let cfg = repo.config().ok();
    let from_cfg = |key: &str| cfg.as_ref().and_then(|c| c.get_string(key).ok()).filter(|s| !s.trim().is_empty());
    let name = author.name.clone().filter(|s| !s.trim().is_empty()).or_else(|| from_cfg("user.name"));
    let email = author.email.clone().filter(|s| !s.trim().is_empty()).or_else(|| from_cfg("user.email"));
    let name = name.unwrap_or_else(|| FALLBACK_NAME.into());
    let email = email.unwrap_or_else(|| format!("{}@users.noreply.github.com", product::BINARY));
    let sig = match author.time {
        Some(t) => Signature::new(&name, &email, &Time::new(t.timestamp(), 0)),
        None => Signature::now(&name, &email),
    };
    sig.map_err(git_err("Invalid commit author"))
}

/// Message of the HEAD commit (smoke checks, History).
pub fn head_message(root: &Path) -> AppResult<String> {
    let repo = Repository::open(root).map_err(git_err("Not a git repository"))?;
    let head = repo.head().and_then(|h| h.peel_to_commit()).map_err(git_err("No commits yet"))?;
    Ok(head.message().unwrap_or_default().to_string())
}

/// HEAD commit id (`None` = no repository or no commits).
pub fn head_id(root: &Path) -> Option<String> {
    let repo = Repository::open(root).ok()?;
    repo.head().ok()?.peel_to_commit().ok().map(|c| c.id().to_string())
}

pub(crate) fn head_oid(repo: &Repository) -> Option<Oid> {
    repo.head().ok()?.peel_to_commit().ok().map(|c| c.id())
}

/// After a crash mid-commit: remove `.git/index.lock` when it is older than `max_age`
/// (Issue 4 §9; startup uses 60 s). A fresh lock may belong to a running git process
/// and is kept. Returns `true` if a lock was removed.
pub fn clean_stale_index_lock(root: &Path, max_age: Duration) -> bool {
    let lock = root.join(".git").join("index.lock");
    let Ok(meta) = std::fs::metadata(&lock) else { return false };
    let age = meta.modified().ok().and_then(|m| m.elapsed().ok()).unwrap_or_default();
    if age < max_age {
        return false;
    }
    match std::fs::remove_file(&lock) {
        Ok(()) => {
            tracing::warn!(path = %lock.display(), age_s = age.as_secs(), "removed stale git index.lock");
            true
        }
        Err(e) => {
            tracing::warn!(path = %lock.display(), error = %e, "could not remove stale index.lock");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{author, project};

    #[test]
    fn init_creates_main_with_trailer_and_respects_gitignore() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        project(&dir);
        let out = init(&dir, &author()).unwrap();
        assert!(out.created);
        let repo = Repository::open(&dir).unwrap();
        let head = repo.head().unwrap();
        assert_eq!(head.shorthand().unwrap(), "main");
        let commit = head.peel_to_commit().unwrap();
        assert_eq!(commit.message().unwrap(), INITIAL_MESSAGE);
        assert!(commit.message().unwrap().contains("Thesis-Version: 1"));
        assert_eq!(commit.author().name().unwrap(), "Lena Hoffmann");
        let tree = commit.tree().unwrap();
        assert!(tree.get_path(Path::new("main.typ")).is_ok());
        assert!(tree.get_path(Path::new("chapters/01-introduction.typ")).is_ok());
        assert!(tree.get_path(Path::new(".thesis/thumb.png")).is_err(), ".thesis is ignored");
        assert!(tree.get_path(Path::new("exports/thesis.pdf")).is_err(), "exports is ignored");
        // Idempotent.
        let again = init(&dir, &author()).unwrap();
        assert!(!again.created);
        assert_eq!(again.head, out.head);
        assert_eq!(head_message(&dir).unwrap(), INITIAL_MESSAGE);
        assert_eq!(head_id(&dir).as_deref(), Some(out.head.as_str()));
    }

    #[test]
    fn init_skips_build_products_and_backups_a_foreign_gitignore_lets_through() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("adopted");
        std::fs::create_dir_all(dir.join(".thesis")).unwrap();
        std::fs::write(dir.join(".gitignore"), "# mine\nbuild/\n").unwrap();
        for (name, text) in [
            ("main.tex", "\\documentclass{article}"),
            ("main.aux", "aux"),
            ("main.log", "log"),
            ("main.synctex.gz", "sync"),
            ("thesis.toml", "schema = 1"),
            ("thesis.toml.bak", "old"),
            (".thesis/build.log", "x"),
        ] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        init(&dir, &author()).unwrap();
        let repo = Repository::open(&dir).unwrap();
        let tree = repo.head().unwrap().peel_to_commit().unwrap().tree().unwrap();
        for kept in ["main.tex", "thesis.toml", ".gitignore"] {
            assert!(tree.get_path(Path::new(kept)).is_ok(), "{kept} is committed");
        }
        for skipped in ["main.aux", "main.log", "main.synctex.gz", "thesis.toml.bak", ".thesis/build.log"] {
            assert!(tree.get_path(Path::new(skipped)).is_err(), "{skipped} must not be committed");
        }
    }

    #[test]
    fn stale_index_lock_is_removed_fresh_one_kept() {
        let (_tmp, dir) = crate::testutil::repo();
        let lock = dir.join(".git/index.lock");
        std::fs::write(&lock, "").unwrap();
        assert!(!clean_stale_index_lock(&dir, Duration::from_secs(60)), "fresh lock is kept");
        assert!(lock.exists());
        assert!(clean_stale_index_lock(&dir, Duration::ZERO));
        assert!(!lock.exists());
        assert!(!clean_stale_index_lock(&dir, Duration::ZERO), "nothing to remove");
    }
}
