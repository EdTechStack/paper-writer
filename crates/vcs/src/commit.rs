//! Commits from the working tree (the DocumentStore flushes first): stage only the
//! changed paths in scope, never `exports/` or `.thesis/`, one commit on HEAD.
//! Used for autosaves, versions, library/import batches and restores.

use std::path::Path;
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeZone, Utc};
use git2::{Oid, Repository, Status, StatusOptions, Tree};
use tw_core::{AppError, AppResult};

use crate::repo::{head_oid, open, signature};
use crate::trailers::{self, Trailers};
use crate::{Author, NEVER_STAGE, git_err, settled};

/// Which working-tree paths a commit (or a change listing) covers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    /// Exactly these files (project-relative, `/`-separated).
    Paths(Vec<String>),
    /// Everything under these prefixes (`library/`, `notes/`).
    Prefixes(Vec<String>),
    /// Everything except these prefixes.
    Except(Vec<String>),
}

impl Scope {
    pub fn contains(&self, path: &str) -> bool {
        match self {
            Scope::All => true,
            Scope::Paths(p) => p.iter().any(|x| x == path),
            Scope::Prefixes(p) => p.iter().any(|x| under(path, x)),
            Scope::Except(p) => !p.iter().any(|x| under(path, x)),
        }
    }
}

fn under(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    path == prefix || path.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
}

