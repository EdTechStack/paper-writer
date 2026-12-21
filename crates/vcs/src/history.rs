//! History listing: revwalk paging (newest first) with per-commit changed files and
//! word stats, version numbering from `Thesis-Version` trailers, file contents at a rev.
//!
//! Per-commit data is immutable, so callers cache [`LogEntry`]s by commit id
//! (`app.db` `history`) and pass the cache to [`log`].

use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use git2::{Commit, Repository, Sort};
use tw_core::{AppError, AppResult};

use crate::Area;
use crate::commit::{WordDelta, never_staged, word_delta};
use crate::git_err;
use crate::repo::{head_oid, open};
use crate::trailers::{self, Kind, Trailers};

/// One commit as History shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub id: String,
    pub parents: Vec<String>,
    pub title: String,
    pub body: String,
    pub trailers: Trailers,
    pub kind: Kind,
    pub time: DateTime<Utc>,
    pub author: String,
    /// Paths changed against the first parent (all paths for the root commit).
    pub files: Vec<String>,
    /// From `Thesis-Words`, else computed from the changed `.typ`/`.md` files.
    pub words: WordDelta,
}

impl LogEntry {
    /// Areas this commit touches. `Thesis-Area` wins (one area); legacy mixed-area
    /// commits fall back to the path map and appear in every area they touch.
    pub fn areas(&self) -> Vec<Area> {
        if let Some(a) = self.trailers.area {
            return vec![a];
        }
        let mut out = Vec::new();
        for a in Area::ALL {
            if self.files.iter().any(|f| Area::of(f) == Some(a)) {
                out.push(a);
            }
        }
        out
    }

    pub fn in_area(&self, area: Area) -> bool {
        self.areas().contains(&area)
    }
}

/// Which area's timeline is being listed (Issue 4 §3.3).
#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    /// Start at this commit (inclusive; the previous page's `next`). `None` = HEAD.
    pub start: Option<String>,
    pub limit: usize,
    /// The history tab. `None` = every area (internal use).
    pub area: Option<Area>,
}

#[derive(Debug, Clone, Default)]
pub struct LogPage {
    pub entries: Vec<LogEntry>,
    /// First commit of the next page; `None` = end of history.
    pub next: Option<String>,
    /// Entries computed now (not from the cache): callers store them.
    pub computed: Vec<LogEntry>,
}

/// Commit time in UTC.
pub(crate) fn commit_time(c: &Commit<'_>) -> DateTime<Utc> {
    Utc.timestamp_opt(c.time().seconds(), 0).single().unwrap_or_default()
}

/// Compute a [`LogEntry`] (diff against the first parent).
pub fn entry(repo: &Repository, c: &Commit<'_>) -> AppResult<LogEntry> {
    let msg = trailers::parse(c.message().unwrap_or_default());
    let tree = c.tree().map_err(git_err("Could not read a version"))?;
    let parent_tree = c.parent(0).ok().and_then(|p| p.tree().ok());
    let diff = repo
        .diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), None)
        .map_err(git_err("Could not compare versions"))?;
    let mut files: Vec<String> = diff
        .deltas()
        .filter_map(|d| d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().into_owned()))
        .filter(|p| !never_staged(p))
        .collect();
    files.sort();
    files.dedup();
    let words = match msg.trailers.words {
        Some((added, removed)) => WordDelta { added, removed },
        None => {
            let mut w = WordDelta::default();
            for f in files.iter().filter(|f| f.ends_with(".typ") || f.ends_with(".md")) {
                let old = blob(repo, parent_tree.as_ref(), f).unwrap_or_default();
                let new = blob(repo, Some(&tree), f).unwrap_or_default();
                w.add(word_delta(f, &old, &new));
            }
            w
        }
    };
    Ok(LogEntry {
        id: c.id().to_string(),
        parents: c.parent_ids().map(|p| p.to_string()).collect(),
        title: msg.title,
        body: msg.body,
        kind: msg.trailers.effective_kind(),
        trailers: msg.trailers,
        time: commit_time(c),
        author: c.author().name().unwrap_or_default().to_string(),
        files,
        words,
    })
}

fn blob(repo: &Repository, tree: Option<&git2::Tree<'_>>, path: &str) -> Option<String> {
    let e = tree?.get_path(Path::new(path)).ok()?;
    let b = repo.find_blob(e.id()).ok()?;
    Some(String::from_utf8_lossy(b.content()).into_owned())
}

