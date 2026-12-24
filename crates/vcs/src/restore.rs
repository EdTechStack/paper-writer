//! Restore: make the working tree match a commit for the paths in scope (write
//! differing files byte-for-byte, delete files the commit doesn't have). The caller
//! saves "Before restoring vNN" first and commits kind `restore` afterwards.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use git2::{Oid, Repository, Tree};
use tw_core::names::portable_paper_path;
use tw_core::project::MANIFEST_FILE;
use tw_core::{AppError, AppResult};

use crate::area::Area;
use crate::commit::{Scope, diff_tree_workdir};
use crate::history::resolve_in;
use crate::repo::open;
use crate::{git_err, settled};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RestoreOutcome {
    /// Resolved commit id.
    pub commit: String,
    /// Files rewritten from the commit.
    pub written: Vec<String>,
    /// Files removed (not in the commit).
    pub deleted: Vec<String>,
}

impl RestoreOutcome {
    pub fn paths(&self) -> Vec<String> {
        let mut v: Vec<String> = self.written.iter().chain(&self.deleted).cloned().collect();
        v.sort();
        v
    }
}

/// Paths in `scope` where the working tree differs from `rev` (what a restore would touch).
pub fn restore_paths(root: &Path, rev: &str, scope: &Scope) -> AppResult<Vec<String>> {
    let repo = open(root)?;
    let id = resolve_in(&repo, rev)?;
    let commit = repo
        .find_commit(Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
        .map_err(git_err("Version not found"))?;
    let tree = commit.tree().map_err(git_err("Could not read the version"))?;
    diff_tree_workdir(&repo, Some(&tree), scope)
}

/// Check out every path in `scope` from `rev` into the working tree.
pub fn checkout_paths(root: &Path, rev: &str, scope: &Scope) -> AppResult<RestoreOutcome> {
    let repo = open(root)?;
    let id = resolve_in(&repo, rev)?;
    let commit = repo
        .find_commit(Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
        .map_err(git_err("Version not found"))?;
    let tree = commit.tree().map_err(git_err("Could not read the version"))?;
    let workdir = repo.workdir().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf());
    let mut out = RestoreOutcome { commit: id, ..Default::default() };
    for path in diff_tree_workdir(&repo, Some(&tree), scope)? {
        let abs = workdir.join(&path);
        match tree.get_path(Path::new(&path)) {
            Ok(entry) => {
                let blob = repo.find_blob(entry.id()).map_err(git_err("Could not read a file of the version"))?;
                tw_core::fsutil::write_atomic(&abs, blob.content())
                    .map_err(|e| AppError::from(e).with_detail(format!("restore {path}")))?;
                out.written.push(path);
            }
            Err(_) => {
                if abs.is_file() {
                    std::fs::remove_file(&abs).map_err(|e| AppError::from(e).with_detail(format!("restore {path}")))?;
                    remove_empty_parents(&workdir, &abs);
                }
                out.deleted.push(path);
            }
        }
    }
    tracing::info!(commit = %out.commit, written = out.written.len(), deleted = out.deleted.len(), "restored");
    Ok(out)
}

/// Paths of `area` that differ between `rev` and the working tree (what a restore
/// would touch). With `only`, restricted to those project-relative paths.
pub fn area_restore_paths(root: &Path, rev: &str, area: Area, only: Option<&[String]>) -> AppResult<Vec<String>> {
    let repo = open(root)?;
    let tree = tree_of(&repo, rev)?;
    Ok(area_diff(&repo, Some(&tree), area, only)?.into_keys().collect())
}

/// Restore one area from `rev` (Issue 4 §7): write every path of the area that
/// differs, delete files the commit does not have, recreate deleted ones.
///
/// Writing also restores `thesis.toml` key by key (identity and `[vcs]` stay), and
/// only when the whole area is restored. Other areas are never touched.
pub fn checkout_area(root: &Path, rev: &str, area: Area, only: Option<&[String]>) -> AppResult<RestoreOutcome> {
    let repo = open(root)?;
    let tree = tree_of(&repo, rev)?;
    let id = resolve_in(&repo, rev)?;
    let workdir = repo.workdir().map(Path::to_path_buf).unwrap_or_else(|| root.to_path_buf());
    let paths = area_diff(&repo, Some(&tree), area, only)?;
    let mut out = RestoreOutcome { commit: id, ..Default::default() };
    for (path, in_commit) in paths {
        if area == Area::Writing && path == MANIFEST_FILE {
            // Always key by key, also when only thesis.toml is in the scope: identity
            // and `[vcs]` are never rolled back (Issue 4 §1.2).
            restore_manifest(root, &tree, &repo, &mut out)?;
            continue;
        }
        let abs = workdir.join(&path);
        match in_commit.map(|p| tree.get_path(Path::new(&p))) {
            Some(Ok(entry)) => {
                let blob = repo.find_blob(entry.id()).map_err(git_err("Could not read a file of the version"))?;
                tw_core::fsutil::write_atomic(&abs, blob.content())
                    .map_err(|e| AppError::from(e).with_detail(format!("restore {path}")))?;
                out.written.push(path);
            }
            _ => {
                if abs.is_file() {
                    std::fs::remove_file(&abs).map_err(|e| AppError::from(e).with_detail(format!("restore {path}")))?;
                    remove_empty_parents(&workdir, &abs);
                }
                out.deleted.push(path);
            }
        }
    }
    tracing::info!(commit = %out.commit, area = %area.key(), written = out.written.len(), deleted = out.deleted.len(), "restored area");
    Ok(out)
}

fn tree_of<'a>(repo: &'a Repository, rev: &str) -> AppResult<Tree<'a>> {
    let id = resolve_in(repo, rev)?;
    repo.find_commit(Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
        .map_err(git_err("Version not found"))?
        .tree()
        .map_err(git_err("Could not read the version"))
}

