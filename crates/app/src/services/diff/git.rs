//! The few git reads the diff needs (git2 for trees/blobs; revision names resolve
//! through `vcs` so `v22` and `milestone/v22` work like everywhere else). All
//! functions are blocking.

use std::collections::BTreeMap;
use std::path::Path;

use git2::{Delta, DiffOptions, ObjectType, Oid, Repository, Tree};
use tw_core::{AppError, AppResult};

use crate::commands::diff::{DiffFileStatus, NOW};

/// One side of a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Commit(Oid),
    /// Working tree.
    Now,
}

impl Side {
    /// `full sha` or `now`.
    pub fn id(&self) -> String {
        match self {
            Side::Commit(o) => o.to_string(),
            Side::Now => NOW.to_string(),
        }
    }

    pub fn short(&self) -> String {
        match self {
            Side::Commit(o) => o.to_string()[..10].to_string(),
            Side::Now => NOW.to_string(),
        }
    }
}

fn git_err(e: git2::Error) -> AppError {
    AppError::internal(format!("git: {}", e.message()))
}

pub fn open(root: &Path) -> AppResult<Repository> {
    Repository::open(root).map_err(|e| AppError::not_found(format!("No history for this project ({})", e.message())))
}

/// Resolve a revision (`HEAD`, sha, `v23`, `milestone/v22`, `now`).
pub fn resolve(root: &Path, rev: &str) -> AppResult<Side> {
    if rev.eq_ignore_ascii_case(NOW) {
        return Ok(Side::Now);
    }
    let id = vcs::resolve(root, rev)?;
    let oid = Oid::from_str(&id).map_err(|_| AppError::not_found(format!("Unknown version {rev}")))?;
    Ok(Side::Commit(oid))
}

fn tree<'r>(repo: &'r Repository, side: Side) -> AppResult<Option<Tree<'r>>> {
    match side {
        Side::Commit(oid) => Ok(Some(repo.find_commit(oid).map_err(git_err)?.tree().map_err(git_err)?)),
        Side::Now => Ok(None),
    }
}

/// Paths never shown in a thesis diff (also never committed).
pub fn ignored(path: &str) -> bool {
    path.starts_with(".thesis/")
        || path.starts_with("exports/")
        || path.starts_with(".git/")
        || path == ".DS_Store"
        || path.ends_with("/.DS_Store")
}

/// Changed paths between two sides (`/`-separated), sorted.
pub fn changed_files(repo: &Repository, base: Side, target: Side) -> AppResult<Vec<(String, DiffFileStatus)>> {
    if base == target && base != Side::Now {
        return Ok(Vec::new());
    }
    let mut opts = DiffOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true).ignore_submodules(true);
    // libgit2 2.0 refreshes the index on a read by default; that would race a commit's index lock.
    opts.update_index(false);
    // Diff `from → to`; with `now` on the left we diff the other way round and swap.
    let (from, to, swapped) = match (base, target) {
        (Side::Now, Side::Commit(_)) => (target, base, true),
        _ => (base, target, false),
    };
    let from_tree = tree(repo, from)?;
    let diff = match to {
        Side::Commit(_) => repo.diff_tree_to_tree(from_tree.as_ref(), tree(repo, to)?.as_ref(), Some(&mut opts)),
        Side::Now => vcs::settled(|| repo.diff_tree_to_workdir_with_index(from_tree.as_ref(), Some(&mut opts))),
    }
    .map_err(git_err)?;
    let mut out = BTreeMap::new();
    for d in diff.deltas() {
        let file = if d.status() == Delta::Deleted { d.old_file() } else { d.new_file() };
        let Some(path) = file.path().and_then(|p| p.to_str()).map(|p| p.replace('\\', "/")) else { continue };
        if ignored(&path) {
            continue;
        }
        let status = match (d.status(), swapped) {
            (Delta::Added | Delta::Untracked, false) | (Delta::Deleted, true) => DiffFileStatus::Added,
            (Delta::Deleted, false) | (Delta::Added | Delta::Untracked, true) => DiffFileStatus::Deleted,
            (Delta::Unmodified | Delta::Ignored, _) => continue,
            _ => DiffFileStatus::Modified,
        };
        out.insert(path, status);
    }
    Ok(out.into_iter().collect())
}

/// Contents of `path` on a side (`None` = doesn't exist there).
pub fn read(repo: &Repository, root: &Path, side: Side, path: &str) -> AppResult<Option<Vec<u8>>> {
    match side {
        Side::Now => match std::fs::read(root.join(path)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        },
        Side::Commit(oid) => {
            let tree = repo.find_commit(oid).map_err(git_err)?.tree().map_err(git_err)?;
            let Ok(entry) = tree.get_path(Path::new(path)) else { return Ok(None) };
            if entry.kind() != Some(ObjectType::Blob) {
                return Ok(None);
            }
            let blob = repo.find_blob(entry.id()).map_err(git_err)?;
            Ok(Some(blob.content().to_vec()))
        }
    }
}

/// Text of `path` (`None` when absent or not UTF-8).
pub fn read_text(repo: &Repository, root: &Path, side: Side, path: &str) -> AppResult<Option<String>> {
    Ok(read(repo, root, side, path)?.and_then(|b| String::from_utf8(b).ok()))
}