/// A page of history, newest first. `cached(id)` returns a stored entry.
pub fn log(root: &Path, q: &LogQuery, cached: &dyn Fn(&str) -> Option<LogEntry>) -> AppResult<LogPage> {
    let repo = open(root)?;
    let milestone_ids = milestone_commit_ids(&repo);
    let start = match &q.start {
        Some(s) => git2::Oid::from_str(s).map_err(|_| AppError::invalid("Invalid history cursor"))?,
        None => match head_oid(&repo) {
            Some(h) => h,
            None => return Ok(LogPage::default()),
        },
    };
    let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME).map_err(git_err("Could not read the history"))?;
    walk.push(start).map_err(git_err("Could not read the history"))?;
    let limit = q.limit.max(1);
    let mut page = LogPage::default();
    for oid in walk {
        let oid = oid.map_err(git_err("Could not read the history"))?;
        if page.entries.len() == limit {
            page.next = Some(oid.to_string());
            break;
        }
        let id = oid.to_string();
        let e = match cached(&id) {
            Some(e) => e,
            None => {
                let c = repo.find_commit(oid).map_err(git_err("Could not read a version"))?;
                let e = entry(&repo, &c)?;
                page.computed.push(e.clone());
                e
            }
        };
        // Progress-only points are never listed. A milestone appears in every area
        // (it captures the whole project); other commits only in the areas they touch.
        let relevant = if e.kind.is_hidden() {
            false
        } else {
            match q.area {
                None => true,
                Some(area) => {
                    milestone_ids.contains(&e.id)
                        || e.kind.is_milestone()
                        || e.trailers.area == Some(area)
                        || e.in_area(area)
                }
            }
        };
        if relevant {
            page.entries.push(e);
        }
    }
    Ok(page)
}

/// Commit ids that carry a `milestone/vN` tag.
fn milestone_commit_ids(repo: &Repository) -> HashSet<String> {
    let mut out = HashSet::new();
    let Ok(names) = repo.tag_names(Some("milestone/*")) else { return out };
    for name in names.iter().flatten() {
        if let Ok(r) = repo.find_reference(&format!("refs/tags/{name}"))
            && let Ok(c) = r.peel_to_commit()
        {
            out.insert(c.id().to_string());
        }
    }
    out
}

/// Highest `Thesis-Version` reachable from HEAD (`None` = no versions / no repo).
pub fn max_version(root: &Path) -> AppResult<Option<u32>> {
    Ok(latest_version(root)?.map(|(v, _)| v))
}

/// The highest milestone number reachable from HEAD and its commit id.
/// Milestones come from `milestone/vN` tags (and legacy numbered versions).
pub fn latest_version(root: &Path) -> AppResult<Option<(u32, String)>> {
    let repo = open(root)?;
    let numbers = milestone_numbers(&repo);
    let Some(head) = head_oid(&repo) else { return Ok(None) };
    let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME).map_err(git_err("Could not read the history"))?;
    walk.push(head).map_err(git_err("Could not read the history"))?;
    let mut best: Option<(u32, String)> = None;
    for oid in walk.flatten() {
        let id = oid.to_string();
        let Some(&n) = numbers.get(&id) else { continue };
        if best.as_ref().is_none_or(|(b, _)| n > *b) {
            best = Some((n, id));
        }
    }
    Ok(best)
}

/// Next version number: max existing + 1 (1 if none).
pub fn next_version(root: &Path) -> AppResult<u32> {
    Ok(max_version(root)?.unwrap_or(0) + 1)
}

/// A label for every commit of one area, derived from the history order (Issue 4
/// §3.3): a milestone is `v21`; each later point in that area is `v21.1`, `v21.2`, …
/// Milestones appear in every area, other commits only in the areas they touch.
/// Only commit messages and tags are parsed (no diffs).
pub fn labels(root: &Path, area: Area) -> AppResult<HashMap<String, String>> {
    let repo = open(root)?;
    Ok(labels_in(&repo).remove(&area).unwrap_or_default())
}

