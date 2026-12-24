//! One-time migration of projects created by PR #9 builds (Issue 4 §13). Runs on
//! project open, once: each step is its own `migrate` commit, history is never
//! rewritten, and every step is idempotent.
//!
//! 1. Stop tracking `library/pdf/` (`git rm --cached`), add it to `.gitignore`.
//! 2. Move `[[collections]]` from `thesis.toml` to `library/collections.toml`.
//! 3. Tag every old version commit without a milestone as `milestone/v<version>`.
//! 4. `[vcs] auto_backup` → `backup`; drop `version_on_export`.
//! 5. Move paper notes from `library/papers/<key>.toml [note]` to
//!    `notes/papers/<key>.md` (Issue 4c: paper notes are Notes-area data).

use std::collections::HashSet;
use std::path::Path;

use chrono::Utc;
use git2::{Oid, Repository, TreeWalkMode, TreeWalkResult};
use tw_core::project::{COLLECTIONS_FILE, CollectionsFile, MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, fsutil};

use crate::milestone::{MilestoneInfo, TAG_PREFIX, create_milestone};
use crate::repo::{head_oid, open, signature};
use crate::trailers::{self, Kind, Trailers};
use crate::{Author, git_err};

const PDF_DIR: &str = "library/pdf/";
const GITIGNORE: &str = ".gitignore";

/// What a migration run did (for logging and tests).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrateOutcome {
    /// New commits, oldest first.
    pub commits: Vec<String>,
    /// New `milestone/vN` tags.
    pub tags: Vec<String>,
}

impl MigrateOutcome {
    pub fn changed(&self) -> bool {
        !self.commits.is_empty() || !self.tags.is_empty()
    }
}

/// Migrate the project at `root` (no-op without a repository). The caller serializes
/// this with other git writes.
pub fn migrate(root: &Path, author: &Author) -> AppResult<MigrateOutcome> {
    if !root.join(".git").is_dir() {
        return Ok(MigrateOutcome::default());
    }
    let repo = open(root)?;
    if head_oid(&repo).is_none() {
        return Ok(MigrateOutcome::default());
    }
    let mut out = MigrateOutcome::default();
    if let Some(id) = untrack_pdfs(&repo, root, author)? {
        out.commits.push(id);
    }
    if let Some(id) = move_collections(&repo, root, author)? {
        out.commits.push(id);
    }
    if let Some(id) = move_paper_notes(&repo, root, author)? {
        out.commits.push(id);
    }
    out.tags = tag_old_versions(root, author)?;
    if let Some(id) = migrate_vcs(&repo, root, author)? {
        out.commits.push(id);
    }
    if out.changed() {
        tracing::info!(commits = out.commits.len(), tags = out.tags.len(), "project migrated");
    }
    Ok(out)
}

// ── 1. PDFs ─────────────────────────────────────────────────────────────────