pub(crate) fn never_staged(path: &str) -> bool {
    NEVER_STAGE.iter().any(|p| under(path, p)) || crate::Area::is_toml_backup(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WordDelta {
    pub added: u32,
    pub removed: u32,
}

impl WordDelta {
    pub fn add(&mut self, o: WordDelta) {
        self.added += o.added;
        self.removed += o.removed;
    }
    pub fn is_zero(&self) -> bool {
        self.added == 0 && self.removed == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub status: ChangeStatus,
    /// Prose word delta (`.typ` and `.md` files; zero otherwise).
    pub words: WordDelta,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeSet {
    pub files: Vec<FileChange>,
    pub words: WordDelta,
}

impl ChangeSet {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
    pub fn paths(&self) -> Vec<String> {
        self.files.iter().map(|f| f.path.clone()).collect()
    }
}

/// Prose words of a Markdown/plain file, trimmed of edge punctuation so
/// "three." and "three" compare equal.
fn plain_words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn counts_words(path: &str) -> bool {
    path.ends_with(".typ") || path.ends_with(".md")
}

/// Word-level insertions/deletions between two texts (prose words only), with the
/// same rule as `doc_tools::count_words` for `.typ` files.
pub fn word_delta(path: &str, old: &str, new: &str) -> WordDelta {
    if !counts_words(path) || old == new {
        return WordDelta::default();
    }
    if path.ends_with(".typ") {
        let (added, removed) = doc_tools::summarize::word_delta(old, new);
        return WordDelta { added, removed };
    }
    let (a, b) = (plain_words(old), plain_words(new));
    let deadline = Instant::now() + Duration::from_millis(200);
    let ops = similar::capture_diff_slices_deadline(similar::Algorithm::Myers, &a, &b, Some(deadline));
    let mut d = WordDelta::default();
    for op in ops {
        match op {
            similar::DiffOp::Insert { new_len, .. } => d.added += new_len as u32,
            similar::DiffOp::Delete { old_len, .. } => d.removed += old_len as u32,
            similar::DiffOp::Replace { old_len, new_len, .. } => {
                d.added += new_len as u32;
                d.removed += old_len as u32;
            }
            similar::DiffOp::Equal { .. } => {}
        }
    }
    d
}

const MAX_WORD_FILE: u64 = 4 << 20;

fn blob_text(repo: &Repository, tree: Option<&Tree<'_>>, path: &str) -> Option<String> {
    let entry = tree?.get_path(Path::new(path)).ok()?;
    let blob = repo.find_blob(entry.id()).ok()?;
    (blob.size() as u64 <= MAX_WORD_FILE).then(|| String::from_utf8_lossy(blob.content()).into_owned())
}

/// Paths in `scope` whose working-tree content differs from HEAD (incl. new,
/// untracked-but-not-ignored and deleted files). Sorted.
pub fn changed_paths(root: &Path, scope: &Scope) -> AppResult<Vec<String>> {
    let repo = open(root)?;
    statuses(&repo, scope)
}

fn statuses(repo: &Repository, scope: &Scope) -> AppResult<Vec<String>> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true).include_ignored(false).renames_head_to_index(false);
    let st = settled(|| repo.statuses(Some(&mut opts))).map_err(git_err("Could not read the project status"))?;
    let mut out: Vec<String> = st
        .iter()
        .filter(|e| !e.status().is_empty() && !e.status().contains(Status::IGNORED))
        .filter_map(|e| e.path().map(str::to_string))
        .filter(|p| !never_staged(p) && scope.contains(p))
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// Paths in `scope` that differ from `base` (a commit id / rev; `None` = HEAD),
/// without computing word stats (fast; export hooks).
pub fn changed_since(root: &Path, base: Option<&str>, scope: &Scope) -> AppResult<Vec<String>> {
    let repo = open(root)?;
    let base_tree = tree_of(&repo, base)?;
    match base {
        Some(_) => diff_tree_workdir(&repo, base_tree.as_ref(), scope),
        None => statuses(&repo, scope),
    }
}

fn tree_of<'a>(repo: &'a Repository, base: Option<&str>) -> AppResult<Option<Tree<'a>>> {
    match base {
        Some(rev) => Ok(Some(
            repo.revparse_single(rev)
                .and_then(|o| o.peel_to_tree())
                .map_err(|_| AppError::not_found(format!("Version {rev} not found")))?,
        )),
        None => Ok(head_oid(repo).and_then(|id| repo.find_commit(id).ok()).and_then(|c| c.tree().ok())),
    }
}

/// Changes of the working tree in `scope` against `base` (a commit id / rev; `None` = HEAD),
/// with word deltas.
pub fn changes(root: &Path, base: Option<&str>, scope: &Scope) -> AppResult<ChangeSet> {
    let repo = open(root)?;
    let base_tree = tree_of(&repo, base)?;
    let paths = match base {
        // Against an older commit: every path that differs between that tree and the working dir.
        Some(_) => diff_tree_workdir(&repo, base_tree.as_ref(), scope)?,
        None => statuses(&repo, scope)?,
    };
    let workdir = repo.workdir().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf());
    let mut set = ChangeSet::default();
    for path in paths {
        let old_exists = base_tree.as_ref().is_some_and(|t| t.get_path(Path::new(&path)).is_ok());
        let abs = workdir.join(&path);
        let new_exists = abs.is_file();
        let status = match (old_exists, new_exists) {
            (false, true) => ChangeStatus::Added,
            (true, false) => ChangeStatus::Deleted,
            (true, true) => ChangeStatus::Modified,
            (false, false) => continue,
        };
        let words = if counts_words(&path) {
            let old = blob_text(&repo, base_tree.as_ref(), &path).unwrap_or_default();
            let new = if new_exists && abs.metadata().map(|m| m.len() <= MAX_WORD_FILE).unwrap_or(false) {
                std::fs::read_to_string(&abs).unwrap_or_default()
            } else {
                String::new()
            };
            word_delta(&path, &old, &new)
        } else {
            WordDelta::default()
        };
        set.words.add(words);
        set.files.push(FileChange { path, status, words });
    }
    Ok(set)
}

pub(crate) fn diff_tree_workdir(repo: &Repository, tree: Option<&Tree<'_>>, scope: &Scope) -> AppResult<Vec<String>> {
    let mut opts = git2::DiffOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    let diff = settled(|| repo.diff_tree_to_workdir(tree, Some(&mut opts)))
        .map_err(git_err("Could not compare with the version"))?;
    let mut out: Vec<String> = diff
        .deltas()
        .filter_map(|d| d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().into_owned()))
        .filter(|p| !never_staged(p) && scope.contains(p))
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// What to commit.
#[derive(Debug, Clone, Default)]
pub struct CommitRequest {
    pub title: String,
    /// Free text between title and trailers.
    pub body: Option<String>,
    pub trailers: Trailers,
    pub scope: Scope,
    pub author: Author,
    /// Commit even if nothing changed (versions on an unchanged tree are refused by callers).
    pub allow_empty: bool,
}

/// A created commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    pub id: String,
    pub title: String,
    pub trailers: Trailers,
    pub time: DateTime<Utc>,
    /// Committed paths.
    pub files: Vec<String>,
}