/// Labels of every area (one walk).
fn labels_in(repo: &Repository) -> HashMap<Area, HashMap<String, String>> {
    let mut out: HashMap<Area, HashMap<String, String>> = HashMap::new();
    let Some(head) = head_oid(repo) else { return out };
    let Ok(mut walk) = repo.revwalk() else { return out };
    if walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME).is_err() || walk.push(head).is_err() {
        return out;
    }
    let milestones = milestone_numbers(repo);
    // Newest first from the walk; number oldest → newest.
    let mut newest_first: Vec<String> = walk.flatten().map(|o| o.to_string()).collect();
    newest_first.reverse();
    let mut version = [None; 3];
    let mut sub = [0u32; 3];
    for id in newest_first {
        let Ok(oid) = git2::Oid::from_str(&id) else { continue };
        let Ok(c) = repo.find_commit(oid) else { continue };
        let m = trailers::parse(c.message().unwrap_or_default());
        if let Some(n) = milestones.get(&id).copied() {
            for a in Area::ALL {
                let i = a.index();
                version[i] = Some(n);
                sub[i] = 0;
                out.entry(a).or_default().insert(id.clone(), format!("v{n}"));
            }
            continue;
        }
        let areas: Vec<Area> = match m.trailers.area {
            Some(a) => vec![a],
            None => {
                let files = if m.trailers.files.is_empty() {
                    entry(repo, &c).map(|e| e.files).unwrap_or_default()
                } else {
                    m.trailers.files.clone()
                };
                Area::ALL.into_iter().filter(|a| files.iter().any(|f| Area::of(f) == Some(*a))).collect()
            }
        };
        for a in areas {
            let i = a.index();
            if let Some(v) = version[i] {
                sub[i] += 1;
                out.entry(a).or_default().insert(id.clone(), format!("v{v}.{}", sub[i]));
            }
        }
    }
    out
}

/// Commit id → milestone number, from `milestone/vN` tags and legacy
/// `Thesis-Kind: version` commits (untagged pre-migration projects).
pub(crate) fn milestone_numbers(repo: &Repository) -> HashMap<String, u32> {
    let mut out = HashMap::new();
    if let Ok(names) = repo.tag_names(Some("milestone/*")) {
        for name in names.iter().flatten() {
            let Some(n) = name.strip_prefix("milestone/v").and_then(|n| n.parse::<u32>().ok()) else { continue };
            if let Ok(r) = repo.find_reference(&format!("refs/tags/{name}"))
                && let Ok(c) = r.peel_to_commit()
            {
                out.entry(c.id().to_string()).and_modify(|v: &mut u32| *v = (*v).max(n)).or_insert(n);
            }
        }
    }
    if let Some(head) = head_oid(repo)
        && let Ok(mut walk) = repo.revwalk()
    {
        let _ = walk.push(head);
        for oid in walk.flatten() {
            let Ok(c) = repo.find_commit(oid) else { continue };
            let m = trailers::parse(c.message().unwrap_or_default());
            if m.trailers.effective_kind() == Kind::Version
                && let Some(n) = m.trailers.version
            {
                out.entry(oid.to_string()).and_modify(|v| *v = (*v).max(n)).or_insert(n);
            }
        }
    }
    out
}

/// The label of one commit in one area's history order (`None` before v1 / not found).
pub fn label_of(root: &Path, area: Area, id: &str) -> AppResult<Option<String>> {
    Ok(labels(root, area)?.get(id).cloned())
}

/// The newest label of an area ("v24.3").
pub fn latest_label(root: &Path, area: Area) -> AppResult<Option<String>> {
    let labels = labels(root, area)?;
    let repo = open(root)?;
    let Some(head) = head_oid(&repo) else { return Ok(None) };
    let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
    walk.push(head).map_err(git_err("Could not read the history"))?;
    Ok(walk.flatten().find_map(|oid| labels.get(&oid.to_string()).cloned()))
}

/// Resolve `v23`, a full/short commit id or a tag to a commit id.
pub fn resolve(root: &Path, rev: &str) -> AppResult<String> {
    let repo = open(root)?;
    resolve_in(&repo, rev)
}

/// Resolve a label in one area (`v23.2`), else any area / commit / tag.
pub fn resolve_area(root: &Path, area: Area, rev: &str) -> AppResult<String> {
    let repo = open(root)?;
    if let Some(rest) = rev.trim().strip_prefix('v')
        && rest.contains('.')
        && rest.split('.').all(|p| p.parse::<u32>().is_ok())
        && let Some((id, _)) = labels_in(&repo).remove(&area).unwrap_or_default().into_iter().find(|(_, l)| l == rev)
    {
        return Ok(id);
    }
    resolve_in(&repo, rev)
}

