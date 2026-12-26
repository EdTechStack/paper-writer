//! The LaTeX seminar paper's history (Issue 6b §3): two milestones with real text
//! changes in chapters 2–3 and one verbatim-only change in the appendix, which
//! latexdiff cannot mark ("Changes in Appendix A aren't marked").
//!
//! v1 "First draft" (20 Oct) → v2 "Reviewed chapter 3" (3 Nov). The working tree
//! equals v2, so History's rendered diff (v1 → now) shows the same changes.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use git2::{IndexEntry, IndexTime, Oid, Repository, Signature, Time};
use sha2::{Digest, Sha256};
use tw_core::{AppError, AppResult};

type Files = BTreeMap<String, Vec<u8>>;

/// v1 lacks this chapter-2 sentence (v2 adds it).
const CH2_OLD: (&str, &str) = (
    "The saturation term is the important part: the tenth occurrence of a term adds\nmuch less than the second, which keeps long documents from dominating the\nranking. ",
    "",
);
/// v1 lacks this chapter-3 opening sentence (v2 adds it).
const CH3_OLD: (&str, &str) = ("Hard-negative mining is the main lever on quality. ", "");
/// The verbatim listing differs between v1 and v2; latexdiff only writes comments.
const APPENDIX_OLD: (&str, &str) =
    ("fused = reciprocal_rank_fusion(sparse, dense)", "fused = weighted_sum(sparse, dense)");

fn git_err(context: &'static str) -> impl FnOnce(git2::Error) -> AppError {
    move |e| AppError::internal(context.to_string()).with_detail(e.message().to_string())
}

fn read_tree(root: &Path) -> AppResult<Files> {
    let mut files = Files::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        for e in std::fs::read_dir(root.join(&rel))?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), ".git" | "exports" | ".thesis" | ".DS_Store" | "library" | "notes") {
                continue;
            }
            let r = rel.join(&name);
            if e.file_type()?.is_dir() {
                stack.push(r);
            } else {
                files.insert(r.to_string_lossy().replace('\\', "/"), std::fs::read(e.path())?);
            }
        }
    }
    Ok(files)
}

fn replace(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "seminar fixture changed: {from:?}");
    text.replacen(from, to, 1)
}

fn write_tree(repo: &Repository, files: &Files, cache: &mut HashMap<[u8; 32], Oid>) -> AppResult<Oid> {
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    index.clear().map_err(git_err("Could not clear the git index"))?;
    for (path, bytes) in files {
        let key: [u8; 32] = Sha256::digest(bytes).into();
        let id = match cache.get(&key) {
            Some(id) => *id,
            None => {
                let id = repo.blob(bytes).map_err(git_err("Could not write a git blob"))?;
                cache.insert(key, id);
                id
            }
        };
        let t = IndexTime::new(0, 0);
        index
            .add(&IndexEntry {
                ctime: t,
                mtime: t,
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: bytes.len() as u32,
                id,
                flags: path.len().min(0xfff) as u16,
                flags_extended: 0,
                path: path.as_bytes().to_vec(),
            })
            .map_err(git_err("Could not stage a file"))?;
    }
    index.write_tree().map_err(git_err("Could not write the git tree"))
}

fn sig(at: &str) -> AppResult<Signature<'static>> {
    let at = chrono::DateTime::parse_from_rfc3339(at).map_err(|e| AppError::internal(e.to_string()))?;
    Signature::new("Lena Hoffmann", &crate::history::author_email(), &Time::new(at.timestamp(), 60))
        .map_err(git_err("Invalid commit author"))
}

fn tag(repo: &Repository, oid: Oid, version: u32, at: &str, title: &str) -> AppResult<()> {
    let object = repo.find_object(oid, None).map_err(git_err("Could not read a commit"))?;
    repo.tag(&vcs::milestone::milestone_tag(version), &object, &sig(at)?, title, false)
        .map(|_| ())
        .map_err(git_err("Could not tag a milestone"))
}