fn untrack_pdfs(repo: &Repository, root: &Path, author: &Author) -> AppResult<Option<String>> {
    let parent = repo
        .find_commit(head_oid(repo).ok_or_else(|| AppError::internal("No commits yet"))?)
        .map_err(git_err("Could not read HEAD"))?;
    let tree = parent.tree().map_err(git_err("Could not read HEAD"))?;
    let mut tracked = Vec::new();
    tree.walk(TreeWalkMode::PreOrder, |dir, entry| {
        if entry.kind() == Some(git2::ObjectType::Blob)
            && let Some(name) = entry.name()
        {
            let path = format!("{dir}{name}");
            if path.starts_with(PDF_DIR) {
                tracked.push(path);
            }
        }
        TreeWalkResult::Ok
    })
    .map_err(git_err("Could not read the version"))?;
    if tracked.is_empty() {
        return Ok(None);
    }
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    index.read_tree(&tree).map_err(git_err("Could not read HEAD"))?;
    for path in &tracked {
        index.remove_path(Path::new(path)).map_err(git_err("Could not stop tracking a PDF"))?;
    }
    if ensure_gitignore(root)? {
        index.add_path(Path::new(GITIGNORE)).map_err(git_err("Could not stage .gitignore"))?;
    }
    let tree_id = index.write_tree().map_err(git_err("Could not write the git tree"))?;
    index.write().map_err(git_err("Could not write the git index"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
    commit(
        repo,
        author,
        &parent,
        &tree,
        &format!("Papers: Stopped backing up PDF files · they stay on this {}", tw_core::words::COMPUTER),
    )
    .map(Some)
}

/// Add the generated `.gitignore` lines an older project is missing.
fn ensure_gitignore(root: &Path) -> AppResult<bool> {
    tw_core::project::ensure_gitignore_lines(root)
}

// ── 2. Collections ──────────────────────────────────────────────────────────

fn move_collections(repo: &Repository, root: &Path, author: &Author) -> AppResult<Option<String>> {
    let manifest_path = root.join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&manifest_path)?;
    let mut doc: toml_edit::DocumentMut =
        text.parse().map_err(|e| AppError::internal("Could not read thesis.toml").with_detail(format!("{e}")))?;
    if doc.get("collections").is_none() {
        return Ok(None);
    }
    let legacy = Manifest::parse(&text)?.collections;
    let collections_path = root.join(COLLECTIONS_FILE);
    let mut file = match std::fs::read_to_string(&collections_path) {
        Ok(t) => CollectionsFile::parse(&t)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => CollectionsFile::default(),
        Err(e) => return Err(e.into()),
    };
    for def in legacy {
        if !file.collections.iter().any(|c| c.id == def.id) {
            file.collections.push(def);
        }
    }
    if let Some(dir) = collections_path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    fsutil::write_atomic(&collections_path, file.to_toml()?.as_bytes())?;
    doc.remove("collections");
    fsutil::write_atomic(&manifest_path, doc.to_string().as_bytes())?;
    commit_paths(
        repo,
        root,
        author,
        &[MANIFEST_FILE, COLLECTIONS_FILE],
        "Papers: Moved collections to library/collections.toml",
    )
    .map(Some)
}

// ── 3. Paper notes ──────────────────────────────────────────────────────────

/// Move every `[note]` table out of `library/papers/<key>.toml` into
/// `notes/papers/<key>.md` (one note file per paper, Issue 4c). Idempotent: a note
/// file that already exists is kept, only the stale table is removed.
fn move_paper_notes(repo: &Repository, root: &Path, author: &Author) -> AppResult<Option<String>> {
    let dir = root.join("library/papers");
    let mut papers: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".toml") && !n.starts_with('.'))
            .collect(),
        Err(_) => return Ok(None),
    };
    papers.sort();
    let now = Utc::now();
    let mut paths: Vec<String> = Vec::new();
    for name in papers {
        let citekey = tw_core::names::stem_to_key(name.trim_end_matches(".toml"));
        let rel = format!("library/papers/{name}");
        let abs = root.join(&rel);
        let text = std::fs::read_to_string(&abs)?;
        let mut doc: toml_edit::DocumentMut =
            text.parse().map_err(|e| AppError::internal("Could not read a paper file").with_detail(format!("{e}")))?;
        let Some(item) = doc.remove("note") else { continue };
        // The old shape (`PaperNote`): headline, relevance, summary, questions, edited.
        let legacy: notes::PaperNote = toml::from_str(&item.to_string())
            .map_err(|e| AppError::internal("Could not read a paper note").with_detail(format!("{e}")))?;
        if !legacy.is_empty() {
            let note_rel = notes::PaperNote::rel_path(&citekey);
            if !root.join(&note_rel).exists() {
                let title = library::PaperFile::parse(&text)
                    .ok()
                    .map(|p| notes::list::short_label(&p.authors, p.year))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| citekey.clone());
                let at = legacy.edited.unwrap_or(now);
                let meta = notes::NoteMeta {
                    id: notes::new_id(),
                    title,
                    kind: notes::NoteKind::Paper,
                    paper: Some(citekey.clone()),
                    page: None,
                    highlight: None,
                    pinned: false,
                    tags: Vec::new(),
                    created: at,
                    updated: at,
                    links: Vec::new(),
                    headline: legacy.headline.clone(),
                    relevance: legacy.relevance,
                    questions: legacy.questions.clone(),
                    extra: toml::Table::new(),
                };
                let body = legacy.summary.clone().unwrap_or_default();
                if let Some(dir) = root.join(&note_rel).parent() {
                    std::fs::create_dir_all(dir)?;
                }
                fsutil::write_atomic(&root.join(&note_rel), notes::NoteFile { meta, body }.to_text().as_bytes())?;
                paths.push(note_rel);
            }
        }
        fsutil::write_atomic(&abs, doc.to_string().as_bytes())?;
        paths.push(rel);
    }
    if paths.is_empty() {
        return Ok(None);
    }
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    commit_paths(repo, root, author, &refs, "Notes: Moved paper notes to notes/papers").map(Some)
}

// ── 4. Old versions become milestones ───────────────────────────────────────