pub(crate) fn resolve_in(repo: &Repository, rev: &str) -> AppResult<String> {
    let rev = rev.trim();
    if let Some(n) = rev.strip_prefix('v').and_then(|n| n.parse::<u32>().ok()) {
        if let Ok(r) = repo.find_reference(&format!("refs/tags/milestone/v{n}"))
            && let Ok(c) = r.peel_to_commit()
        {
            return Ok(c.id().to_string());
        }
        let head = head_oid(repo).ok_or_else(|| AppError::not_found("No history yet"))?;
        let mut walk = repo.revwalk().map_err(git_err("Could not read the history"))?;
        walk.push(head).map_err(git_err("Could not read the history"))?;
        for oid in walk.flatten() {
            if let Ok(c) = repo.find_commit(oid)
                && trailers::parse(c.message().unwrap_or_default()).trailers.effective_kind() == Kind::Version
                && trailers::parse(c.message().unwrap_or_default()).trailers.version == Some(n)
            {
                return Ok(oid.to_string());
            }
        }
        return Err(AppError::not_found(format!("Milestone {rev} not found")));
    }
    // Sub-version labels (`v23.2`) are derived from the history order (any area).
    if let Some(rest) = rev.strip_prefix('v')
        && rest.contains('.')
        && rest.split('.').all(|p| p.parse::<u32>().is_ok())
    {
        return labels_in(repo)
            .into_values()
            .flat_map(|m| m.into_iter())
            .find(|(_, label)| label == rev)
            .map(|(id, _)| id)
            .ok_or_else(|| AppError::not_found(format!("Version {rev} not found")));
    }
    repo.revparse_single(rev)
        .and_then(|o| o.peel_to_commit())
        .map(|c| c.id().to_string())
        .map_err(|_| AppError::not_found(format!("Version {rev} not found")))
}