/// Paths of `area` that differ, each with its path in the commit (`None` = not there). The two
/// are different for a paper from before [`portable_paper_path`].
fn area_diff(
    repo: &Repository,
    tree: Option<&Tree<'_>>,
    area: Area,
    only: Option<&[String]>,
) -> AppResult<BTreeMap<String, Option<String>>> {
    let only: Option<HashSet<&str>> = only.filter(|p| !p.is_empty()).map(|p| p.iter().map(String::as_str).collect());
    let mut opts = git2::DiffOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    let diff = settled(|| repo.diff_tree_to_workdir(tree, Some(&mut opts)))
        .map_err(git_err("Could not compare with the version"))?;
    let mut out = BTreeMap::new();
    for d in diff.deltas() {
        let Some(path) = d.new_file().path().or_else(|| d.old_file().path()) else { continue };
        let there = path.to_string_lossy().into_owned();
        let today = portable_paper_path(&there);
        if Area::of(&there) != Some(area) || only.as_ref().is_some_and(|set| !set.contains(today.as_str())) {
            continue;
        }
        let in_commit = tree.is_some_and(|t| t.get_path(path).is_ok()).then_some(there);
        let slot = out.entry(today).or_insert(None);
        *slot = slot.take().or(in_commit);
    }
    // A paper that only has another file name today did not change.
    out.retain(|today, there| match (tree, there) {
        (Some(tree), Some(there)) if there != today => {
            let now = repo.workdir().and_then(|dir| std::fs::read(dir.join(today)).ok());
            let then = tree.get_path(Path::new(there)).and_then(|e| repo.find_blob(e.id()));
            !matches!((now, then), (Some(now), Ok(then)) if now == then.content())
        }
        _ => true,
    });
    Ok(out)
}

fn restore_manifest(root: &Path, tree: &Tree<'_>, repo: &Repository, out: &mut RestoreOutcome) -> AppResult<()> {
    let current_path = root.join(MANIFEST_FILE);
    let current = std::fs::read_to_string(&current_path)?;
    let Ok(entry) = tree.get_path(Path::new(MANIFEST_FILE)) else {
        return Ok(());
    };
    let blob = repo.find_blob(entry.id()).map_err(git_err("Could not read thesis.toml of the version"))?;
    let old = String::from_utf8_lossy(blob.content());
    let restored = tw_core::project::Manifest::restore_writing_from(&current, &old)?;
    if restored != current {
        tw_core::fsutil::write_atomic(&current_path, restored.as_bytes())?;
        out.written.push(MANIFEST_FILE.to_string());
    }
    Ok(())
}