fn tag_old_versions(root: &Path, author: &Author) -> AppResult<Vec<String>> {
    let repo = open(root)?;
    let existing: HashSet<String> = repo
        .tag_names(Some(&format!("{TAG_PREFIX}*")))
        .map_err(git_err("Could not read milestones"))?
        .iter()
        .flatten()
        .map(str::to_string)
        .collect();
    let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
    walk.push_head().map_err(git_err("Could not read the history"))?;
    let mut seen = HashSet::new();
    let mut created = Vec::new();
    for oid in walk.flatten() {
        let Ok(commit) = repo.find_commit(oid) else { continue };
        let msg = trailers::parse(commit.message().unwrap_or_default());
        let Some(version) = msg.trailers.version else { continue };
        if msg.trailers.effective_kind() != Kind::Version {
            continue;
        }
        let tag = format!("{TAG_PREFIX}v{version}");
        if existing.contains(&tag) || !seen.insert(tag.clone()) {
            continue;
        }
        let title = if msg.title.is_empty() { format!("Version {version}") } else { msg.title };
        create_milestone(root, &oid.to_string(), version, &MilestoneInfo { title, ..Default::default() }, author)?;
        created.push(tag);
    }
    Ok(created)
}

// ── 4. [vcs] keys ───────────────────────────────────────────────────────────

fn migrate_vcs(repo: &Repository, root: &Path, author: &Author) -> AppResult<Option<String>> {
    let path = root.join(MANIFEST_FILE);
    let text = std::fs::read_to_string(&path)?;
    let mut doc: toml_edit::DocumentMut =
        text.parse().map_err(|e| AppError::internal("Could not read thesis.toml").with_detail(format!("{e}")))?;
    let Some(vcs) = doc.get_mut("vcs").and_then(toml_edit::Item::as_table_mut) else {
        return Ok(None);
    };
    let had_auto = vcs.contains_key("auto_backup");
    let had_export = vcs.contains_key("version_on_export");
    if !had_auto && !had_export {
        return Ok(None);
    }
    let backup = !matches!(vcs.get("auto_backup").and_then(toml_edit::Item::as_str), Some("off"));
    vcs.insert("backup", toml_edit::value(backup));
    vcs.remove("auto_backup");
    vcs.remove("version_on_export");
    fsutil::write_atomic(&path, doc.to_string().as_bytes())?;
    commit_paths(repo, root, author, &[MANIFEST_FILE], "Writing: Updated backup settings").map(Some)
}

// ── Commit helpers ──────────────────────────────────────────────────────────

fn commit(
    repo: &Repository,
    author: &Author,
    parent: &git2::Commit<'_>,
    tree: &git2::Tree<'_>,
    title: &str,
) -> AppResult<String> {
    let sig = signature(repo, author)?;
    let message = trailers::format(title, None, &Trailers { kind: Some(Kind::Migrate), ..Default::default() });
    let oid: Oid = repo
        .commit(Some("HEAD"), &sig, &sig, &message, tree, &[parent])
        .map_err(git_err("Could not save the migration"))?;
    Ok(oid.to_string())
}