/// Build the two-commit history in `root` (the working tree already holds v2).
pub fn build(root: &Path) -> AppResult<()> {
    let v2 = read_tree(root)?;
    let mut v1 = v2.clone();
    for (path, (new, old)) in [
        ("chapters/02-sparse-retrieval.tex", CH2_OLD),
        ("chapters/03-dense-retrieval.tex", CH3_OLD),
        ("chapters/06-appendix.tex", APPENDIX_OLD),
    ] {
        let file = v1.get_mut(path).ok_or_else(|| AppError::internal(format!("seminar fixture lacks {path}")))?;
        let text = String::from_utf8_lossy(file).into_owned();
        *file = replace(&text, new, old).into_bytes();
    }

    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(vcs::DEFAULT_BRANCH).map_err(git_err("Could not create the git repository"))?;
    let repo = Repository::init_opts(root, &opts).map_err(git_err("Could not create the git repository"))?;
    vcs::configure(&repo).map_err(git_err("Could not write git config"))?;
    let mut cache = HashMap::new();
    let mut parent = None;
    let (v1_oid, v2_oid) = {
        let mut commit = |files: &Files, at: &str, message: &str| -> AppResult<Oid> {
            let tree_id = write_tree(&repo, files, &mut cache)?;
            let tree = repo.find_tree(tree_id).map_err(git_err("Could not read the git tree"))?;
            let s = sig(at)?;
            let parents: Vec<git2::Commit> = parent
                .iter()
                .map(|p| repo.find_commit(*p))
                .collect::<Result<_, _>>()
                .map_err(git_err("Could not read a commit"))?;
            let refs: Vec<&git2::Commit> = parents.iter().collect();
            let id = repo.commit(Some("HEAD"), &s, &s, message, &tree, &refs).map_err(git_err("Could not commit"))?;
            parent = Some(id);
            Ok(id)
        };
        let v1 = commit(&v1, "2026-10-20T09:00:00+02:00", "Milestone: First draft\n\nSaved as a milestone.\n")?;
        let v2 = commit(&v2, "2026-11-03T15:00:00+01:00", "Milestone: Reviewed chapter 3\n\nSaved as a milestone.\n")?;
        (v1, v2)
    };
    tag(&repo, v1_oid, 1, "2026-10-20T09:00:00+02:00", "First draft")?;
    tag(&repo, v2_oid, 2, "2026-11-03T15:00:00+01:00", "Reviewed chapter 3")?;
    // The working tree and index are v2: History's "now" has nothing uncommitted.
    let mut index = repo.index().map_err(git_err("Could not open the git index"))?;
    let tree =
        repo.find_commit(v2_oid).map_err(git_err("Could not read v2"))?.tree().map_err(git_err("Could not read v2"))?;
    index.read_tree(&tree).map_err(git_err("Could not reset the git index"))?;
    index.write().map_err(git_err("Could not write the git index"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        for (path, text) in crate::SEMINAR_PAPER_FILES {
            let full = tmp.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        tmp
    }

    #[test]
    fn builds_two_milestones_with_real_changes() {
        let tmp = fixture();
        build(tmp.path()).unwrap();
        assert_eq!(vcs::latest_version(tmp.path()).unwrap().map(|(v, _)| v), Some(2));
        let milestones = vcs::milestones(tmp.path()).unwrap();
        assert_eq!(milestones.iter().filter(|m| m.version.is_some()).count(), 2);
        let repo = Repository::open(tmp.path()).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        assert_eq!(head.parent_count(), 1);
        let v1 = head.parent(0).unwrap();
        let v1_tree = v1.tree().unwrap();
        let blob = v1_tree.get_path(Path::new("chapters/03-dense-retrieval.tex")).unwrap();
        let text = String::from_utf8_lossy(repo.find_blob(blob.id()).unwrap().content()).into_owned();
        assert!(!text.contains("Hard-negative mining"), "v1 predates the opening sentence");
        let working = std::fs::read_to_string(tmp.path().join("chapters/03-dense-retrieval.tex")).unwrap();
        assert!(working.contains("main lever on quality"));
    }

    #[test]
    fn tags_carry_milestone_names() {
        let tmp = fixture();
        build(tmp.path()).unwrap();
        let repo = Repository::open(tmp.path()).unwrap();
        let tag = repo
            .find_reference(&format!("refs/tags/{}", vcs::milestone::milestone_tag(2)))
            .unwrap()
            .peel_to_commit()
            .unwrap();
        assert_eq!(tag.message().unwrap().lines().next(), Some("Milestone: Reviewed chapter 3"));
    }
}
