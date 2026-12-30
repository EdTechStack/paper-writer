//! The handover folder between the helper and the app, all under `<data>/browser/`:
//!
//! - `staging/<ulid>/`   a request being written (or left over from a crash)
//! - `inbox/<ulid>/`     `request.json` and, for a save with a PDF, `paper.pdf`
//! - `results/<item>.json` the last [`ItemState`], written by the app
//! - `state.json`        projects for the panel, written by the app
//! - `seen/<browser>.json` the extension's last hello, written by the helper
//! - `app.lock`          locked while the app runs

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tw_core::fsutil;

use crate::protocol::{BrowserId, ItemState, PanelProject, SaveRequest};

const RESULTS_KEPT: Duration = Duration::from_secs(7 * 24 * 3600);
const STAGING_KEPT: Duration = Duration::from_secs(24 * 3600);

/// What the helper asks the app to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum InboxRequest {
    Save(Box<SaveRequest>),
    Undo { item: String },
    Move { item: String, project: String },
    Show { item: Option<String> },
}

impl InboxRequest {
    /// The paper this request is about, when it has one.
    pub fn item(&self) -> Option<&str> {
        match self {
            InboxRequest::Save(save) => Some(&save.item),
            InboxRequest::Undo { item } | InboxRequest::Move { item, .. } => Some(item),
            InboxRequest::Show { item } => item.as_deref(),
        }
    }
}