fn commit_paths(repo: &Repository, root: &Path, author: &Author, paths: &[&str], title: &str) -> AppResult<String> {
    let parent = repo
        .find_commit(head_oid(repo).ok_or_else(|| AppError::internal("No commits yet"))?)
        .map_err(git_err("Could not read HEAD"))?;
    let tree = parent.tree().map_err(git_err("Could not read HEAD"))?;
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    index.read_tree(&tree).map_err(git_err("Could not read HEAD"))?;
    for path in paths {
        if root.join(path).is_file() {
            index.add_path(Path::new(path)).map_err(git_err("Could not stage a file"))?;
        } else {
            let _ = index.remove_path(Path::new(path));
        }
    }
    let tree_id = index.write_tree().map_err(git_err("Could not write the git tree"))?;
    index.write().map_err(git_err("Could not write the git index"))?;
    let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
    commit(repo, author, &parent, &tree, title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{author, repo};

    fn tree_has(root: &Path, path: &str) -> bool {
        let repo = open(root).unwrap();
        let head = repo.head().unwrap().peel_to_tree().unwrap();
        head.get_path(Path::new(path)).is_ok()
    }

    fn head_message(root: &Path) -> String {
        let repo = open(root).unwrap();
        repo.head().unwrap().peel_to_commit().unwrap().message().unwrap().to_string()
    }

    /// A PR #9-style project: PDFs tracked, collections in thesis.toml, old `[vcs]`,
    /// a numbered version commit without a milestone tag.
    fn legacy() -> (tempfile::TempDir, std::path::PathBuf) {
        let (tmp, dir) = repo();
        // PR #9 .gitignore had no library/pdf/.
        std::fs::write(dir.join(".gitignore"), "exports/\n.thesis/\n.DS_Store\n").unwrap();
        std::fs::create_dir_all(dir.join("library/pdf")).unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::write(dir.join("library/pdf/abc.pdf"), b"%PDF-1.7").unwrap();
        std::fs::write(
            dir.join("library/papers/abernathy2020selecting.toml"),
            "citekey = \"abernathy2020selecting\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("notes/01JD.md"), "# Note\n").unwrap();
        // PR #9 tracked the PDFs in git; today's NEVER_STAGE refuses that, so add it directly.
        let r = git2::Repository::open(&dir).unwrap();
        let mut index = r.index().unwrap();
        index.add_path(Path::new("library/pdf/abc.pdf")).unwrap();
        index.write().unwrap();
        let tree = r.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = r.head().unwrap().peel_to_commit().unwrap();
        let sig = git2::Signature::now("Lena Hoffmann", "lena@example.org").unwrap();
        r.commit(Some("HEAD"), &sig, &sig, "Track the PDF\n", &tree, &[&parent]).unwrap();
        const MANIFEST: &str = "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"Old\"\nkind = \"masters-thesis\"\ncreated = 2026-10-01T09:12:00Z\n\n\
             [engine]\nkind = \"typst\"\nversion = \"0.15.1\"\nmain = \"main.typ\"\n\n\
             [template]\nid = \"uni-ms-thesis\"\nversion = \"0.1.0+tw.1\"\n\n\
             [vcs]\nauto_backup = \"off\"\nversion_on_export = true\n\n\
             [[collections]]\nid = \"retrieval\"\nname = \"Retrieval\"\ncolor = \"#2F6BEB\"\n";
        std::fs::write(dir.join("thesis.toml"), MANIFEST).unwrap();
        // Commit the PR #9 shape, then a numbered version 2.
        std::fs::write(dir.join("main.typ"), "= Hello\n\nVersion two.\n").unwrap();
        std::fs::write(dir.join("thesis.toml"), format!("{MANIFEST}\n")).unwrap();
        crate::commit::commit(
            &dir,
            &crate::CommitRequest {
                title: "Second version".into(),
                trailers: Trailers { kind: Some(Kind::Version), version: Some(2), ..Default::default() },
                author: author(),
                ..Default::default()
            },
        )
        .unwrap();
        (tmp, dir)
    }

    #[test]
    fn migrates_pr9_project_once_without_losing_anything() {
        let (_t, dir) = legacy();
        let before = crate::history::log(
            &dir,
            &crate::history::LogQuery { start: None, limit: 20, ..Default::default() },
            &|_| None,
        )
        .unwrap()
        .entries;
        let old_history: Vec<String> = before.iter().map(|e| e.id.clone()).collect();

        let out = migrate(&dir, &author()).unwrap();
        assert_eq!(out.commits.len(), 3, "pdfs, collections, vcs — one commit each: {out:?}");
        // `init` already tagged v1 as the first milestone; v2 is the old version commit.
        assert_eq!(out.tags, vec!["milestone/v2"]);

        // Step 1: PDFs untracked, .gitignore fixed, file still on disk.
        assert!(dir.join("library/pdf/abc.pdf").is_file(), "the PDF stays on this Mac");
        assert!(!tree_has(&dir, "library/pdf/abc.pdf"));
        assert!(std::fs::read_to_string(dir.join(".gitignore")).unwrap().contains("library/pdf/"));
        let gi = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
        assert!(gi.contains("*.toml.bak") && gi.contains("*.toml.corrupt"), "recovery copies stay local: {gi}");
        assert!(head_message(&dir).contains("Thesis-Kind: migrate"));

        // Step 2: collections moved, nothing lost.
        assert!(!std::fs::read_to_string(dir.join("thesis.toml")).unwrap().contains("[[collections]]"));
        let cols = CollectionsFile::parse(&std::fs::read_to_string(dir.join(COLLECTIONS_FILE)).unwrap()).unwrap();
        assert_eq!(cols.collections.len(), 1);
        assert_eq!(cols.collections[0].id, "retrieval");
        assert!(tree_has(&dir, COLLECTIONS_FILE));

        // Step 4: backup switch kept, old keys gone.
        let text = std::fs::read_to_string(dir.join("thesis.toml")).unwrap();
        assert!(text.contains("backup = false"), "{text}");
        assert!(!text.contains("auto_backup") && !text.contains("version_on_export"), "{text}");
        let m = Manifest::parse(&text).unwrap();
        assert_eq!(m.id.to_string(), "01JC8ZK6Q3MZ2T5YH0A1B2C3D4");
        assert_eq!(m.title, "Old");

        // Old history still lists every commit; the migration appended, never rewrote.
        let after = crate::history::log(
            &dir,
            &crate::history::LogQuery { start: None, limit: 50, ..Default::default() },
            &|_| None,
        )
        .unwrap()
        .entries;
        for id in &old_history {
            assert!(after.iter().any(|e| &e.id == id), "old commit {id} disappeared");
        }
        assert!(crate::milestones(&dir).unwrap().iter().any(|m| m.tag == "milestone/v2"));

        // Idempotent.
        let head = crate::head_id(&dir).unwrap();
        let again = migrate(&dir, &author()).unwrap();
        assert!(!again.changed(), "{again:?}");
        assert_eq!(crate::head_id(&dir).as_deref(), Some(head.as_str()));
        assert_eq!(crate::milestones(&dir).unwrap().len(), 2);
        // library/pdf/ is never staged afterwards (the file stays on disk).
        let repo = open(&dir).unwrap();
        let index = repo.index().unwrap();
        assert!(index.get_path(Path::new("library/pdf/abc.pdf"), 0).is_none());
    }

    #[test]
    fn fresh_project_is_untouched() {
        let (_t, dir) = repo();
        std::fs::create_dir_all(dir.join("library/pdf")).unwrap();
        std::fs::write(dir.join("library/pdf/x.pdf"), b"%PDF").unwrap();
        let head = crate::head_id(&dir).unwrap();
        let out = migrate(&dir, &author()).unwrap();
        // Nothing to commit; `init` already tagged the first milestone.
        assert!(out.commits.is_empty() && out.tags.is_empty(), "{out:?}");
        assert_eq!(crate::head_id(&dir).as_deref(), Some(head.as_str()));
        let again = migrate(&dir, &author()).unwrap();
        assert!(!again.changed(), "{again:?}");
    }

    #[test]
    fn moves_legacy_paper_notes_into_notes_papers_once() {
        let (_t, dir) = repo();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        let paper = "schema = 1\ncitekey = \"abernathy2020selecting\"\ntitle = \"Retrieval-Grounded Generation\"\n\
                     authors = [{ family = \"Abernathy\" }]\nyear = 2020\nadded = 2026-10-01T09:12:00Z\n\n\
                     [note]\nheadline = \"RAG — what I take from it\"\nrelevance = \"core\"\n\
                     summary = \"Combines a retriever.\"\n\
                     questions = [{ text = \"Does it help?\", done = false }]\n\
                     edited = 2026-11-05T08:00:00Z\n";
        std::fs::write(dir.join("library/papers/abernathy2020selecting.toml"), paper).unwrap();
        crate::commit::commit(
            &dir,
            &crate::CommitRequest { title: "Papers: Added a paper".into(), author: author(), ..Default::default() },
        )
        .unwrap();

        let out = migrate(&dir, &author()).unwrap();
        assert_eq!(out.commits.len(), 1, "{out:?}");
        let note_path = "notes/papers/abernathy2020selecting.md";
        let text = std::fs::read_to_string(dir.join(note_path)).unwrap();
        let parsed = notes::NoteFile::parse(&text).unwrap();
        assert_eq!(parsed.meta.paper.as_deref(), Some("abernathy2020selecting"));
        assert_eq!(parsed.meta.kind, notes::NoteKind::Paper);
        assert_eq!(parsed.meta.title, "Abernathy 2020");
        assert_eq!(parsed.body, "Combines a retriever.");
        assert_eq!(parsed.meta.headline.as_deref(), Some("RAG — what I take from it"));
        assert_eq!(parsed.meta.relevance, library::Relevance::Core);
        assert_eq!(parsed.meta.questions.len(), 1);
        assert!(
            !std::fs::read_to_string(dir.join("library/papers/abernathy2020selecting.toml"))
                .unwrap()
                .contains("[note]")
        );
        assert!(tree_has(&dir, note_path), "the note file is committed");

        // Idempotent.
        let head = crate::head_id(&dir).unwrap();
        let again = migrate(&dir, &author()).unwrap();
        assert!(!again.changed(), "{again:?}");
        assert_eq!(crate::head_id(&dir).as_deref(), Some(head.as_str()));
    }
}
