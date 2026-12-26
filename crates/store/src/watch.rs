//! File watcher on the open project (overview §4.1): `notify` + a 150 ms debouncer.
//! Reports changed paths (relative to the project root) for external edits; the app
//! turns them into `fs://changed` events.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use tw_core::{AppError, AppResult};

use crate::reindex::IGNORED_DIRS;

pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// Watches one project folder until dropped.
pub struct ProjectWatcher {
    root: PathBuf,
    _debouncer: Debouncer<notify::RecommendedWatcher, RecommendedCache>,
}

impl ProjectWatcher {
    /// Start watching `root` recursively. `on_change` receives sorted, deduplicated
    /// relative paths (`chapters/03-retrieval.typ`), never for `.git/`, `.thesis/`, `exports/`.
    pub fn start(root: &Path, on_change: impl Fn(Vec<String>) + Send + 'static) -> AppResult<ProjectWatcher> {
        // FSEvents reports canonical paths (/private/var/… for /var/…).
        let canonical = dunce::canonicalize(root)?;
        let base = canonical.clone();
        // Files seen so far, to know which ones are gone after a rescan.
        let mut known: BTreeSet<String> = every_file(&base).into_iter().collect();
        let mut debouncer = new_debouncer(DEBOUNCE, None, move |res: DebounceEventResult| {
            let Ok(events) = res else { return };
            let mut paths: Vec<String> = events
                .iter()
                .filter(|e| !e.kind.is_access() && !e.kind.is_other())
                .flat_map(|e| e.paths.iter())
                .filter_map(|p| relevant(&base, p))
                .collect();
            known.extend(paths.iter().cloned());
            // The system dropped events (many files changed at once): report every file.
            if events.iter().any(|e| e.need_rescan()) {
                paths = every_file_and_gone(&base, &mut known);
            }
            paths.sort();
            paths.dedup();
            if !paths.is_empty() {
                on_change(paths);
            }
        })
        .map_err(|e| AppError::internal("Could not watch the project folder").with_detail(e.to_string()))?;
        debouncer
            .watch(&canonical, RecursiveMode::Recursive)
            .map_err(|e| AppError::internal("Could not watch the project folder").with_detail(e.to_string()))?;
        Ok(ProjectWatcher { root: root.to_path_buf(), _debouncer: debouncer })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Every file of the project, and the ones of `known` that were deleted.
fn every_file_and_gone(base: &Path, known: &mut BTreeSet<String>) -> Vec<String> {
    let mut files = every_file(base);
    let gone: Vec<String> = known.iter().filter(|p| !base.join(p).exists()).cloned().collect();
    *known = files.iter().cloned().collect();
    files.extend(gone);
    files
}

fn every_file(base: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut dirs = vec![base.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(rel) = relevant(base, &path) else { continue };
            match entry.file_type() {
                Ok(t) if t.is_dir() => dirs.push(path),
                _ => files.push(rel),
            }
        }
    }
    files.sort();
    files
}

fn relevant(base: &Path, p: &Path) -> Option<String> {
    let rel = p.strip_prefix(base).ok()?;
    let mut comps = rel.components().map(|c| c.as_os_str().to_string_lossy());
    let first = comps.next()?;
    if IGNORED_DIRS.contains(&first.as_ref()) {
        return None;
    }
    let name = rel.file_name()?.to_string_lossy();
    if name == ".DS_Store" || name.ends_with('~') || name.starts_with(".#") || name.contains(".tmp-") {
        return None;
    }
    Some(rel.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_rescan_reports_every_project_file() {
        let tmp = tempfile::tempdir().unwrap();
        for f in
            ["main.typ", "chapters/01.typ", "chapters/deep/a.png", ".git/index", ".thesis/ui.json", "exports/a.pdf"]
        {
            let path = tmp.path().join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let all = ["chapters/01.typ", "chapters/deep/a.png", "main.typ"];
        assert_eq!(every_file(tmp.path()), all);

        let mut known = all.map(String::from).into();
        std::fs::remove_file(tmp.path().join("chapters/01.typ")).unwrap();
        let report = every_file_and_gone(tmp.path(), &mut known);
        assert_eq!(report, ["chapters/deep/a.png", "main.typ", "chapters/01.typ"]);
        assert_eq!(every_file_and_gone(tmp.path(), &mut known), ["chapters/deep/a.png", "main.typ"]);
    }

    #[test]
    fn reports_external_edits_and_ignores_git() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("p");
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let (tx, rx) = mpsc::channel();
        let _w = ProjectWatcher::start(&root, move |paths| {
            let _ = tx.send(paths);
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(root.join(".git/index"), "x").unwrap();
        std::fs::write(root.join("chapters/01-introduction.typ"), "= Intro\n").unwrap();
        let mut seen = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if let Ok(paths) = rx.recv_timeout(Duration::from_millis(200)) {
                seen.extend(paths);
                if seen.iter().any(|p| p == "chapters/01-introduction.typ") {
                    break;
                }
            }
        }
        assert!(seen.iter().any(|p| p == "chapters/01-introduction.typ"), "{seen:?}");
        assert!(seen.iter().all(|p| !p.starts_with(".git")), "{seen:?}");
    }
}