/// Write the tree of `oid` to `dest` (everything a compile needs: sources, figures,
/// bibliography; not the paper library). Atomic: built in a sibling temp dir, then
/// renamed. Returns immediately when `dest` already exists.
pub fn checkout(repo: &Repository, oid: Oid, dest: &Path) -> AppResult<()> {
    if dest.join(".tw-complete").is_file() {
        return Ok(());
    }
    let parent = dest.parent().ok_or_else(|| AppError::internal("diff checkout has no parent"))?;
    std::fs::create_dir_all(parent)?;
    let tmp = tempfile::Builder::new().prefix(".tmp-").tempdir_in(parent)?;
    let tree = repo.find_commit(oid).map_err(git_err)?.tree().map_err(git_err)?;
    let mut err = None;
    tree.walk(git2::TreeWalkMode::PreOrder, |dir, entry| {
        if entry.kind() != Some(ObjectType::Blob) {
            return git2::TreeWalkResult::Ok;
        }
        let path = format!("{dir}{}", entry.name().unwrap_or_default());
        if ignored(&path) || path.starts_with("library/") || path.starts_with("notes/") {
            return git2::TreeWalkResult::Ok;
        }
        let out = tmp.path().join(&path);
        let r = repo.find_blob(entry.id()).map_err(git_err).and_then(|b| {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&out, b.content())?;
            Ok(())
        });
        if let Err(e) = r {
            err = Some(e);
            return git2::TreeWalkResult::Abort;
        }
        git2::TreeWalkResult::Ok
    })
    .map_err(git_err)?;
    if let Some(e) = err {
        return Err(e);
    }
    std::fs::write(tmp.path().join(".tw-complete"), oid.to_string())?;
    let tmp = tmp.keep();
    if dest.exists() {
        // A concurrent checkout won the race (or an incomplete one is in the way).
        if dest.join(".tw-complete").is_file() {
            let _ = std::fs::remove_dir_all(&tmp);
            return Ok(());
        }
        let _ = std::fs::remove_dir_all(dest);
    }
    tw_core::fsutil::rename(&tmp, dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(repo: &Repository, files: &[(&str, &str)], msg: &str) -> Oid {
        let root = repo.workdir().unwrap().to_path_buf();
        let mut index = repo.index().unwrap();
        for (p, c) in files {
            std::fs::create_dir_all(root.join(p).parent().unwrap()).unwrap();
            std::fs::write(root.join(p), c).unwrap();
            index.add_path(Path::new(p)).unwrap();
        }
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let sig = git2::Signature::now("T", "t@example.org").unwrap();
        let parents: Vec<git2::Commit> = repo.head().ok().and_then(|h| h.peel_to_commit().ok()).into_iter().collect();
        let refs: Vec<&git2::Commit> = parents.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, msg, &tree, &refs).unwrap()
    }

    /// Comparing runs without the git lock: it must not write `.git/index` next to a commit.
    #[test]
    fn comparing_never_writes_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        let a = commit(&repo, &[("main.typ", "a")], "a");
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(dir.path().join("main.typ")).unwrap().set_modified(later).unwrap();
        let before = std::fs::read(dir.path().join(".git/index")).unwrap();
        assert!(changed_files(&repo, Side::Commit(a), Side::Now).unwrap().is_empty());
        assert!(before == std::fs::read(dir.path().join(".git/index")).unwrap(), "the index was rewritten");
    }

    #[test]
    fn changed_files_read_and_checkout() {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::init(dir.path()).unwrap();
        let a = commit(&repo, &[("main.typ", "a"), ("ch/1.typ", "one")], "a");
        let b = commit(&repo, &[("ch/1.typ", "two"), ("ch/2.typ", "new")], "b");
        let files = changed_files(&repo, Side::Commit(a), Side::Commit(b)).unwrap();
        assert_eq!(
            files,
            vec![("ch/1.typ".to_string(), DiffFileStatus::Modified), ("ch/2.typ".to_string(), DiffFileStatus::Added)]
        );
        // Reverse: the new file is "deleted".
        let back = changed_files(&repo, Side::Commit(b), Side::Commit(a)).unwrap();
        assert_eq!(back[1], ("ch/2.typ".to_string(), DiffFileStatus::Deleted));
        // Working tree.
        std::fs::write(dir.path().join("main.typ"), "changed").unwrap();
        std::fs::create_dir_all(dir.path().join(".thesis")).unwrap();
        std::fs::write(dir.path().join(".thesis/x"), "ignored").unwrap();
        let now = changed_files(&repo, Side::Commit(b), Side::Now).unwrap();
        assert_eq!(now, vec![("main.typ".to_string(), DiffFileStatus::Modified)]);
        let rev = changed_files(&repo, Side::Now, Side::Commit(b)).unwrap();
        assert_eq!(rev, vec![("main.typ".to_string(), DiffFileStatus::Modified)]);
        assert_eq!(read_text(&repo, dir.path(), Side::Commit(a), "ch/1.typ").unwrap().as_deref(), Some("one"));
        assert_eq!(read_text(&repo, dir.path(), Side::Now, "main.typ").unwrap().as_deref(), Some("changed"));
        assert_eq!(read_text(&repo, dir.path(), Side::Commit(a), "ch/2.typ").unwrap(), None);
        assert_eq!(resolve(dir.path(), "HEAD").unwrap(), Side::Commit(b));
        assert_eq!(resolve(dir.path(), "now").unwrap(), Side::Now);
        let dest = dir.path().join(".thesis/diff").join(a.to_string());
        checkout(&repo, a, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join("ch/1.typ")).unwrap(), "one");
        checkout(&repo, a, &dest).unwrap();
    }
}