/// Stage the changed paths in `req.scope` and commit on HEAD. `Ok(None)` when
/// nothing in scope changed (and `allow_empty` is off).
pub fn commit(root: &Path, req: &CommitRequest) -> AppResult<Option<CommitInfo>> {
    let repo = open(root)?;
    let paths = statuses(&repo, &req.scope)?;
    commit_in(root, repo, req, paths)
}

/// Commit exactly `paths` (already known changed, e.g. from [`changes`]), one
/// working-tree scan less than [`commit`].
pub fn commit_paths(root: &Path, req: &CommitRequest, paths: Vec<String>) -> AppResult<Option<CommitInfo>> {
    let repo = open(root)?;
    let mut paths: Vec<String> = paths.into_iter().filter(|p| !never_staged(p) && req.scope.contains(p)).collect();
    paths.sort();
    paths.dedup();
    commit_in(root, repo, req, paths)
}

fn commit_in(root: &Path, repo: Repository, req: &CommitRequest, paths: Vec<String>) -> AppResult<Option<CommitInfo>> {
    if paths.is_empty() && !req.allow_empty {
        return Ok(None);
    }
    let parent = head_oid(&repo).map(|id| repo.find_commit(id)).transpose().map_err(git_err("Could not read HEAD"))?;
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    // Start from HEAD so foreign staged changes never sneak into our commit.
    if let Some(p) = &parent {
        let tree = p.tree().map_err(git_err("Could not read HEAD"))?;
        index.read_tree(&tree).map_err(git_err("Could not read HEAD"))?;
    }
    let workdir = repo.workdir().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf());
    for p in &paths {
        if workdir.join(p).is_file() {
            settled(|| index.add_path(Path::new(p))).map_err(git_err("Could not stage a file"))?;
        } else {
            let _ = index.remove_path(Path::new(p));
        }
    }
    let tree_id = index.write_tree().map_err(git_err("Could not write the git tree"))?;
    if !req.allow_empty && parent.as_ref().is_some_and(|p| p.tree_id() == tree_id) {
        // Only mode or untracked-noise changes collapsed to the same tree.
        index.write().map_err(git_err("Could not write the git index"))?;
        return Ok(None);
    }
    index.write().map_err(git_err("Could not write the git index"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
    let sig = signature(&repo, &req.author)?;
    let message = trailers::format(&req.title, req.body.as_deref(), &req.trailers);
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    let oid: Oid = repo
        .commit(Some("HEAD"), &sig, &sig, &message, &tree, &parents)
        .map_err(git_err("Could not save the version"))?;
    let time = Utc.timestamp_opt(sig.when().seconds(), 0).single().unwrap_or_default();
    tracing::debug!(commit = %oid, kind = ?req.trailers.kind, files = paths.len(), "committed");
    Ok(Some(CommitInfo {
        id: oid.to_string(),
        title: req.title.clone(),
        trailers: req.trailers.clone(),
        time,
        files: paths,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{author, repo};
    use crate::trailers::Kind;

    #[test]
    fn comparing_survives_files_that_are_being_replaced() {
        let (_t, dir) = repo();
        let stop = std::sync::atomic::AtomicBool::new(false);
        let (long, short) = ("word ".repeat(200_000), "word ".repeat(1_000));
        std::thread::scope(|s| {
            s.spawn(|| {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    for text in [&long, &short] {
                        tw_core::fsutil::write_atomic(&dir.join("main.typ"), text.as_bytes()).unwrap();
                        std::thread::sleep(std::time::Duration::from_millis(3));
                    }
                }
            });
            let repo = open(&dir).unwrap();
            let tree = tree_of(&repo, Some("HEAD")).unwrap();
            let results: Vec<_> = (0..300).map(|_| diff_tree_workdir(&repo, tree.as_ref(), &Scope::All)).collect();
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            let failed: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
            assert!(failed.is_empty(), "{} of {} failed: {:?}", failed.len(), results.len(), failed[0]);
        });
    }

    #[test]
    fn commit_stages_only_changed_paths_in_scope() {
        let (_t, dir) = repo();
        assert!(changed_paths(&dir, &Scope::All).unwrap().is_empty());
        assert!(commit(&dir, &CommitRequest { title: "x".into(), ..Default::default() }).unwrap().is_none());

        std::fs::write(dir.join("main.typ"), "= Hello\n\nSome new words here.\n").unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::write(dir.join("library/papers/a.json"), "{}").unwrap();
        std::fs::write(dir.join("exports/new.pdf"), "pdf").unwrap();
        std::fs::write(dir.join(".thesis/state.json"), "{}").unwrap();
        assert_eq!(changed_paths(&dir, &Scope::All).unwrap(), vec!["library/papers/a.json", "main.typ"]);

        let set = changes(&dir, None, &Scope::Except(vec!["library/".into()])).unwrap();
        assert_eq!(set.paths(), vec!["main.typ"]);
        assert_eq!(set.words, WordDelta { added: 4, removed: 0 });

        let info = commit(
            &dir,
            &CommitRequest {
                title: "Autosave".into(),
                trailers: Trailers { kind: Some(Kind::Autosave), words: Some((4, 0)), ..Default::default() },
                scope: Scope::Except(vec!["library/".into()]),
                author: author(),
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(info.files, vec!["main.typ"]);
        assert_eq!(changed_paths(&dir, &Scope::All).unwrap(), vec!["library/papers/a.json"]);

        // Deletions are committed too.
        std::fs::remove_file(dir.join("chapters/01-introduction.typ")).unwrap();
        let info = commit(&dir, &CommitRequest { title: "Del".into(), author: author(), ..Default::default() })
            .unwrap()
            .unwrap();
        assert_eq!(info.files, vec!["chapters/01-introduction.typ", "library/papers/a.json"]);
        let repo = Repository::open(&dir).unwrap();
        let tree = repo.head().unwrap().peel_to_tree().unwrap();
        assert!(tree.get_path(Path::new("chapters/01-introduction.typ")).is_err());
        assert!(tree.get_path(Path::new("exports/new.pdf")).is_err());
        assert!(changed_paths(&dir, &Scope::All).unwrap().is_empty());
    }

    #[test]
    fn commit_paths_stages_exactly_the_given_paths() {
        let (_t, dir) = repo();
        std::fs::write(dir.join("main.typ"), "= Hello\n\nKnown path.\n").unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::write(dir.join("library/papers/a.json"), "{}").unwrap();
        std::fs::write(dir.join("exports/new.pdf"), "pdf").unwrap();
        let info = commit_paths(
            &dir,
            &CommitRequest {
                title: "Autosave".into(),
                scope: Scope::Except(vec!["library/".into()]),
                author: author(),
                ..Default::default()
            },
            vec!["main.typ".into(), "exports/new.pdf".into()],
        )
        .unwrap()
        .unwrap();
        assert_eq!(info.files, vec!["main.typ"], "ignored + out-of-scope paths are dropped");
        assert_eq!(changed_paths(&dir, &Scope::All).unwrap(), vec!["library/papers/a.json"]);
        assert!(
            commit_paths(&dir, &CommitRequest { title: "x".into(), ..Default::default() }, vec![]).unwrap().is_none()
        );
    }

    #[test]
    fn word_deltas_count_prose_only() {
        let d = word_delta("a.typ", "= Intro\nThe quick fox.", "= Intro\nThe slow brown fox jumps. $x + y$ #figure[]");
        assert_eq!(d, WordDelta { added: 3, removed: 1 });
        assert_eq!(word_delta("a.bib", "a", "b c"), WordDelta::default());
        assert_eq!(word_delta("n.md", "one two", "one"), WordDelta { added: 0, removed: 1 });
    }

    #[test]
    fn changes_against_an_older_commit() {
        let (_t, dir) = repo();
        let first = crate::head_id(&dir).unwrap();
        std::fs::write(dir.join("main.typ"), "= Hello\n\nOne two three.\n").unwrap();
        commit(&dir, &CommitRequest { title: "v2".into(), author: author(), ..Default::default() }).unwrap();
        std::fs::write(dir.join("main.typ"), "= Hello\n\nOne two three four.\n").unwrap();
        let set = changes(&dir, Some(&first), &Scope::All).unwrap();
        assert_eq!(set.words, WordDelta { added: 4, removed: 0 });
        assert_eq!(changed_since(&dir, Some(&first), &Scope::All).unwrap(), vec!["main.typ"]);
        assert_eq!(changes(&dir, None, &Scope::All).unwrap().words, WordDelta { added: 1, removed: 0 });
    }

    #[test]
    fn scope_prefix_matching() {
        assert!(Scope::Prefixes(vec!["library/".into()]).contains("library/x.json"));
        assert!(!Scope::Prefixes(vec!["library".into()]).contains("library2/x"));
        assert!(never_staged("exports/a.pdf") && never_staged(".thesis/x") && !never_staged("exportsx"));
    }
}
