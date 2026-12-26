//! File watcher on the open project (overview §4.1): `notify` + a 150 ms debouncer.
//! Reports changed paths (relative to the project root) for external edits; the app
//! turns them into `fs://changed` events.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use tw_core::{AppError, AppResult};

use crate::reindex::IGNORED_DIRS;

pub const DEBOUNCE: Duration = Duration::from_millis(150);
/// Polling fallback when the kernel's inotify watch limit is reached.
pub const POLL_INTERVAL: Duration = Duration::from_millis(500);
/// Shown/logged when the watch limit is exhausted (Linux `fs.inotify.max_user_watches`).
pub const WATCH_LIMIT_NOTE: &str =
    "The system's file watch limit is reached; checking for external edits every half second instead.";

/// Shared callback for both the native and the polling watcher.
type ChangeCallback = Arc<std::sync::Mutex<Box<dyn Fn(Vec<String>) + Send>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchMode {
    Native,
    Polling,
}

/// Watches one project folder until dropped.
pub struct ProjectWatcher {
    root: PathBuf,
    mode: WatchMode,
    _debouncer: Option<Debouncer<notify::RecommendedWatcher, RecommendedCache>>,
    stop: Option<Arc<AtomicBool>>,
    poll: Option<std::thread::JoinHandle<()>>,
}

impl ProjectWatcher {
    /// Start watching `root` recursively. `on_change` receives sorted, deduplicated
    /// relative paths (`chapters/03-retrieval.typ`), never for `.git/`, `.thesis/`, `exports/`.
    /// When the OS watch limit is exhausted (Linux inotify), falls back to polling and
    /// exposes [`Self::note`] instead of failing.
    pub fn start(root: &Path, on_change: impl Fn(Vec<String>) + Send + 'static) -> AppResult<ProjectWatcher> {
        // FSEvents reports canonical paths (/private/var/… for /var/…).
        let canonical = dunce::canonicalize(root)?;
        let base = canonical.clone();
        let on_change: ChangeCallback = Arc::new(std::sync::Mutex::new(Box::new(on_change)));
        // Files seen so far, to know which ones are gone after a rescan.
        let mut known: BTreeSet<String> = every_file(&base).into_iter().collect();
        let notify_change = on_change.clone();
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
                (notify_change.lock().expect("watch callback"))(paths);
            }
        })
        .map_err(|e| AppError::internal("Could not watch the project folder").with_detail(e.to_string()))?;
        let watched = debouncer.watch(&canonical, RecursiveMode::Recursive);
        if let Err(e) = watched {
            if matches!(e.kind, notify::ErrorKind::MaxFilesWatch) {
                tracing::warn!(note = WATCH_LIMIT_NOTE, "file watcher falls back to polling");
                return Ok(polling_watcher(root, &canonical, move |paths| {
                    (on_change.lock().expect("watch callback"))(paths);
                }));
            }
            return Err(AppError::internal("Could not watch the project folder").with_detail(e.to_string()));
        }
        Ok(ProjectWatcher {
            root: root.to_path_buf(),
            mode: WatchMode::Native,
            _debouncer: Some(debouncer),
            stop: None,
            poll: None,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn mode(&self) -> WatchMode {
        self.mode
    }

    /// A clear note for the user/log when the watcher is not native (watch limit reached).
    pub fn note(&self) -> Option<&'static str> {
        (self.mode == WatchMode::Polling).then_some(WATCH_LIMIT_NOTE)
    }
}

impl Drop for ProjectWatcher {
    fn drop(&mut self) {
        if let Some(stop) = &self.stop {
            stop.store(true, Ordering::SeqCst);
        }
        // Do not join: the poll thread sleeps up to POLL_INTERVAL, wakes, sees the
        // stop flag and exits. Dropping the handle detaches it so callers never wait.
        let _ = self.poll.take();
    }
}

fn polling_watcher(root: &Path, base: &Path, on_change: impl Fn(Vec<String>) + Send + 'static) -> ProjectWatcher {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let base = base.to_path_buf();
    let poll = std::thread::Builder::new()
        .name("tw-poll-watch".into())
        .spawn(move || {
            let mut known = file_states(&base);
            while !flag.load(Ordering::SeqCst) {
                std::thread::sleep(POLL_INTERVAL);
                if flag.load(Ordering::SeqCst) {
                    break;
                }
                let now = file_states(&base);
                let mut paths: Vec<String> =
                    now.iter().filter(|(p, state)| known.get(*p) != Some(*state)).map(|(p, _)| p.clone()).collect();
                paths.extend(known.keys().filter(|p| !now.contains_key(*p)).cloned());
                known = now;
                paths.sort();
                paths.dedup();
                if !paths.is_empty() {
                    on_change(paths);
                }
            }
        })
        .ok();
    ProjectWatcher { root: root.to_path_buf(), mode: WatchMode::Polling, _debouncer: None, stop: Some(stop), poll }
}

/// Path → (modified, length): polling notices added, changed and deleted files.
fn file_states(base: &Path) -> BTreeMap<String, (Option<SystemTime>, u64)> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![base.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(rel) = relevant(base, &path) else { continue };
            match entry.file_type() {
                Ok(t) if t.is_dir() => dirs.push(path),
                _ => {
                    let meta = entry.metadata().ok();
                    let modified = meta.as_ref().and_then(|m| m.modified().ok());
                    let len = meta.map(|m| m.len()).unwrap_or(0);
                    out.insert(rel, (modified, len));
                }
            }
        }
    }
    out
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

    #[test]
    fn dropping_a_polling_watcher_does_not_wait_for_the_sleep() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("p");
        std::fs::create_dir_all(&root).unwrap();
        let w = polling_watcher(&root, &root, |_| {});
        let started = std::time::Instant::now();
        drop(w);
        assert!(started.elapsed() < Duration::from_millis(350), "drop blocked for {:?}", started.elapsed());
    }

    #[test]
    fn polling_fallback_reports_added_changed_and_deleted_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("p");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("main.typ"), "= One\n").unwrap();
        let (tx, rx) = mpsc::channel();
        let w = polling_watcher(&root, &root, move |paths| {
            let _ = tx.send(paths);
        });
        assert_eq!(w.mode(), WatchMode::Polling);
        assert_eq!(w.note(), Some(WATCH_LIMIT_NOTE));
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(root.join("main.typ"), "= Two, longer\n").unwrap();
        std::fs::write(root.join("new.typ"), "= New\n").unwrap();
        let mut seen = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline && !seen.iter().any(|p| p == "new.typ") {
            if let Ok(paths) = rx.recv_timeout(Duration::from_millis(200)) {
                seen.extend(paths);
            }
        }
        assert!(seen.iter().any(|p| p == "main.typ"), "{seen:?}");
        assert!(seen.iter().any(|p| p == "new.typ"), "{seen:?}");
        drop(w);
        std::fs::remove_file(root.join("new.typ")).unwrap();
        // A new watcher sees the remaining file as known; deletion is reported.
        let (tx, rx) = mpsc::channel();
        let _w2 = polling_watcher(&root, &root, move |paths| {
            let _ = tx.send(paths);
        });
        std::thread::sleep(Duration::from_millis(100));
        std::fs::remove_file(root.join("main.typ")).unwrap();
        let paths = rx.recv_timeout(Duration::from_secs(5)).expect("deletion reported");
        assert_eq!(paths, ["main.typ"]);
    }
}