/// Text of `path` at `rev` (`None` = not in that version / not UTF-8).
pub fn file_at(root: &Path, rev: &str, path: &str) -> AppResult<Option<String>> {
    let repo = open(root)?;
    let id = resolve_in(&repo, rev)?;
    let c = repo
        .find_commit(git2::Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
        .map_err(git_err("Invalid commit"))?;
    let tree = c.tree().map_err(git_err("Could not read a version"))?;
    let Ok(e) = tree.get_path(Path::new(path)) else { return Ok(None) };
    let b = repo.find_blob(e.id()).map_err(git_err("Could not read a file"))?;
    Ok(std::str::from_utf8(b.content()).ok().map(str::to_string))
}

/// Files that differ between two revs (tree to tree), with word deltas.
pub fn compare(root: &Path, base: &str, target: &str) -> AppResult<crate::ChangeSet> {
    use crate::commit::{ChangeStatus, FileChange};
    let repo = open(root)?;
    let tree_of = |rev: &str| -> AppResult<git2::Tree<'_>> {
        let id = resolve_in(&repo, rev)?;
        let c = repo
            .find_commit(git2::Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
            .map_err(git_err("Invalid commit"))?;
        c.tree().map_err(git_err("Could not read a version"))
    };
    let (a, b) = (tree_of(base)?, tree_of(target)?);
    let diff = repo.diff_tree_to_tree(Some(&a), Some(&b), None).map_err(git_err("Could not compare versions"))?;
    let mut set = crate::ChangeSet::default();
    for d in diff.deltas() {
        let Some(path) = d.new_file().path().or_else(|| d.old_file().path()).map(|p| p.to_string_lossy().into_owned())
        else {
            continue;
        };
        if never_staged(&path) {
            continue;
        }
        let status = match d.status() {
            git2::Delta::Added | git2::Delta::Untracked => ChangeStatus::Added,
            git2::Delta::Deleted => ChangeStatus::Deleted,
            _ => ChangeStatus::Modified,
        };
        let words = word_delta(
            &path,
            &blob(&repo, Some(&a), &path).unwrap_or_default(),
            &blob(&repo, Some(&b), &path).unwrap_or_default(),
        );
        set.words.add(words);
        set.files.push(FileChange { path, status, words });
    }
    Ok(set)
}

/// One commit's entry by id/rev.
pub fn entry_of(root: &Path, rev: &str) -> AppResult<LogEntry> {
    let repo = open(root)?;
    let id = resolve_in(&repo, rev)?;
    let c = repo
        .find_commit(git2::Oid::from_str(&id).map_err(git_err("Invalid commit"))?)
        .map_err(git_err("Invalid commit"))?;
    entry(&repo, &c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitRequest, commit};
    use crate::testutil::{author, repo};

    fn version(dir: &Path, n: u32, file: &str, text: &str) -> String {
        std::fs::write(dir.join(file), text).unwrap();
        commit(
            dir,
            &CommitRequest {
                title: format!("Version {n}"),
                trailers: Trailers { kind: Some(Kind::Version), version: Some(n), ..Default::default() },
                author: author(),
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap()
        .id
    }

    fn autosave(dir: &Path, area: Area) -> String {
        commit(
            dir,
            &CommitRequest {
                title: format!("{}: edit", area.label()),
                trailers: Trailers { kind: Some(Kind::Autosave), area: Some(area), ..Default::default() },
                author: author(),
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap()
        .id
    }

    #[test]
    fn sub_version_labels_follow_history_order_per_area() {
        let (_t, dir) = repo();
        // "Create thesis" = milestone v1, then a writing autosave -> v1.1.
        std::fs::write(dir.join("main.typ"), "= Hello\n\none.\n").unwrap();
        let a1 = autosave(&dir, Area::Writing);
        let v2 = version(&dir, 2, "main.typ", "= Hello\n\ntwo.\n");
        std::fs::write(dir.join("main.typ"), "= Hello\n\ntwo and a half.\n").unwrap();
        let a2 = autosave(&dir, Area::Writing);
        std::fs::write(dir.join("main.typ"), "= Hello\n\nthree.\n").unwrap();
        let a3 = autosave(&dir, Area::Writing);
        let v3 = version(&dir, 3, "main.typ", "= Hello\n\nfour.\n");
        let all = labels(&dir, Area::Writing).unwrap();
        let _ = v2;
        assert_eq!(all.get(&v3).map(String::as_str), Some("v3"));
        assert_eq!(all.get(&a3).map(String::as_str), Some("v2.2"));
        assert_eq!(all.get(&a2).map(String::as_str), Some("v2.1"));
        assert_eq!(all.get(&a1).map(String::as_str), Some("v1.1"));
        assert_eq!(resolve_area(&dir, Area::Writing, "v2.1").unwrap(), a2);
        assert_eq!(resolve_area(&dir, Area::Writing, "v2.2").unwrap(), a3);
        assert!(resolve(&dir, "v2.9").is_err());
        assert_eq!(label_of(&dir, Area::Writing, &a1).unwrap().as_deref(), Some("v1.1"));
        assert_eq!(latest_label(&dir, Area::Writing).unwrap().as_deref(), Some("v3"));
    }

    #[test]
    fn labels_are_independent_per_area() {
        let (_t, dir) = repo();
        version(&dir, 2, "main.typ", "= Hello\n\nA b c.\n");
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::write(dir.join("notes/n.md"), "idea").unwrap();
        let n1 = autosave(&dir, Area::Notes);
        std::fs::write(dir.join("notes/n.md"), "idea two").unwrap();
        let n2 = autosave(&dir, Area::Notes);
        std::fs::write(dir.join("library/papers/p.toml"), "x = 1").unwrap();
        let p1 = autosave(&dir, Area::Papers);
        std::fs::write(dir.join("main.typ"), "= Hello\n\nA b c d.\n").unwrap();
        let w1 = autosave(&dir, Area::Writing);
        assert_eq!(labels(&dir, Area::Notes).unwrap().get(&n1).map(String::as_str), Some("v2.1"));
        assert_eq!(labels(&dir, Area::Notes).unwrap().get(&n2).map(String::as_str), Some("v2.2"));
        assert_eq!(labels(&dir, Area::Papers).unwrap().get(&p1).map(String::as_str), Some("v2.1"));
        assert_eq!(labels(&dir, Area::Writing).unwrap().get(&w1).map(String::as_str), Some("v2.1"));
    }

    #[test]
    fn every_area_lists_its_commits_and_milestones() {
        let (_t, dir) = repo();
        version(&dir, 2, "main.typ", "= Hello\n\nA b c.\n");
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::create_dir_all(dir.join("library/papers")).unwrap();
        std::fs::write(dir.join("notes/n.md"), "idea").unwrap();
        let notes = autosave(&dir, Area::Notes);
        std::fs::write(dir.join("library/papers/p.toml"), "x = 1").unwrap();
        let papers = autosave(&dir, Area::Papers);
        std::fs::write(dir.join("main.typ"), "= Hello\n\nA b c d.\n").unwrap();
        let thesis = autosave(&dir, Area::Writing);
        let none = |_: &str| None;
        let q = |area| LogQuery { limit: 100, area: Some(area), ..Default::default() };
        let n = log(&dir, &q(Area::Notes), &none).unwrap();
        let ids: Vec<_> = n.entries.iter().map(|e| e.id.clone()).collect();
        assert!(ids.contains(&notes));
        assert!(!ids.contains(&papers) && !ids.contains(&thesis));
        // A legacy version commit is a milestone and appears in every tab.
        let milestone_commit = version(&dir, 3, "main.typ", "= Hello\n\nz.\n");
        for area in Area::ALL {
            let page = log(&dir, &q(area), &none).unwrap();
            assert!(page.entries.iter().any(|e| e.id == milestone_commit), "{area:?}");
        }
        let p = log(&dir, &q(Area::Papers), &none).unwrap();
        assert!(p.entries.iter().any(|e| e.id == papers));
        assert!(!p.entries.iter().any(|e| e.id == thesis));
        let w = log(&dir, &q(Area::Writing), &none).unwrap();
        assert!(w.entries.iter().any(|e| e.id == thesis));
    }

    #[test]
    fn legacy_mixed_area_commits_appear_in_every_area_they_touch() {
        let (_t, dir) = repo();
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::write(dir.join("notes/n.md"), "idea").unwrap();
        std::fs::write(dir.join("main.typ"), "= Hello\n\nmixed.\n").unwrap();
        let mixed =
            commit(&dir, &CommitRequest { title: "Old mixed commit".into(), author: author(), ..Default::default() })
                .unwrap()
                .unwrap()
                .id;
        let none = |_: &str| None;
        for area in [Area::Writing, Area::Notes] {
            let page = log(&dir, &LogQuery { limit: 100, area: Some(area), ..Default::default() }, &none).unwrap();
            assert!(page.entries.iter().any(|e| e.id == mixed), "{area:?}");
        }
        let papers =
            log(&dir, &LogQuery { limit: 100, area: Some(Area::Papers), ..Default::default() }, &none).unwrap();
        assert!(!papers.entries.iter().any(|e| e.id == mixed));
    }

    #[test]
    fn numbering_paging_scope_and_cache() {
        let (_t, dir) = repo();
        assert_eq!(next_version(&dir).unwrap(), 2, "Create thesis is v1");
        version(&dir, 2, "main.typ", "= Hello\n\nA b c.\n");
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        std::fs::write(dir.join("notes/n.md"), "idea").unwrap();
        autosave(&dir, Area::Notes);
        let v3 = version(&dir, 3, "main.typ", "= Hello\n\nA b c d.\n");
        assert_eq!(latest_version(&dir).unwrap(), Some((3, v3.clone())));
        assert_eq!(next_version(&dir).unwrap(), 4);
        assert_eq!(resolve(&dir, "v3").unwrap(), v3);
        assert!(resolve(&dir, "v9").is_err());
        assert_eq!(file_at(&dir, "v2", "main.typ").unwrap().as_deref(), Some("= Hello\n\nA b c.\n"));

        let none = |_: &str| None;
        let p1 = log(&dir, &LogQuery { limit: 2, ..Default::default() }, &none).unwrap();
        assert_eq!(p1.entries.len(), 2);
        assert_eq!(p1.entries[0].id, v3);
        assert_eq!(p1.entries[0].words, WordDelta { added: 1, removed: 0 });
        assert_eq!(p1.computed.len(), 2);
        let p2 = log(&dir, &LogQuery { start: p1.next.clone(), limit: 2, ..Default::default() }, &none).unwrap();
        assert_eq!(p2.entries[1].title, "Create thesis");

        let notes = log(&dir, &LogQuery { limit: 100, area: Some(Area::Notes), ..Default::default() }, &none).unwrap();
        assert_eq!(notes.entries.iter().filter(|e| e.trailers.area == Some(Area::Notes)).count(), 1);

        let all = p1.computed.clone();
        let cached = move |id: &str| all.iter().find(|e| e.id == id).cloned();
        let again = log(&dir, &LogQuery { limit: 2, ..Default::default() }, &cached).unwrap();
        assert!(again.computed.is_empty());
        assert_eq!(again.entries, p1.entries);
    }
}
