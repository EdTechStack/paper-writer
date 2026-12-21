//! Multi-device sync (Issue 4 §4.2): after a fetch, bring GitHub's `main` into the
//! local one without ever writing conflict markers.
//!
//! - Remote ahead, nothing new here → fast-forward (+ the changed paths to reload).
//! - Diverged → three-way merge per file ([`merge3`], paragraphs). Clean → merge commit
//!   "Synced with GitHub" (`Thesis-Kind: autosave`).
//! - Conflicts → `.thesis/sync.json` ([`ConflictState`]); HEAD stays on the local commit
//!   (no `MERGE_HEAD`). The user picks mine / theirs / both per file ([`resolve`]); once
//!   every file has a choice the merge commit is made.
//!
//! Callers commit (autosave) the working tree first: [`integrate`] refuses to run on a
//! dirty tree so no unsaved text can be overwritten.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeZone, Utc};
use git2::{Commit, Index, IndexEntry, Oid, Repository, build::CheckoutBuilder};
use serde::{Deserialize, Serialize};
use tw_core::{AppError, AppResult, fsutil};

pub mod merge3;
pub mod structural;

pub use merge3::Choice;

use crate::commit::changed_paths;
use crate::remote::TRACKING_REF;
use crate::repo::{head_oid, open, signature};
use crate::trailers::{self, Kind, Trailers};
use crate::{Author, DEFAULT_BRANCH, Scope, git_err};

pub const STATE_FILE: &str = ".thesis/sync.json";
pub const MERGE_TITLE: &str = "Synced with GitHub";
/// GitHub warns at 50 MB and rejects files over 100 MB.
pub const LARGE_FILE_LIMIT: u64 = 50 * 1024 * 1024;
const LARGE_HEADER: &str = "# Too large to back up to GitHub (Paper Writer)";
/// Same section written before the rename; still read.
const LEGACY_LARGE_HEADER: &str = "# Too large to back up to GitHub (Thesis Writer)";
/// Text files above this are treated like binaries (whole-file choice).
const MAX_TEXT: usize = 4 << 20;

/// One conflicted file, as recorded at conflict time (blob ids; `None` = absent on that side).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictEntry {
    pub path: String,
    pub base: Option<String>,
    pub ours: Option<String>,
    pub theirs: Option<String>,
    /// Conflicting paragraphs (1 for binary / delete conflicts / structural TOML).
    pub hunks: u32,
    /// Same field of the same item changed on both Macs (paper TOML, note frontmatter).
    #[serde(default)]
    pub structured: bool,
}

/// `.thesis/sync.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictState {
    /// GitHub's commit being merged.
    pub theirs: String,
    /// Local HEAD when the conflict was found.
    pub ours: String,
    pub files: Vec<ConflictEntry>,
    /// Choices made so far, by path.
    #[serde(default)]
    pub choices: BTreeMap<String, Choice>,
    pub ours_time: DateTime<Utc>,
    pub theirs_time: DateTime<Utc>,
}