/// `state.json`: what the panel may know without the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppFacts {
    pub projects: Vec<PanelProject>,
    /// The project opened last.
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub browser: BrowserId,
    pub extension_version: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Waiting {
    /// ULID: sorting by it gives the order of arrival.
    pub id: String,
    pub request: InboxRequest,
    pub pdf: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Inbox {
    root: PathBuf,
}

/// Held by the app as long as it runs; the system releases it, however the app ends.
#[derive(Debug)]
pub struct Running {
    _lock: File,
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Request ids sort in the order they were made, also within one millisecond: a save and
/// its undo must not change places.
fn next_request_id() -> String {
    static LAST: std::sync::Mutex<ulid::Ulid> = std::sync::Mutex::new(ulid::Ulid::nil());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let fresh = ulid::Ulid::new();
    *last = if fresh > *last { fresh } else { last.increment().unwrap_or(fresh) };
    last.to_string()
}

enum RequestRead {
    Ok(InboxRequest),
    Missing,
    Invalid,
    Io(io::Error),
}

fn read_request(path: &Path) -> RequestRead {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return RequestRead::Missing,
        Err(e) => return RequestRead::Io(e),
    };
    match serde_json::from_slice::<InboxRequest>(&bytes) {
        Ok(request) => RequestRead::Ok(request),
        Err(_) => RequestRead::Invalid,
    }
}

fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    fsutil::write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

/// Item and request names become file names: only ULIDs are accepted.
pub fn is_item_id(id: &str) -> bool {
    id.len() == 26 && ulid::Ulid::from_string(id).is_ok()
}

fn checked(id: &str) -> io::Result<&str> {
    if is_item_id(id) { Ok(id) } else { Err(io::Error::new(io::ErrorKind::InvalidInput, "not an item id")) }
}

impl Inbox {
    /// `data` is the app's data folder ([`tw_core::Paths`]).
    pub fn new(data: &Path) -> Self {
        Inbox { root: data.join("browser") }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The folder the app watches.
    pub fn folder(&self) -> PathBuf {
        self.root.join("inbox")
    }

    pub fn seen_folder(&self) -> PathBuf {
        self.root.join("seen")
    }

    // ── Helper ──

    /// A new folder in `staging` for a request; the PDF's pieces are written into it as `paper.pdf`.
    pub fn stage(&self) -> io::Result<PathBuf> {
        let dir = self.root.join("staging").join(ulid::Ulid::new().to_string());
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Hand over a staged folder (`None`: a request without a PDF). It appears in the inbox at once and whole.
    pub fn submit(&self, request: &InboxRequest, staged: Option<PathBuf>) -> io::Result<String> {
        let dir = match staged {
            Some(d) => d,
            None => self.stage()?,
        };
        let result = (|| {
            write(&dir.join("request.json"), request)?;
            std::fs::create_dir_all(self.folder())?;
            let id = next_request_id();
            fsutil::rename(&dir, self.folder().join(&id))?;
            Ok(id)
        })();
        if result.is_err() {
            let _ = fsutil::remove_dir_all(&dir);
        }
        result
    }

    pub fn result(&self, item: &str) -> Option<ItemState> {
        read(&self.result_path(item)?)
    }

    /// The raw result file, to tell an old result from a new one.
    pub fn result_bytes(&self, item: &str) -> Option<Vec<u8>> {
        std::fs::read(self.result_path(item)?).ok()
    }

    pub fn result_modified(&self, item: &str) -> Option<SystemTime> {
        std::fs::metadata(self.result_path(item)?).ok()?.modified().ok()
    }

    fn result_path(&self, item: &str) -> Option<PathBuf> {
        Some(self.root.join("results").join(format!("{}.json", checked(item).ok()?)))
    }

    /// Is this request still waiting in the inbox?
    pub fn has_request(&self, request_id: &str) -> bool {
        is_item_id(request_id) && self.folder().join(request_id).is_dir()
    }

    /// The newest request in the inbox for this paper, with its arrival time.
    pub fn newest_request_for(&self, item: &str) -> Option<(InboxRequest, SystemTime)> {
        let mut newest: Option<(SystemTime, InboxRequest)> = None;
        for e in std::fs::read_dir(self.folder()).into_iter().flatten().flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if !is_item_id(&id) {
                continue;
            }
            let path = e.path();
            let request_path = path.join("request.json");
            let Some(request) = read::<InboxRequest>(&request_path) else { continue };
            if request.item() != Some(item) {
                continue;
            }
            let Ok(time) = std::fs::metadata(&request_path)
                .and_then(|m| m.modified())
                .or_else(|_| std::fs::metadata(&path).and_then(|m| m.modified()))
            else {
                continue;
            };
            if newest.as_ref().is_none_or(|(newest_time, _)| time > *newest_time) {
                newest = Some((time, request));
            }
        }
        newest.map(|(time, request)| (request, time))
    }

    pub fn facts(&self) -> AppFacts {
        read(&self.root.join("state.json")).unwrap_or_default()
    }

    pub fn write_seen(&self, seen: &Seen) -> io::Result<()> {
        let name = serde_json::to_value(seen.browser)?.as_str().unwrap_or("other").to_string();
        write(&self.seen_folder().join(format!("{name}.json")), seen)
    }

    pub fn app_running(&self) -> bool {
        match File::open(self.root.join("app.lock")) {
            Ok(f) => matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)),
            Err(_) => false,
        }
    }

    // ── App ──

    /// Try to take the app lock without ever blocking: a helper holds a shared lock
    /// for an instant when it looks, so retry a few times briefly, then fail.
    pub fn hold(&self) -> io::Result<Running> {
        std::fs::create_dir_all(&self.root)?;
        let lock = File::options().create(true).truncate(false).write(true).open(self.root.join("app.lock"))?;
        for attempt in 0..6 {
            match lock.try_lock() {
                Ok(()) => return Ok(Running { _lock: lock }),
                Err(TryLockError::WouldBlock) if attempt < 5 => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(TryLockError::WouldBlock) => {
                    return Err(io::Error::new(io::ErrorKind::WouldBlock, "another Paper Writer is running"));
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
        }
        unreachable!("the loop returns")
    }

    /// Requests in the order they arrived. Invalid JSON and folders without
    /// `request.json` are removed; a temporary I/O error keeps the folder for a later try.
    pub fn waiting(&self) -> Vec<Waiting> {
        self.waiting_with_retry().0
    }

    /// Like [`Inbox::waiting`], plus whether an I/O error kept at least one folder for
    /// another try (the worker should wake again without waiting for a new event).
    pub fn waiting_with_retry(&self) -> (Vec<Waiting>, bool) {
        let mut out: Vec<Waiting> = Vec::new();
        let mut retry = false;
        for e in std::fs::read_dir(self.folder()).into_iter().flatten().flatten() {
            let (dir, id) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if !is_item_id(&id) {
                tracing::warn!(request = %id, "unreadable request from the browser removed");
                let _ = if dir.is_dir() { fsutil::remove_dir_all(&dir) } else { std::fs::remove_file(&dir) };
                continue;
            }
            match read_request(&dir.join("request.json")) {
                RequestRead::Ok(request) => {
                    let pdf = Some(dir.join("paper.pdf")).filter(|p| p.is_file());
                    out.push(Waiting { id, request, pdf });
                }
                RequestRead::Missing => {
                    tracing::warn!(request = %id, "request without request.json removed");
                    let _ = if dir.is_dir() { fsutil::remove_dir_all(&dir) } else { std::fs::remove_file(&dir) };
                }
                RequestRead::Invalid => {
                    tracing::warn!(request = %id, "request with invalid JSON removed");
                    let _ = if dir.is_dir() { fsutil::remove_dir_all(&dir) } else { std::fs::remove_file(&dir) };
                }
                RequestRead::Io(error) => {
                    retry = true;
                    tracing::warn!(request = %id, error = %error, "browser request could not be read now; keeping it");
                }
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        (out, retry)
    }

    /// Write the item's state. Call it before [`Inbox::finish`]: a crash in between repeats the request.
    pub fn write_result(&self, state: &ItemState) -> io::Result<()> {
        write(&self.root.join("results").join(format!("{}.json", checked(&state.item)?)), state)
    }

    pub fn finish(&self, request_id: &str) -> io::Result<()> {
        fsutil::remove_dir_all(self.folder().join(checked(request_id)?))
    }

    pub fn write_facts(&self, facts: &AppFacts) -> io::Result<()> {
        write(&self.root.join("state.json"), facts)
    }

    pub fn seen(&self, browser: BrowserId) -> Option<Seen> {
        let name = serde_json::to_value(browser).ok()?.as_str()?.to_string();
        read(&self.seen_folder().join(format!("{name}.json")))
    }

    /// Old results and what a crash left in `staging`.
    pub fn clean(&self, now: SystemTime) {
        for (folder, kept) in [("results", RESULTS_KEPT), ("staging", STAGING_KEPT)] {
            for e in std::fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten() {
                let old = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > kept));
                if old {
                    let p = e.path();
                    let _ = if p.is_dir() { fsutil::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Phase;

    #[test]
    fn a_request_arrives_whole_and_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = ulid::Ulid::new().to_string();
        let staged = inbox.stage().unwrap();
        std::fs::write(staged.join("paper.pdf"), b"%PDF-").unwrap();
        assert!(inbox.waiting().is_empty(), "nothing is visible before submit");
        let save =
            SaveRequest { item: item.clone(), project: None, page: None, pasted: Some("10.1/x".into()), pdf: None };
        inbox.submit(&InboxRequest::Save(Box::new(save.clone())), Some(staged)).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        inbox.submit(&InboxRequest::Undo { item: item.clone() }, None).unwrap();

        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 2);
        assert_eq!(waiting[0].request, InboxRequest::Save(Box::new(save)));
        assert!(waiting[0].pdf.is_some() && waiting[1].pdf.is_none());

        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        inbox.finish(&waiting[0].id).unwrap();
        assert_eq!(inbox.result(&item).unwrap().phase, Phase::Done);
        assert_eq!(inbox.waiting().len(), 1);
    }

    #[test]
    fn names_from_outside_never_become_paths() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        assert!(inbox.write_result(&ItemState::new("../../evil", Phase::Done)).is_err());
        assert!(inbox.result("../state").is_none());
        assert!(inbox.finish("..").is_err());
    }

    #[test]
    fn the_lock_says_whether_the_app_runs() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        assert!(!inbox.app_running());
        let held = inbox.hold().unwrap();
        assert!(inbox.app_running());
        drop(held);
        assert!(!inbox.app_running());
    }

    #[test]
    fn hold_never_blocks_and_retries_a_shared_look_briefly() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let first = inbox.hold().unwrap();
        let started = std::time::Instant::now();
        let err = inbox.hold().unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::WouldBlock, "{err}");
        assert!(started.elapsed() < Duration::from_secs(1), "hold blocked for {:?}", started.elapsed());
        drop(first);

        // A helper looking for an instant (shared lock) must not make the app hang either.
        let look = File::open(inbox.root().join("app.lock")).unwrap();
        look.lock_shared().unwrap();
        let t = std::thread::spawn({
            let root = dir.path().to_path_buf();
            move || Inbox::new(&root).hold()
        });
        std::thread::sleep(Duration::from_millis(25));
        drop(look);
        let held = t.join().unwrap().expect("retry after the helper's look succeeds");
        assert!(inbox.app_running());
        drop(held);
    }

    #[test]
    fn requests_made_at_once_keep_their_order() {
        let ids: Vec<String> = (0..2000).map(|_| next_request_id()).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn waiting_keeps_io_errors_and_removes_missing_or_invalid_requests() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        std::fs::create_dir_all(inbox.folder()).unwrap();
        let missing = inbox.folder().join(ulid::Ulid::new().to_string());
        std::fs::create_dir_all(&missing).unwrap();
        let invalid = inbox.folder().join(ulid::Ulid::new().to_string());
        std::fs::create_dir_all(&invalid).unwrap();
        std::fs::write(invalid.join("request.json"), b"{not json").unwrap();

        // A directory named request.json gives a real I/O error (not NotFound, not bad JSON).
        let stuck = inbox.folder().join(ulid::Ulid::new().to_string());
        std::fs::create_dir_all(stuck.join("request.json")).unwrap();
        let valid = inbox.folder().join(ulid::Ulid::new().to_string());
        std::fs::create_dir_all(&valid).unwrap();
        std::fs::write(valid.join("request.json"), serde_json::to_vec(&InboxRequest::Show { item: None }).unwrap())
            .unwrap();

        let (waiting, retry) = inbox.waiting_with_retry();
        assert_eq!(waiting.len(), 1, "the valid request still arrives");
        assert!(retry, "an I/O error asks for another try");
        assert!(!missing.exists(), "missing request.json removed");
        assert!(!invalid.exists(), "invalid JSON removed");
        assert!(stuck.join("request.json").is_dir(), "I/O error folder kept");

        std::fs::remove_dir(stuck.join("request.json")).unwrap();
        std::fs::write(
            stuck.join("request.json"),
            serde_json::to_vec(&InboxRequest::Undo { item: ulid::Ulid::new().to_string() }).unwrap(),
        )
        .unwrap();
        let (waiting, retry) = inbox.waiting_with_retry();
        assert_eq!(waiting.len(), 2, "the kept folder is read on the next try");
        assert!(!retry);
    }

    #[test]
    fn old_leftovers_go_new_ones_stay() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(dir.path());
        let item = ulid::Ulid::new().to_string();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let staged = inbox.stage().unwrap();
        inbox.clean(SystemTime::now() + Duration::from_secs(2 * 24 * 3600));
        assert!(!staged.exists() && inbox.result(&item).is_some());
        inbox.clean(SystemTime::now() + Duration::from_secs(8 * 24 * 3600));
        assert!(inbox.result(&item).is_none());
    }
}