fn remove_empty_parents(root: &Path, file: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir {
        if d == root || std::fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitRequest, commit};
    use crate::testutil::{author, repo};

    #[test]
    fn restore_scope_is_byte_exact_and_deletes_new_files() {
        let (_t, dir) = repo();
        let v1 = crate::head_id(&dir).unwrap();
        let original_main = std::fs::read(dir.join("main.typ")).unwrap();
        let original_ch = std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap();
        std::fs::write(dir.join("main.typ"), "= Changed\r\n\u{feff}bytes ✓\n").unwrap();
        std::fs::write(dir.join("chapters/01-introduction.typ"), "= Intro 2\n").unwrap();
        std::fs::write(dir.join("chapters/02-new.typ"), "= New\n").unwrap();
        commit(&dir, &CommitRequest { title: "v2".into(), author: author(), ..Default::default() }).unwrap();
        let v2_main = std::fs::read(dir.join("main.typ")).unwrap();

        // Only chapters/ is restored.
        let scope = Scope::Prefixes(vec!["chapters/".into()]);
        assert_eq!(
            restore_paths(&dir, &v1, &scope).unwrap(),
            vec!["chapters/01-introduction.typ", "chapters/02-new.typ"]
        );
        let out = checkout_paths(&dir, &v1, &scope).unwrap();
        assert_eq!(out.written, vec!["chapters/01-introduction.typ"]);
        assert_eq!(out.deleted, vec!["chapters/02-new.typ"]);
        assert_eq!(std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap(), original_ch);
        assert!(!dir.join("chapters/02-new.typ").exists());
        assert_eq!(std::fs::read(dir.join("main.typ")).unwrap(), v2_main, "out of scope: untouched");

        // Full restore, then back to HEAD byte-for-byte.
        checkout_paths(&dir, &v1, &Scope::All).unwrap();
        assert_eq!(std::fs::read(dir.join("main.typ")).unwrap(), original_main);
        checkout_paths(&dir, "HEAD", &Scope::All).unwrap();
        assert_eq!(std::fs::read(dir.join("main.typ")).unwrap(), v2_main);
        assert!(dir.join("chapters/02-new.typ").exists());
        assert!(dir.join("exports/thesis.pdf").exists(), "ignored files are never touched");
    }

    #[test]
    fn restoring_only_the_manifest_still_restores_key_by_key() {
        let (_t, dir) = repo();
        let v1 = "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"V1\"\nkind = \"masters-thesis\"\ncreated = 2026-10-01T09:12:00Z\n\n[engine]\nkind = \"typst\"\nversion = \"0.15.1\"\nmain = \"main.typ\"\n\n[template]\nid = \"uni-ms-thesis\"\nversion = \"0.1.0+tw.1\"\n\n[vcs]\nbackup = false\n\n[outline]\nchapters = [{ file = \"chapters/01-introduction.typ\", title = \"Intro v1\" }]\n";
        std::fs::write(dir.join(MANIFEST_FILE), v1).unwrap();
        commit(&dir, &CommitRequest { title: "manifest v1".into(), author: author(), ..Default::default() }).unwrap();
        let target = crate::head_id(&dir).unwrap();
        let main = std::fs::read(dir.join("main.typ")).unwrap();
        std::fs::write(dir.join(MANIFEST_FILE), v1.replace("V1", "V2").replace("backup = false", "backup = true"))
            .unwrap();
        commit(&dir, &CommitRequest { title: "manifest v2".into(), author: author(), ..Default::default() }).unwrap();

        // Only thesis.toml in scope: the writing keys come back, identity/[vcs] do not.
        let out = checkout_area(&dir, &target, Area::Writing, Some(&[MANIFEST_FILE.into()])).unwrap();
        assert_eq!(out.written, vec![MANIFEST_FILE]);
        let m = std::fs::read_to_string(dir.join(MANIFEST_FILE)).unwrap();
        assert!(m.contains("title = \"V1\""), "{m}");
        assert!(m.contains("title = \"Intro v1\""), "{m}");
        assert!(m.contains("01JC8ZK6Q3MZ2T5YH0A1B2C3D4"), "{m}");
        assert!(m.contains("backup = true"), "backup settings are never rolled back: {m}");
        assert_eq!(std::fs::read(dir.join("main.typ")).unwrap(), main, "other writing files stay untouched");
    }

    /// Versions from before Windows support hold `knuth:1984.toml`; today the file has a name
    /// every system can store.
    #[cfg(not(windows))]
    #[test]
    fn restores_a_paper_whose_file_had_another_name() {
        let (_t, dir) = repo();
        let papers = dir.join("library/papers");
        std::fs::create_dir_all(&papers).unwrap();
        std::fs::write(papers.join("knuth:1984.toml"), "old").unwrap();
        std::fs::write(papers.join("lamport:1994.toml"), "same").unwrap();
        let save = |title: &str| {
            commit(&dir, &CommitRequest { title: title.into(), author: author(), ..Default::default() }).unwrap();
            crate::head_id(&dir).unwrap()
        };
        let v1 = save("v1");
        let knuth = "library/papers/knuth%3A1984.toml";
        tw_core::fsutil::rename(papers.join("knuth:1984.toml"), dir.join(knuth)).unwrap();
        tw_core::fsutil::rename(papers.join("lamport:1994.toml"), papers.join("lamport%3A1994.toml")).unwrap();
        std::fs::write(dir.join(knuth), "new").unwrap();
        save("v2");

        assert_eq!(area_restore_paths(&dir, &v1, Area::Papers, None).unwrap(), [knuth]);
        let out = checkout_area(&dir, &v1, Area::Papers, Some(&[knuth.into()])).unwrap();
        assert_eq!((out.written, out.deleted), (vec![knuth.to_string()], vec![]));
        assert_eq!(std::fs::read_to_string(dir.join(knuth)).unwrap(), "old");
        std::fs::remove_file(dir.join(knuth)).unwrap();
        checkout_area(&dir, &v1, Area::Papers, None).unwrap();
        let mut names: Vec<_> =
            std::fs::read_dir(&papers).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["knuth%3A1984.toml", "lamport%3A1994.toml"]);
    }

    #[test]
    fn restore_one_area_never_touches_the_others() {
        let (_t, dir) = repo();
        // v2 has notes, papers and a full manifest.
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::write(dir.join("notes/a.md"), "# A v2\n").unwrap();
        std::fs::write(dir.join("notes/b.md"), "# B v2\n").unwrap();
        std::fs::write(
            dir.join("library/papers/abernathy2020selecting.toml"),
            "citekey = \"abernathy2020selecting\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("library/collections.toml"), "[[collections]]\nid = \"r\"\nname = \"R\"\n").unwrap();
        std::fs::write(dir.join("refs.bib"), "@article{abernathy2020selecting}\n").unwrap();
        std::fs::write(
            dir.join("thesis.toml"),
            "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"V2\"\nkind = \"masters-thesis\"\ncreated = 2026-10-01T09:12:00Z\n\n[engine]\nkind = \"typst\"\nversion = \"0.15.1\"\nmain = \"main.typ\"\n\n[template]\nid = \"uni-ms-thesis\"\nversion = \"0.1.0+tw.1\"\n\n[vcs]\nbackup = true\n\n[outline]\nchapters = [{ file = \"chapters/01-introduction.typ\", title = \"Intro v2\" }]\n",
        )
        .unwrap();
        commit(&dir, &CommitRequest { title: "v2".into(), author: author(), ..Default::default() }).unwrap();
        let v2 = crate::head_id(&dir).unwrap();
        let writing_v2 = std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap();
        let note_b_v2 = std::fs::read(dir.join("notes/b.md")).unwrap();
        let paper_v2 = std::fs::read(dir.join("library/papers/abernathy2020selecting.toml")).unwrap();
        let cols_v2 = std::fs::read(dir.join("library/collections.toml")).unwrap();

        // v3 changes every area.
        std::fs::write(dir.join("chapters/01-introduction.typ"), "= Intro v3\n").unwrap();
        std::fs::write(dir.join("notes/a.md"), "# A v3\n").unwrap();
        std::fs::write(dir.join("notes/b.md"), "# B v3\n").unwrap();
        std::fs::write(
            dir.join("library/papers/abernathy2020selecting.toml"),
            "citekey = \"abernathy2020selecting\"\nvenue = \"x\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("thesis.toml"),
            std::fs::read_to_string(dir.join("thesis.toml")).unwrap().replace("V2", "V3"),
        )
        .unwrap();
        commit(&dir, &CommitRequest { title: "v3".into(), author: author(), ..Default::default() }).unwrap();
        let v3 = crate::head_id(&dir).unwrap();
        let writing_v3 = std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap();
        let notes_v3 = (std::fs::read(dir.join("notes/a.md")).unwrap(), std::fs::read(dir.join("notes/b.md")).unwrap());
        let paper_v3 = std::fs::read(dir.join("library/papers/abernathy2020selecting.toml")).unwrap();
        let manifest_v3 = std::fs::read(dir.join("thesis.toml")).unwrap();

        // Writing: one chapter only leaves the thesis.toml and the other areas alone.
        let out = checkout_area(&dir, &v2, Area::Writing, Some(&["chapters/01-introduction.typ".into()])).unwrap();
        assert_eq!(out.written, vec!["chapters/01-introduction.typ"]);
        assert_eq!(std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap(), writing_v2);
        assert_eq!(std::fs::read(dir.join("notes/b.md")).unwrap(), notes_v3.1);
        assert_eq!(std::fs::read(dir.join("thesis.toml")).unwrap(), manifest_v3);

        // Whole Writing: paths + thesis keys; notes and library byte-identical.
        checkout_area(&dir, &v2, Area::Writing, None).unwrap();
        let m = std::fs::read_to_string(dir.join("thesis.toml")).unwrap();
        assert!(m.contains("title = \"V2\""), "{m}");
        assert!(m.contains("backup = true"), "{m}");
        assert_eq!(std::fs::read(dir.join("notes/a.md")).unwrap(), notes_v3.0);
        assert_eq!(std::fs::read(dir.join("notes/b.md")).unwrap(), notes_v3.1);
        assert_eq!(std::fs::read(dir.join("library/papers/abernathy2020selecting.toml")).unwrap(), paper_v3);

        // Undo: Writing back byte-for-byte, other areas still untouched.
        checkout_area(&dir, &v3, Area::Writing, None).unwrap();
        assert_eq!(std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap(), writing_v3);
        assert_eq!(std::fs::read(dir.join("thesis.toml")).unwrap(), manifest_v3);

        // Notes, one note: only that file.
        std::fs::remove_file(dir.join("notes/b.md")).unwrap();
        commit(&dir, &CommitRequest { title: "rm b".into(), author: author(), ..Default::default() }).unwrap();
        let out = checkout_area(&dir, &v2, Area::Notes, Some(&["notes/b.md".into()])).unwrap();
        assert_eq!(out.written, vec!["notes/b.md"]);
        assert_eq!(std::fs::read(dir.join("notes/b.md")).unwrap(), note_b_v2, "deleted note comes back");
        assert_eq!(std::fs::read(dir.join("notes/a.md")).unwrap(), notes_v3.0);
        assert_eq!(std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap(), writing_v3);

        // Papers, all: paper files and collections; writing/notes stay.
        checkout_area(&dir, &v2, Area::Papers, None).unwrap();
        assert_eq!(std::fs::read(dir.join("library/papers/abernathy2020selecting.toml")).unwrap(), paper_v2);
        assert_eq!(std::fs::read(dir.join("library/collections.toml")).unwrap(), cols_v2);
        assert_eq!(std::fs::read(dir.join("notes/a.md")).unwrap(), notes_v3.0);
        assert_eq!(std::fs::read(dir.join("chapters/01-introduction.typ")).unwrap(), writing_v3);
        assert_eq!(std::fs::read(dir.join("refs.bib")).unwrap(), b"@article{abernathy2020selecting}\n");
    }
}