impl ConflictState {
    /// Files still waiting for a choice.
    pub fn open_files(&self) -> Vec<&ConflictEntry> {
        self.files.iter().filter(|f| !self.choices.contains_key(&f.path)).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Integrate {
    /// No `origin/main` known (never fetched, or GitHub's repository is empty).
    NoRemote,
    /// Same commit, or only local commits (push next).
    UpToDate,
    FastForward {
        changed: Vec<String>,
    },
    Merged {
        commit: String,
        changed: Vec<String>,
    },
    Conflicts(ConflictState),
}

fn state_path(root: &Path) -> PathBuf {
    root.join(STATE_FILE)
}

pub fn load_state(root: &Path) -> Option<ConflictState> {
    serde_json::from_slice(&std::fs::read(state_path(root)).ok()?).ok()
}

fn save_state(root: &Path, s: &ConflictState) -> AppResult<()> {
    let path = state_path(root);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let bytes = serde_json::to_vec_pretty(s).map_err(|e| AppError::internal(e.to_string()))?;
    fsutil::write_atomic(&path, &bytes)?;
    Ok(())
}

fn clear_state(root: &Path) {
    let _ = std::fs::remove_file(state_path(root));
}

fn time_of(c: &Commit<'_>) -> DateTime<Utc> {
    Utc.timestamp_opt(c.time().seconds(), 0).single().unwrap_or_default()
}

/// Paths that differ between two trees.
fn diff_paths(repo: &Repository, old: Option<&git2::Tree<'_>>, new: &git2::Tree<'_>) -> AppResult<Vec<String>> {
    let diff = repo.diff_tree_to_tree(old, Some(new), None).map_err(git_err("Could not compare versions"))?;
    let mut out: Vec<String> = diff
        .deltas()
        .filter_map(|d| d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().into_owned()))
        .collect();
    out.sort();
    out.dedup();
    Ok(out)
}

fn text_of(repo: &Repository, id: Option<Oid>) -> Option<Option<String>> {
    // Some(None) = absent; None = binary/too large (not mergeable as text).
    match id {
        None => Some(None),
        Some(id) => {
            let blob = repo.find_blob(id).ok()?;
            if blob.is_binary() || blob.size() > MAX_TEXT {
                return None;
            }
            String::from_utf8(blob.content().to_vec()).ok().map(Some)
        }
    }
}

fn entry_path(e: &IndexEntry) -> String {
    String::from_utf8_lossy(&e.path).into_owned()
}

/// `IndexEntry` isn't `Clone`.
fn copy_entry(e: &IndexEntry) -> IndexEntry {
    IndexEntry {
        ctime: e.ctime,
        mtime: e.mtime,
        dev: e.dev,
        ino: e.ino,
        mode: e.mode,
        uid: e.uid,
        gid: e.gid,
        file_size: e.file_size,
        id: e.id,
        flags: e.flags,
        flags_extended: e.flags_extended,
        path: e.path.clone(),
    }
}

fn stage0(e: &IndexEntry, id: Oid, size: u32) -> IndexEntry {
    let mut e = copy_entry(e);
    e.id = id;
    e.file_size = size;
    e.flags &= !0x3000; // stage bits
    e
}

/// Outcome of settling one conflicted path.
struct Settled {
    /// Conflicting hunks still open (0 = settled).
    hunks: u32,
    /// A semantic TOML conflict; the sheet shows the whole file.
    structured: bool,
}

/// Settle one conflicted path in the in-memory merge index. `choice == None` → only a
/// clean text merge is accepted. Returns the number of conflicting hunks (0 = settled).
fn settle(
    repo: &Repository,
    index: &mut Index,
    path: &str,
    entries: (Option<IndexEntry>, Option<IndexEntry>, Option<IndexEntry>),
    choice: Option<Choice>,
) -> AppResult<Settled> {
    let (anc, ours, theirs) = entries;
    let texts = (
        text_of(repo, anc.as_ref().map(|e| e.id)),
        text_of(repo, ours.as_ref().map(|e| e.id)),
        text_of(repo, theirs.as_ref().map(|e| e.id)),
    );
    let template = ours.as_ref().or(theirs.as_ref()).or(anc.as_ref()).map(copy_entry).expect("conflict has an entry");
    let write = |index: &mut Index, bytes: &[u8]| -> AppResult<()> {
        let id = repo.blob(bytes).map_err(git_err("Could not store a merged file"))?;
        index.conflict_remove(Path::new(path)).map_err(git_err("Could not update the merge"))?;
        index.add(&stage0(&template, id, bytes.len() as u32)).map_err(git_err("Could not update the merge"))
    };
    // Data files merge by structure first: highlights/questions by id, fields one by one.
    let mut structured_conflict = false;
    if structural::structured_path(path)
        && let (Some(b), Some(Some(o)), Some(Some(t))) = &texts
    {
        match structural::merge(path, b.as_deref(), o, t) {
            structural::Structured::Clean(text) => {
                write(index, text.as_bytes())?;
                return Ok(Settled { hunks: 0, structured: false });
            }
            structural::Structured::Conflict => structured_conflict = true,
            structural::Structured::Unsupported => {}
        }
    }
    // Text merge when both sides exist as text.
    let merged: Option<(String, u32)> = if structured_conflict {
        None
    } else {
        match &texts {
            (Some(b), Some(Some(o)), Some(Some(t))) => {
                let base = b.clone().unwrap_or_default();
                let regions = merge3::merge3(&base, o, t);
                let hunks = regions.iter().filter(|r| r.is_conflict()).count() as u32;
                match (hunks, choice) {
                    (0, _) => Some((merge3::resolve(path, &regions, Choice::Mine), 0)),
                    (_, Some(c)) => Some((merge3::resolve(path, &regions, c), 0)),
                    (n, None) => Some((String::new(), n)),
                }
            }
            _ => None,
        }
    };
    if let Some((text, hunks)) = merged {
        if hunks > 0 {
            return Ok(Settled { hunks, structured: false });
        }
        write(index, text.as_bytes())?;
        return Ok(Settled { hunks: 0, structured: false });
    }
    // Binary, deleted on one side, or a structural conflict: whole-file choice.
    let Some(choice) = choice else {
        return Ok(Settled { hunks: 1, structured: structured_conflict });
    };
    // "Keep both" cannot split a data file; keep this Mac's version (no stray copy).
    let choice = if structured_conflict && choice == Choice::Both { Choice::Mine } else { choice };
    let pick = |e: &Option<IndexEntry>| e.as_ref().map(|e| e.id);
    let keep = match choice {
        Choice::Mine => pick(&ours),
        Choice::Theirs => pick(&theirs),
        Choice::Both => pick(&ours).or(pick(&theirs)),
    };
    index.conflict_remove(Path::new(path)).map_err(git_err("Could not update the merge"))?;
    if let Some(id) = keep {
        let size = repo.find_blob(id).map(|b| b.size() as u32).unwrap_or(0);
        index.add(&stage0(&template, id, size)).map_err(git_err("Could not update the merge"))?;
    }
    if choice == Choice::Both
        && let (Some(o), Some(t)) = (pick(&ours), pick(&theirs))
        && o != t
    {
        // Both binaries: theirs is kept next to mine.
        let copy = other_copy_path(path);
        let size = repo.find_blob(t).map(|b| b.size() as u32).unwrap_or(0);
        let mut e = stage0(&template, t, size);
        e.path = copy.into_bytes();
        e.flags = (e.flags & !0x0fff) | (e.path.len().min(0x0fff) as u16);
        index.add(&e).map_err(git_err("Could not update the merge"))?;
    }
    Ok(Settled { hunks: 0, structured: false })
}

/// `figures/plot.png` → `figures/plot (other device).png`.
pub fn other_copy_path(path: &str) -> String {
    let (dir, file) = path.rsplit_once('/').map(|(d, f)| (format!("{d}/"), f)).unwrap_or_default();
    let file = if file.is_empty() { path } else { file };
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{dir}{stem} (other device).{ext}"),
        _ => format!("{dir}{file} (other device)"),
    }
}

/// Bring `origin/main` (from the last fetch) into `main`. See the module docs.
pub fn integrate(root: &Path, author: &Author) -> AppResult<Integrate> {
    let repo = open(root)?;
    let Ok(theirs_id) = repo.refname_to_id(TRACKING_REF) else {
        clear_state(root);
        return Ok(Integrate::NoRemote);
    };
    let theirs = repo.find_commit(theirs_id).map_err(git_err("Could not read GitHub's version"))?;
    let Some(head_id) = head_oid(&repo) else {
        // Empty local repository: take GitHub's history as is.
        repo.reference(&format!("refs/heads/{DEFAULT_BRANCH}"), theirs_id, true, "sync: initial")
            .map_err(git_err("Could not update the project"))?;
        repo.set_head(&format!("refs/heads/{DEFAULT_BRANCH}")).map_err(git_err("Could not update the project"))?;
        repo.checkout_head(Some(CheckoutBuilder::new().force())).map_err(git_err("Could not update the files"))?;
        let tree = theirs.tree().map_err(git_err("Could not read GitHub's version"))?;
        return Ok(Integrate::FastForward { changed: diff_paths(&repo, None, &tree)? });
    };
    if head_id == theirs_id || repo.graph_descendant_of(head_id, theirs_id).unwrap_or(false) {
        clear_state(root);
        return Ok(Integrate::UpToDate);
    }
    let dirty = changed_paths(root, &Scope::All)?;
    if !dirty.is_empty() {
        return Err(AppError::conflict("Save your changes before syncing").with_detail(dirty.join(", ")));
    }
    let head = repo.find_commit(head_id).map_err(git_err("Could not read HEAD"))?;
    let head_tree = head.tree().map_err(git_err("Could not read HEAD"))?;

    if repo.graph_descendant_of(theirs_id, head_id).unwrap_or(false) {
        let tree = theirs.tree().map_err(git_err("Could not read GitHub's version"))?;
        let changed = diff_paths(&repo, Some(&head_tree), &tree)?;
        repo.reference(&format!("refs/heads/{DEFAULT_BRANCH}"), theirs_id, true, "sync: fast-forward")
            .map_err(git_err("Could not update the project"))?;
        repo.checkout_head(Some(CheckoutBuilder::new().force())).map_err(git_err("Could not update the files"))?;
        clear_state(root);
        tracing::info!(path = %root.display(), files = changed.len(), "sync: fast-forward");
        return Ok(Integrate::FastForward { changed });
    }

    // Diverged: three-way merge.
    let previous = load_state(root);
    let choices = previous.as_ref().map(|s| s.choices.clone()).unwrap_or_default();
    let mut index = repo.merge_commits(&head, &theirs, None).map_err(git_err("Could not merge GitHub's changes"))?;
    let conflicts: Vec<(Option<IndexEntry>, Option<IndexEntry>, Option<IndexEntry>)> = index
        .conflicts()
        .map_err(git_err("Could not merge GitHub's changes"))?
        .flatten()
        .map(|c| (c.ancestor, c.our, c.their))
        .collect();
    let mut open_files = Vec::new();
    for (anc, ours, theirs_e) in conflicts {
        let path = [&ours, &theirs_e, &anc].iter().find_map(|e| e.as_ref().map(entry_path)).unwrap_or_default();
        let ids = (
            anc.as_ref().map(|e| e.id.to_string()),
            ours.as_ref().map(|e| e.id.to_string()),
            theirs_e.as_ref().map(|e| e.id.to_string()),
        );
        let settled = settle(&repo, &mut index, &path, (anc, ours, theirs_e), choices.get(&path).copied())?;
        if settled.hunks > 0 {
            open_files.push(ConflictEntry {
                path,
                base: ids.0,
                ours: ids.1,
                theirs: ids.2,
                hunks: settled.hunks,
                structured: settled.structured,
            });
        }
    }
    if !open_files.is_empty() {
        let mut files = open_files;
        // Files already chosen stay listed (resolved) so the sheet can show progress.
        if let Some(prev) = &previous {
            for f in &prev.files {
                if choices.contains_key(&f.path) && !files.iter().any(|x| x.path == f.path) {
                    files.push(f.clone());
                }
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let state = ConflictState {
            theirs: theirs_id.to_string(),
            ours: head_id.to_string(),
            files,
            choices,
            ours_time: time_of(&head),
            theirs_time: time_of(&theirs),
        };
        save_state(root, &state)?;
        tracing::info!(path = %root.display(), files = state.open_files().len(), "sync: conflicts");
        return Ok(Integrate::Conflicts(state));
    }

    let tree_id = index.write_tree_to(&repo).map_err(git_err("Could not write the merge"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not write the merge"))?;
    let sig = signature(&repo, author)?;
    let message = trailers::format(MERGE_TITLE, None, &Trailers { kind: Some(Kind::Autosave), ..Default::default() });
    let oid = repo
        .commit(Some("HEAD"), &sig, &sig, &message, &tree, &[&head, &theirs])
        .map_err(git_err("Could not save the merge"))?;
    let changed = diff_paths(&repo, Some(&head_tree), &tree)?;
    repo.checkout_head(Some(CheckoutBuilder::new().force())).map_err(git_err("Could not update the files"))?;
    clear_state(root);
    tracing::info!(path = %root.display(), commit = %oid, files = changed.len(), "sync: merged");
    Ok(Integrate::Merged { commit: oid.to_string(), changed })
}

/// Record a choice for one conflicted file and try to finish the merge.
pub fn resolve(root: &Path, path: &str, choice: Choice, author: &Author) -> AppResult<Integrate> {
    let mut state = load_state(root).ok_or_else(|| AppError::not_found("There's no sync conflict to resolve"))?;
    if !state.files.iter().any(|f| f.path == path) {
        return Err(AppError::not_found("This file has no sync conflict"));
    }
    state.choices.insert(path.to_string(), choice);
    save_state(root, &state)?;
    integrate(root, author)
}

/// One conflicting region of a file, for the review sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// 1-based first line in this Mac's file.
    pub line: u32,
    pub base: String,
    pub ours: String,
    pub theirs: String,
}

/// The conflicting regions of `path`. Uses the base/ours/theirs blobs recorded in
/// `.thesis/sync.json` (so a seeded or moved HEAD still shows the recorded conflict),
/// falling back to HEAD + GitHub's commit when a blob is missing.
pub fn conflict_hunks(root: &Path, path: &str) -> AppResult<Vec<Hunk>> {
    let state = load_state(root).ok_or_else(|| AppError::not_found("There's no sync conflict"))?;
    let repo = open(root)?;
    let blob_text = |id: Option<&String>| -> Option<String> {
        let blob = repo.find_blob(Oid::from_str(id?).ok()?).ok()?;
        (!blob.is_binary()).then(|| String::from_utf8_lossy(blob.content()).into_owned())
    };
    let entry = state.files.iter().find(|f| f.path == path);
    if entry.is_some_and(|e| e.structured) {
        // A structural TOML conflict: show the file as one hunk, never fake line hunks.
        let at = |id: Option<&String>| -> String {
            let Some(id) = id.and_then(|s| Oid::from_str(s).ok()) else { return String::new() };
            repo.find_blob(id).map(|b| String::from_utf8_lossy(b.content()).into_owned()).unwrap_or_default()
        };
        let Some(e) = entry else { return Ok(vec![]) };
        return Ok(vec![Hunk {
            line: 1,
            base: at(e.base.as_ref()),
            ours: at(e.ours.as_ref()),
            theirs: at(e.theirs.as_ref()),
        }]);
    }
    let recorded = entry.and_then(|e| {
        let ours = blob_text(e.ours.as_ref())?;
        let theirs = blob_text(e.theirs.as_ref())?;
        Some((e.base.as_ref().and_then(|id| blob_text(Some(id))).unwrap_or_default(), ours, theirs))
    });
    let (base, ours, theirs) = match recorded {
        Some(v) => (Some(v.0), Some(v.1), Some(v.2)),
        None => {
            let ours_id = head_oid(&repo).ok_or_else(|| AppError::not_found("No commits yet"))?;
            let theirs_id = Oid::from_str(&state.theirs).map_err(|_| AppError::internal("Corrupt sync state"))?;
            let base_id = repo.merge_base(ours_id, theirs_id).ok();
            let at = |id: Option<Oid>| -> Option<String> {
                let tree = repo.find_commit(id?).ok()?.tree().ok()?;
                let entry = tree.get_path(Path::new(path)).ok()?;
                let blob = repo.find_blob(entry.id()).ok()?;
                (!blob.is_binary()).then(|| String::from_utf8_lossy(blob.content()).into_owned())
            };
            (at(base_id), at(Some(ours_id)), at(Some(theirs_id)))
        }
    };
    if ours.is_none() || theirs.is_none() {
        // Deleted on one side or binary: one whole-file hunk.
        return Ok(vec![Hunk {
            line: 1,
            base: base.unwrap_or_default(),
            ours: ours.unwrap_or_default(),
            theirs: theirs.unwrap_or_default(),
        }]);
    }
    let (ours, theirs) = (ours.unwrap(), theirs.unwrap());
    let regions = merge3::merge3(base.as_deref().unwrap_or_default(), &ours, &theirs);
    let mut line = 1u32;
    let mut out = Vec::new();
    for r in regions {
        if r.is_conflict() {
            out.push(Hunk { line, base: r.base.clone(), ours: r.ours.clone(), theirs: r.theirs.clone() });
        }
        line += r.ours.matches('\n').count() as u32;
    }
    Ok(out)
}

/// Exclude working-tree files over `limit` bytes that aren't committed yet: append them
/// to `.gitignore` (under a Paper Writer header). Returns every file listed under that
/// header that still exists, with its size (inline notice).
pub fn exclude_large_files(root: &Path, limit: u64) -> AppResult<Vec<(String, u64)>> {
    let repo = open(root)?;
    let head_tree = head_oid(&repo).and_then(|id| repo.find_commit(id).ok()).and_then(|c| c.tree().ok());
    let mut new_large = Vec::new();
    for p in changed_paths(root, &Scope::All)? {
        let size = std::fs::metadata(root.join(&p)).map(|m| m.len()).unwrap_or(0);
        let committed = head_tree.as_ref().is_some_and(|t| t.get_path(Path::new(&p)).is_ok());
        if size > limit && !committed {
            new_large.push(p);
        }
    }
    let gi = root.join(".gitignore");
    let mut text = std::fs::read_to_string(&gi).unwrap_or_default();
    if !new_large.is_empty() {
        if !text.contains(LARGE_HEADER) && !text.contains(LEGACY_LARGE_HEADER) {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(LARGE_HEADER);
            text.push('\n');
        }
        for p in &new_large {
            text.push_str(&format!("/{p}\n"));
        }
        fsutil::write_atomic(&gi, text.as_bytes())?;
        tracing::info!(files = ?new_large, "excluded large files from the backup");
    }
    let mut out = Vec::new();
    if let Some((_, section)) = text.split_once(LARGE_HEADER).or_else(|| text.split_once(LEGACY_LARGE_HEADER)) {
        for line in section.lines().map(str::trim).filter(|l| l.starts_with('/')) {
            let p = &line[1..];
            if let Ok(m) = std::fs::metadata(root.join(p)) {
                out.push((p.to_string(), m.len()));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::{fetch, push, set_remote};
    use crate::testutil::{author, bare_repo, project};
    use crate::{CommitRequest, init};

    const CH3: &str = "chapters/03-retrieval.typ";
    const CH1: &str = "chapters/01-introduction.typ";
    const PARA: &str =
        "While Lattice-Sequence commits to one passage for\nthe whole output, Tessera decides what to do.\n";

    struct Two {
        _tmp: tempfile::TempDir,
        a: PathBuf,
        b: PathBuf,
    }

    fn save(root: &Path, title: &str) {
        let req = CommitRequest {
            title: title.into(),
            trailers: Trailers { kind: Some(Kind::Autosave), ..Default::default() },
            author: author(),
            ..Default::default()
        };
        crate::commit(root, &req).unwrap().expect("something to commit");
    }

    /// Two clones ("two Macs") of one project through a local bare remote.
    fn two_macs() -> Two {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("mac-a");
        let b = tmp.path().join("mac-b");
        let bare = tmp.path().join("remote.git");
        project(&a);
        std::fs::write(a.join(CH3), format!("= Retrieval\n\nIntro paragraph.\n\n{PARA}\nClosing.\n")).unwrap();
        init(&a, &author()).unwrap();
        bare_repo(&bare);
        let url = format!("file://{}", bare.display());
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();
        crate::clone::clone(&url, &b, None, |_| {}).unwrap();
        Two { _tmp: tmp, a, b }
    }

    #[test]
    fn fast_forward_brings_the_other_macs_changes() {
        let t = two_macs();
        std::fs::write(t.a.join(CH1), "= Intro\n\nWritten on Mac A.\n").unwrap();
        save(&t.a, "a");
        push(&t.a, None).unwrap();
        fetch(&t.b, None).unwrap();
        match integrate(&t.b, &author()).unwrap() {
            Integrate::FastForward { changed } => assert_eq!(changed, vec![CH1.to_string()]),
            other => panic!("expected fast-forward, got {other:?}"),
        }
        assert!(std::fs::read_to_string(t.b.join(CH1)).unwrap().contains("Mac A"));
        assert_eq!(integrate(&t.b, &author()).unwrap(), Integrate::UpToDate);
    }

    #[test]
    fn different_chapters_merge_cleanly_with_a_sync_commit() {
        let t = two_macs();
        std::fs::write(t.a.join(CH1), "= Intro\n\nWritten on Mac A.\n").unwrap();
        save(&t.a, "a");
        push(&t.a, None).unwrap();
        let ch3 = std::fs::read_to_string(t.b.join(CH3)).unwrap().replace("Closing.", "Closing, from Mac B.");
        std::fs::write(t.b.join(CH3), ch3).unwrap();
        save(&t.b, "b");
        // Mac B's push is rejected: GitHub has newer changes.
        let e = push(&t.b, None).unwrap_err();
        assert_eq!(e.kind, tw_core::ErrorKind::Conflict);
        fetch(&t.b, None).unwrap();
        let Integrate::Merged { changed, .. } = integrate(&t.b, &author()).unwrap() else { panic!("expected merge") };
        assert_eq!(changed, vec![CH1.to_string()]);
        let repo = Repository::open(&t.b).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        assert_eq!(head.parent_count(), 2);
        let msg = trailers::parse(head.message().unwrap());
        assert_eq!(msg.title, MERGE_TITLE);
        assert_eq!(msg.trailers.kind, Some(Kind::Autosave));
        assert!(std::fs::read_to_string(t.b.join(CH1)).unwrap().contains("Mac A"));
        assert!(std::fs::read_to_string(t.b.join(CH3)).unwrap().contains("from Mac B"));
        push(&t.b, None).unwrap();
        // Mac A fast-forwards to the merge.
        fetch(&t.a, None).unwrap();
        assert!(matches!(integrate(&t.a, &author()).unwrap(), Integrate::FastForward { .. }));
        assert!(std::fs::read_to_string(t.a.join(CH3)).unwrap().contains("from Mac B"));
    }

    fn conflicting() -> Two {
        let t = two_macs();
        let edit = |root: &Path, words: &str| {
            let text = std::fs::read_to_string(root.join(CH3)).unwrap().replace("decides what to do", words);
            std::fs::write(root.join(CH3), text).unwrap();
        };
        edit(&t.a, "retrieves on demand, segment by segment");
        save(&t.a, "a");
        push(&t.a, None).unwrap();
        edit(&t.b, "decides per segment whether to retrieve at all");
        save(&t.b, "b");
        fetch(&t.b, None).unwrap();
        t
    }

    const PAPER: &str = "library/papers/abernathy2020selecting.toml";
    const PAPER_BASE: &str = r#"schema = 1
citekey = "abernathy2020selecting"
title = "Retrieval-Grounded Generation"

[[highlights]]
id = "h1"
page = 1
text = "One"
note = ""

[[highlights]]
id = "h2"
page = 2
text = "Two"
"#;

    fn two_macs_with_paper() -> Two {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("mac-a");
        let b = tmp.path().join("mac-b");
        let bare = tmp.path().join("remote.git");
        project(&a);
        std::fs::create_dir_all(a.join("library/papers")).unwrap();
        std::fs::write(a.join(PAPER), PAPER_BASE).unwrap();
        init(&a, &author()).unwrap();
        bare_repo(&bare);
        let url = format!("file://{}", bare.display());
        set_remote(&a, &url).unwrap();
        push(&a, None).unwrap();
        crate::clone::clone(&url, &b, None, |_| {}).unwrap();
        Two { _tmp: tmp, a, b }
    }

    #[test]
    fn writing_on_one_mac_and_annotating_on_the_other_merge_cleanly() {
        let t = two_macs_with_paper();
        std::fs::write(t.a.join(CH3), format!("= Retrieval\n\nIntro.\n\n{PARA}\nClosing on A.\n")).unwrap();
        save(&t.a, "writing");
        push(&t.a, None).unwrap();
        let theirs = format!("{PAPER_BASE}\n[[highlights]]\nid = \"h5\"\npage = 5\ntext = \"Annotated\"\n");
        std::fs::write(t.b.join(PAPER), &theirs).unwrap();
        save(&t.b, "papers");
        fetch(&t.b, None).unwrap();
        let Integrate::Merged { .. } = integrate(&t.b, &author()).unwrap() else { panic!("expected merge") };
        assert!(std::fs::read_to_string(t.b.join(CH3)).unwrap().contains("Closing on A."));
        assert!(std::fs::read_to_string(t.b.join(PAPER)).unwrap().contains("id = \"h5\""));
    }

    #[test]
    fn highlights_added_on_both_macs_merge_by_id() {
        let t = two_macs_with_paper();
        let ours = format!("{PAPER_BASE}\n[[highlights]]\nid = \"h3\"\npage = 3\ntext = \"Mine\"\n");
        let theirs = format!("{PAPER_BASE}\n[[highlights]]\nid = \"h4\"\npage = 4\ntext = \"Theirs\"\n");
        std::fs::write(t.a.join(PAPER), &ours).unwrap();
        save(&t.a, "a");
        push(&t.a, None).unwrap();
        std::fs::write(t.b.join(PAPER), &theirs).unwrap();
        save(&t.b, "b");
        fetch(&t.b, None).unwrap();
        let Integrate::Merged { .. } = integrate(&t.b, &author()).unwrap() else { panic!("expected merge") };
        let text = std::fs::read_to_string(t.b.join(PAPER)).unwrap();
        for id in ["h1", "h2", "h3", "h4"] {
            assert!(text.contains(&format!("id = \"{id}\"")), "{id} missing from {text}");
        }
        assert!(!text.contains("<<<<<<<"));
    }

    #[test]
    fn same_highlight_field_on_both_macs_is_a_structured_conflict() {
        let t = two_macs_with_paper();
        std::fs::write(
            t.a.join(PAPER),
            PAPER_BASE.replace("id = \"h1\"\npage = 1\ntext = \"One\"", "id = \"h1\"\npage = 1\ntext = \"Mine\""),
        )
        .unwrap();
        save(&t.a, "a");
        push(&t.a, None).unwrap();
        std::fs::write(
            t.b.join(PAPER),
            PAPER_BASE.replace("id = \"h1\"\npage = 1\ntext = \"One\"", "id = \"h1\"\npage = 1\ntext = \"Theirs\""),
        )
        .unwrap();
        save(&t.b, "b");
        fetch(&t.b, None).unwrap();
        let Integrate::Conflicts(state) = integrate(&t.b, &author()).unwrap() else { panic!("expected conflict") };
        assert_eq!(state.files.len(), 1);
        assert!(state.files[0].structured);
        let hunks = conflict_hunks(&t.b, PAPER).unwrap();
        assert_eq!(hunks.len(), 1);
        assert!(hunks[0].ours.contains("Theirs") && hunks[0].theirs.contains("Mine"), "{hunks:?}");
        // "Keep both" keeps this Mac's paper; a second .toml would be a broken paper.
        let Integrate::Merged { .. } = resolve(&t.b, PAPER, Choice::Both, &author()).unwrap() else { panic!() };
        assert!(std::fs::read_to_string(t.b.join(PAPER)).unwrap().contains("text = \"Theirs\""));
        assert!(!t.b.join("library/papers/abernathy2020selecting (other device).toml").exists());
    }

    #[test]
    fn same_paragraph_is_a_conflict_without_markers_then_keep_mine() {
        let t = conflicting();
        let mine_before = std::fs::read_to_string(t.b.join(CH3)).unwrap();
        let head_before = crate::head_id(&t.b);
        let Integrate::Conflicts(state) = integrate(&t.b, &author()).unwrap() else { panic!("expected conflict") };
        assert_eq!(state.open_files().len(), 1);
        assert_eq!(state.files[0].path, CH3);
        assert_eq!(state.files[0].hunks, 1);
        // Nothing changed on disk, HEAD stays, no MERGE_HEAD, state file written.
        assert_eq!(std::fs::read_to_string(t.b.join(CH3)).unwrap(), mine_before);
        assert_eq!(crate::head_id(&t.b), head_before);
        assert!(!t.b.join(".git/MERGE_HEAD").exists());
        assert!(t.b.join(STATE_FILE).is_file());
        assert_eq!(load_state(&t.b), Some(state));

        let hunks = conflict_hunks(&t.b, CH3).unwrap();
        assert_eq!(hunks.len(), 1);
        assert!(hunks[0].ours.contains("per segment whether"));
        assert!(hunks[0].theirs.contains("segment by segment"));
        assert_eq!(hunks[0].line, 5);

        let Integrate::Merged { .. } = resolve(&t.b, CH3, Choice::Mine, &author()).unwrap() else { panic!() };
        assert_eq!(std::fs::read_to_string(t.b.join(CH3)).unwrap(), mine_before);
        assert!(load_state(&t.b).is_none());
        let repo = Repository::open(&t.b).unwrap();
        assert_eq!(repo.head().unwrap().peel_to_commit().unwrap().parent_count(), 2);
        push(&t.b, None).unwrap();
    }

    #[test]
    fn keep_theirs_and_keep_both() {
        let t = conflicting();
        assert!(matches!(integrate(&t.b, &author()).unwrap(), Integrate::Conflicts(_)));
        resolve(&t.b, CH3, Choice::Theirs, &author()).unwrap();
        let text = std::fs::read_to_string(t.b.join(CH3)).unwrap();
        assert!(text.contains("segment by segment") && !text.contains("whether to retrieve"));

        let t = conflicting();
        assert!(matches!(integrate(&t.b, &author()).unwrap(), Integrate::Conflicts(_)));
        resolve(&t.b, CH3, Choice::Both, &author()).unwrap();
        let text = std::fs::read_to_string(t.b.join(CH3)).unwrap();
        assert!(text.contains("whether to retrieve at all"));
        assert!(text.contains("// the whole output, Tessera retrieves on demand, segment by segment."));
        assert!(!text.contains("<<<<<<<"));
    }

    #[test]
    fn integrate_refuses_a_dirty_tree() {
        let t = conflicting();
        std::fs::write(t.b.join(CH1), "unsaved").unwrap();
        assert_eq!(integrate(&t.b, &author()).unwrap_err().kind, tw_core::ErrorKind::Conflict);
    }

    #[test]
    fn large_files_are_excluded_via_gitignore() {
        let (_tmp, dir) = crate::testutil::repo();
        std::fs::write(dir.join("figures-big.bin"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join("small.typ"), "x").unwrap();
        let out = exclude_large_files(&dir, 1024).unwrap();
        assert_eq!(out, vec![("figures-big.bin".to_string(), 2048)]);
        let gi = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gi.contains(LARGE_HEADER) && gi.contains("/figures-big.bin"));
        assert_eq!(changed_paths(&dir, &Scope::All).unwrap(), vec![".gitignore".to_string(), "small.typ".into()]);
        // Idempotent.
        assert_eq!(exclude_large_files(&dir, 1024).unwrap().len(), 1);
        assert_eq!(std::fs::read_to_string(dir.join(".gitignore")).unwrap(), gi);
    }

    #[test]
    fn legacy_large_file_header_is_read() {
        let (_tmp, dir) = crate::testutil::repo();
        std::fs::write(dir.join("figures-big.bin"), vec![0u8; 2048]).unwrap();
        std::fs::write(dir.join(".gitignore"), format!("{LEGACY_LARGE_HEADER}\n/figures-big.bin\n")).unwrap();
        let out = exclude_large_files(&dir, 4096).unwrap();
        assert_eq!(out, vec![("figures-big.bin".to_string(), 2048)]);
    }

    #[test]
    fn other_copy_names() {
        assert_eq!(other_copy_path("figures/plot.png"), "figures/plot (other device).png");
        assert_eq!(other_copy_path("data"), "data (other device)");
    }
}
