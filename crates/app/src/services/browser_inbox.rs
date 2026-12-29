//! Browser handover intake (Issue 14 §2; slice `intake`): holds the "app is running"
//! lock, keeps `<data>/browser/state.json` current (Typst and LaTeX projects, without
//! archived or missing ones, last opened first), turns inbox requests into library
//! papers with `results/<item>.json`, and remembers what an item added in
//! `items/<item>.json` so undo, move and "PDF comes later" survive a restart.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use browser::inbox::{AppFacts, Inbox, InboxRequest, Running, Waiting, is_item_id};
use browser::protocol::{ItemState, Outcome, PanelProject, Part, Phase, SaveRequest};
use futures_util::stream::{FuturesUnordered, StreamExt};
use library::dto;
use library::import::browser::{
    BrowserContribution, BrowserDone, BrowserItem, BrowserOutcome, BrowserPage, BrowserPaper, BrowserPdf,
    BrowserSaveResult, CHECK_DETAILS, entry_present,
};
use library::model::PaperFile;
use library::service::{Added, LibraryService, PdfJoin};
use notify::RecursiveMode;
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_specta::Event;
use tokio::sync::{Notify, Semaphore};
use tw_core::fsutil;
use tw_core::project::ProjectSummary;
use tw_core::{AppResult, ProjectId};

use crate::commands::browser::BrowserShowPaper;
use crate::events::LibraryChangeKind as Kind;
use crate::services::blocking;
use crate::services::import::Env;
use crate::state::AppState;

const RETRY_EVERY: Duration = Duration::from_secs(30);
const MAX_SAVES: usize = 3;
const WATCH_DEBOUNCE: Duration = Duration::from_millis(50);
const FALLBACK_POLL: Duration = Duration::from_secs(2);
const CLEAN_EVERY: Duration = Duration::from_secs(24 * 3600);
const ITEMS_KEPT: Duration = Duration::from_secs(7 * 24 * 3600);
const SHOW_MAX_AGE_MS: u64 = 60_000;
/// How soon the worker tries again when a request folder had a temporary I/O error.
const UNREADABLE_RETRY: Duration = Duration::from_secs(1);

const WORKED_MESSAGE: &str = "You already worked with this paper. Delete it in Paper Writer.";
const RENAMED_MESSAGE: &str = "The paper was renamed. Delete it in Paper Writer.";
const NO_RECORD_MESSAGE: &str = "This item can no longer be undone.";
const BOTH_PROJECTS_MESSAGE: &str = "This paper is in both projects now.";
const UNDO_UNREADABLE: &str = "Could not read this project. Try again.";
const UNDO_REMOVE_PAPER_FAILED: &str = "Could not remove this paper. Try again.";
const UNDO_REMOVE_PDF_FAILED: &str = "Could not remove the PDF. Try again.";
const MOVE_PROJECT_FAILED: &str = "Could not change the project. Try again.";

/// Intake state on `AppState`: the running lock, retry times, the Tauri handle for
/// "Show in Paper Writer", and test-only observations.
pub struct BrowserInbox {
    app: Mutex<Option<tauri::AppHandle>>,
    running: Mutex<Option<Running>>,
    started: AtomicBool,
    retry_at: Mutex<HashMap<String, Instant>>,
    /// After an offline item waits this long before the next try (shorter in tests).
    pub(crate) retry_every: Mutex<Duration>,
    #[cfg(test)]
    pub(crate) history: Mutex<Vec<ItemState>>,
    #[cfg(test)]
    pub(crate) shows: Mutex<Vec<(String, Option<String>)>>,
    #[cfg(test)]
    pub(crate) active_saves: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    pub(crate) max_saves: std::sync::atomic::AtomicUsize,
}

impl Default for BrowserInbox {
    fn default() -> Self {
        BrowserInbox {
            app: Mutex::new(None),
            running: Mutex::new(None),
            started: AtomicBool::new(false),
            retry_at: Mutex::new(HashMap::new()),
            retry_every: Mutex::new(RETRY_EVERY),
            #[cfg(test)]
            history: Mutex::new(Vec::new()),
            #[cfg(test)]
            shows: Mutex::new(Vec::new()),
            #[cfg(test)]
            active_saves: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            max_saves: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl BrowserInbox {
    pub fn set_app(&self, app: tauri::AppHandle) {
        *self.app.lock().expect("app lock") = Some(app);
    }

    /// Hold `<data>/browser/app.lock` while the app runs (never blocks).
    pub fn hold(&self, data: &Path) -> AppResult<()> {
        let mut slot = self.running.lock().expect("running lock");
        if slot.is_none() {
            *slot = Some(Inbox::new(data).hold()?);
        }
        Ok(())
    }
}

/// After the first paint: hold the lock, write `state.json`, clean once, take what
/// waited, then watch the inbox folder (poll every 2 s only if watching fails).
pub fn start(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    state.browser_inbox.set_app(app.clone());
    if let Err(e) = state.browser_inbox.hold(&state.paths.data) {
        tracing::warn!(error = %e, "browser inbox not started: another Paper Writer holds the data folder");
        return;
    }
    if state.browser_inbox.started.swap(true, Ordering::SeqCst) {
        return;
    }
    sync_facts(&state);
    clean_data(&state.paths.data);
    let worker_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = worker_app.state::<AppState>();
        worker_loop(&state).await;
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(CLEAN_EVERY).await;
            let state = app.state::<AppState>();
            clean_data(&state.paths.data);
        }
    });
}

type BoxFut<'a> = Pin<Box<dyn Future<Output = TaskDone> + Send + 'a>>;

struct TaskDone {
    item: Option<String>,
    request_id: String,
    /// Offline: the request stays in the inbox and is retried later.
    keep: bool,
}

fn clean_data(data: &Path) {
    let inbox = Inbox::new(data);
    inbox.clean(SystemTime::now());
    clean_items(data, SystemTime::now());
}

/// Watch the inbox folder (new requests appear by a rename). The debouncer must be
/// kept alive; `wake` is notified shortly after a change.
pub(crate) fn watch_inbox(
    folder: &Path,
    wake: Arc<Notify>,
) -> Result<Debouncer<notify::RecommendedWatcher, RecommendedCache>, notify::Error> {
    let mut debouncer = new_debouncer(WATCH_DEBOUNCE, None, move |res: DebounceEventResult| {
        if let Ok(events) = res
            && !events.is_empty()
        {
            wake.notify_one();
        }
    })?;
    debouncer.watch(folder, RecursiveMode::Recursive)?;
    Ok(debouncer)
}

async fn worker_loop(state: &AppState) {
    let inbox = Inbox::new(&state.paths.data);
    if let Err(e) = std::fs::create_dir_all(inbox.folder()) {
        tracing::warn!(error = %e, "browser inbox folder could not be created");
    }
    let wake = Arc::new(Notify::new());
    let watcher = match watch_inbox(&inbox.folder(), wake.clone()) {
        Ok(w) => Some(w),
        Err(e) => {
            tracing::warn!(error = %e, "browser inbox watch failed; polling every 2 s");
            let wake = wake.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(FALLBACK_POLL).await;
                    wake.notify_one();
                }
            });
            None
        }
    };
    let _keep_watcher = watcher;
    let saves = Arc::new(Semaphore::new(MAX_SAVES));
    let mut in_progress: HashSet<String> = HashSet::new();
    let mut tasks: FuturesUnordered<BoxFut<'_>> = FuturesUnordered::new();
    let mut startup = true;
    loop {
        let next_retry = schedule(state, &inbox, startup, false, &mut in_progress, saves.clone(), &mut tasks);
        startup = false;
        if tasks.is_empty() {
            match next_retry {
                Some(at) => {
                    tokio::select! {
                        _ = wake.notified() => {}
                        _ = tokio::time::sleep_until(tokio::time::Instant::from_std(at)) => {}
                    }
                }
                None => wake.notified().await,
            }
        } else {
            match next_retry {
                Some(at) => {
                    tokio::select! {
                        Some(done) = tasks.next() => finish_task(state, &mut in_progress, done),
                        _ = wake.notified() => {}
                        _ = tokio::time::sleep_until(tokio::time::Instant::from_std(at)) => {}
                    }
                }
                None => {
                    tokio::select! {
                        Some(done) = tasks.next() => finish_task(state, &mut in_progress, done),
                        _ = wake.notified() => {}
                    }
                }
            }
        }
    }
}

fn finish_task(state: &AppState, in_progress: &mut HashSet<String>, done: TaskDone) {
    if let Some(item) = done.item {
        in_progress.remove(&item);
    }
    let mut retry = state.browser_inbox.retry_at.lock().expect("retry lock");
    if done.keep {
        let wait = *state.browser_inbox.retry_every.lock().expect("retry lock");
        retry.insert(done.request_id, Instant::now() + wait);
    } else {
        retry.remove(&done.request_id);
    }
}

fn request_is_old(id: &str) -> bool {
    let Ok(ulid) = ulid::Ulid::from_string(id) else { return false };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    now.saturating_sub(ulid.timestamp_ms()) > SHOW_MAX_AGE_MS
}

/// Scan the inbox: run shows at once, spawn eligible requests (one per item; saves
/// limited by `saves`), and return the earliest retry deadline still waiting.
fn schedule<'a>(
    state: &'a AppState,
    inbox: &'a Inbox,
    startup: bool,
    force: bool,
    in_progress: &mut HashSet<String>,
    saves: Arc<Semaphore>,
    tasks: &mut FuturesUnordered<BoxFut<'a>>,
) -> Option<Instant> {
    let (waiting, unreadable) = inbox.waiting_with_retry();
    let now = Instant::now();
    {
        let ids: HashSet<&str> = waiting.iter().map(|w| w.id.as_str()).collect();
        let mut retry = state.browser_inbox.retry_at.lock().expect("retry lock");
        retry.retain(|id, _| ids.contains(id.as_str()));
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut offline_saves: HashSet<String> = HashSet::new();
    let mut next_retry: Option<Instant> = unreadable.then(|| now + UNREADABLE_RETRY);
    for w in waiting {
        if let InboxRequest::Show { item } = &w.request {
            if startup || !request_is_old(&w.id) {
                process_show(state, &w, item.as_deref());
            }
            finish(inbox, &w.id);
            continue;
        }
        let item = item_of_request(&w.request).map(str::to_string);
        let is_undo = matches!(w.request, InboxRequest::Undo { .. });
        let is_move = matches!(w.request, InboxRequest::Move { .. });
        if let Some(item_id) = &item {
            if seen.contains(item_id) {
                // One item strictly in order, except Undo/Move may act on a Save that
                // still waits offline (cancel it / change its project).
                if !((is_undo || is_move) && offline_saves.contains(item_id)) {
                    continue;
                }
            } else {
                seen.insert(item_id.clone());
            }
            if in_progress.contains(item_id) {
                continue;
            }
        }
        let due = state.browser_inbox.retry_at.lock().expect("retry lock").get(&w.id).copied();
        if !force
            && let Some(t) = due
            && now < t
        {
            if let Some(item_id) = &item {
                if matches!(w.request, InboxRequest::Save(_)) {
                    offline_saves.insert(item_id.clone());
                }
                next_retry = Some(next_retry.map_or_else(|| t, |cur| cur.min(t)));
            }
            continue;
        }
        let w = w.clone();
        let request_id = w.id.clone();
        if let Some(item_id) = &item {
            in_progress.insert(item_id.clone());
        }
        let is_save = matches!(w.request, InboxRequest::Save(_));
        let saves = saves.clone();
        let task: BoxFut<'a> = Box::pin(async move {
            let keep = if is_save {
                let permit = saves.acquire_owned().await.ok();
                #[cfg(test)]
                {
                    let active = state.browser_inbox.active_saves.fetch_add(1, Ordering::SeqCst) + 1;
                    state.browser_inbox.max_saves.fetch_max(active, Ordering::SeqCst);
                }
                let keep = process_request(state, inbox, &w).await;
                #[cfg(test)]
                state.browser_inbox.active_saves.fetch_sub(1, Ordering::SeqCst);
                drop(permit);
                keep
            } else {
                process_request(state, inbox, &w).await
            };
            TaskDone { item, request_id, keep }
        });
        tasks.push(task);
    }
    next_retry
}

/// Drive one batch of eligible requests to completion (tests).
#[cfg(test)]
async fn tick(state: &AppState, force: bool, startup: bool) {
    let inbox = Inbox::new(&state.paths.data);
    let saves = Arc::new(Semaphore::new(MAX_SAVES));
    let mut in_progress: HashSet<String> = HashSet::new();
    let mut tasks: FuturesUnordered<BoxFut<'_>> = FuturesUnordered::new();
    let mut startup = startup;
    let mut force = force;
    loop {
        let _ = schedule(state, &inbox, startup, force, &mut in_progress, saves.clone(), &mut tasks);
        startup = false;
        if tasks.is_empty() {
            break;
        }
        while let Some(done) = tasks.next().await {
            finish_task(state, &mut in_progress, done);
        }
        // A later request for the same item may follow the one that just finished;
        // an offline request that just went back to waiting must not retry at once.
        force = false;
    }
}

// ── state.json ─────────────────────────────────────────────────────────────

fn app_facts(state: &AppState) -> AppFacts {
    let mut projects = state.store.all_projects().unwrap_or_default();
    projects.retain(|p| !p.archived && !p.missing);
    projects.sort_by(|a, b| {
        b.last_opened
            .cmp(&a.last_opened)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.id.to_string().cmp(&b.id.to_string()))
    });
    let list: Vec<PanelProject> =
        projects.iter().map(|p| PanelProject { id: p.id.to_string(), title: p.title.clone() }).collect();
    let project = state
        .store
        .recent_project()
        .ok()
        .flatten()
        .filter(|p| !p.archived && !p.missing)
        .map(|p| p.id.to_string())
        .or_else(|| list.first().map(|p| p.id.clone()));
    AppFacts { projects: list, project }
}

pub(crate) fn sync_facts(state: &AppState) {
    let facts = app_facts(state);
    let inbox = Inbox::new(&state.paths.data);
    let path = inbox.root().join("state.json");
    if let Ok(bytes) = std::fs::read(&path)
        && serde_json::from_slice::<AppFacts>(&bytes).ok() == Some(facts.clone())
    {
        return;
    }
    if let Err(e) = inbox.write_facts(&facts) {
        tracing::warn!(error = %e, "browser state.json write failed");
    }
}

fn active_project(state: &AppState, id: ProjectId) -> Option<ProjectSummary> {
    state.store.get_project(id).ok().flatten().filter(|p| !p.missing && !p.archived)
}

fn project_any(state: &AppState, id: ProjectId) -> Option<ProjectSummary> {
    state.store.get_project(id).ok().flatten()
}

fn default_project(state: &AppState) -> Option<ProjectSummary> {
    let facts = app_facts(state);
    facts.project.as_deref()?.parse::<ProjectId>().ok().and_then(|id| active_project(state, id))
}

// ── Item records (what an item added; survives a restart) ──────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Contribution {
    project: String,
    citekey: String,
    paper_added: bool,
    #[serde(default)]
    pdf_added: Option<String>,
    /// Identity of the paper when the item was saved (used to tell a rename from a delete).
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    doi: Option<String>,
    #[serde(default)]
    arxiv: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct ItemRecord {
    item: String,
    /// The item's main paper (result citekey/project).
    project: String,
    citekey: String,
    #[serde(default)]
    contributions: Vec<Contribution>,
}

fn items_dir(data: &Path) -> PathBuf {
    Inbox::new(data).root().join("items")
}

fn record_path(data: &Path, item: &str) -> Option<PathBuf> {
    is_item_id(item).then(|| items_dir(data).join(format!("{item}.json")))
}

fn load_record(data: &Path, item: &str) -> Option<ItemRecord> {
    let path = record_path(data, item)?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_record(data: &Path, record: &ItemRecord) -> std::io::Result<()> {
    let Some(path) = record_path(data, &record.item) else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "not an item id"));
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    fsutil::write_atomic(&path, &serde_json::to_vec_pretty(record)?)
}

fn remove_record(data: &Path, item: &str) {
    if let Some(path) = record_path(data, item) {
        let _ = std::fs::remove_file(path);
    }
}

fn merge_record_contribution(record: &mut ItemRecord, project: &str, c: &BrowserContribution) {
    if let Some(existing) = record.contributions.iter_mut().find(|x| x.project == project && x.citekey == c.citekey) {
        existing.paper_added |= c.paper_added;
        if c.pdf_added.is_some() {
            existing.pdf_added = c.pdf_added.clone();
        }
    } else {
        record.contributions.push(Contribution {
            project: project.to_string(),
            citekey: c.citekey.clone(),
            paper_added: c.paper_added,
            pdf_added: c.pdf_added.clone(),
            title: None,
            doi: None,
            arxiv: None,
        });
    }
}

fn clean_items(data: &Path, now: SystemTime) {
    for e in std::fs::read_dir(items_dir(data)).into_iter().flatten().flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > ITEMS_KEPT));
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// ── Results ────────────────────────────────────────────────────────────────

fn nonempty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn fill_paper_state(st: &mut ItemState, paper: &BrowserPaper) {
    st.citekey = Some(paper.citekey.clone());
    st.title = nonempty(&paper.title);
    st.authors_short = nonempty(&paper.authors_short);
    st.year = paper.year;
}

fn write_state(_state: &AppState, inbox: &Inbox, st: &ItemState) {
    if let Err(e) = inbox.write_result(st) {
        tracing::warn!(item = %st.item, error = %e, "browser result write failed");
    }
    #[cfg(test)]
    _state.browser_inbox.history.lock().expect("history lock").push(st.clone());
}

fn write_state_if_changed(state: &AppState, inbox: &Inbox, st: &ItemState) {
    if inbox.result(&st.item).as_ref() == Some(st) {
        return;
    }
    write_state(state, inbox, st);
}

fn write_failed(state: &AppState, inbox: &Inbox, item: &str, project: Option<PanelProject>, message: &str) {
    let mut st = ItemState::new(item, Phase::Failed);
    st.project = project;
    st.message = Some(message.to_string());
    write_state(state, inbox, &st);
}

fn finish(inbox: &Inbox, request_id: &str) {
    if let Err(e) = inbox.finish(request_id) {
        tracing::warn!(request = request_id, error = %e, "browser request could not be removed");
    }
}

// ── Request loop ───────────────────────────────────────────────────────────

fn item_of_request(request: &InboxRequest) -> Option<&str> {
    match request {
        InboxRequest::Save(save) => Some(&save.item),
        InboxRequest::Undo { item } | InboxRequest::Move { item, .. } => Some(item),
        InboxRequest::Show { item } => item.as_deref(),
    }
}

/// Returns `true` when the request must stay in the inbox (offline, retry later).
async fn process_request(state: &AppState, inbox: &Inbox, w: &Waiting) -> bool {
    match &w.request {
        InboxRequest::Save(save) => process_save(state, inbox, w, save).await,
        InboxRequest::Undo { item } => {
            process_undo(state, inbox, w, item).await;
            false
        }
        InboxRequest::Move { item, project } => {
            process_move(state, inbox, w, item, project).await;
            false
        }
        InboxRequest::Show { item } => {
            process_show(state, w, item.as_deref());
            finish(inbox, &w.id);
            false
        }
    }
}

// ── Save ───────────────────────────────────────────────────────────────────

async fn process_save(state: &AppState, inbox: &Inbox, w: &Waiting, req: &SaveRequest) -> bool {
    let item = req.item.clone();
    if !is_item_id(&item) {
        tracing::warn!(item = %item, "browser save with an invalid item id ignored");
        finish(inbox, &w.id);
        return false;
    }
    let data = state.paths.data.clone();
    let mut ledger = load_record(&data, &item);
    let mut known_key: Option<String> = None;
    let mut chosen: Option<ProjectSummary> = None;
    let mut item_added_paper = false;
    if let Some(rec) = ledger.clone() {
        let pid = rec.project.parse::<ProjectId>().ok().and_then(|id| active_project(state, id));
        if let Some(summary) = pid {
            let root = summary.path.clone();
            let key = rec.citekey.clone();
            let exists = blocking(move || Ok(LibraryService::new(&root).paper(&key).is_ok())).await.unwrap_or(false);
            if exists {
                known_key = Some(rec.citekey.clone());
                chosen = Some(summary.clone());
                let pid = summary.id.to_string();
                item_added_paper =
                    rec.contributions.iter().any(|c| c.project == pid && c.citekey == rec.citekey && c.paper_added);
            }
        }
        if chosen.is_none() {
            // The paper was deleted by hand: saving the same item again adds it again.
            remove_record(&data, &item);
            ledger = None;
        }
    }
    let summary = match chosen {
        Some(s) => s,
        None => {
            let requested = req.project.as_deref().map(str::trim).filter(|p| !p.is_empty());
            let found = match requested {
                Some(raw) => raw.parse::<ProjectId>().ok().and_then(|id| active_project(state, id)),
                None => default_project(state),
            };
            match found {
                Some(s) => s,
                None => {
                    let msg = if requested.is_some() { "Project not found." } else { "No project yet." };
                    write_failed(state, inbox, &item, None, msg);
                    finish(inbox, &w.id);
                    return false;
                }
            }
        }
    };
    let project = PanelProject { id: summary.id.to_string(), title: summary.title.clone() };
    let project_id = summary.id;
    let root = summary.path.clone();

    let pdf = match (&req.pdf, &w.pdf) {
        (Some(page_pdf), Some(path)) => Some(BrowserPdf {
            path: path.clone(),
            file_name: page_pdf.file_name.clone(),
            source_url: page_pdf.source_url.clone(),
        }),
        (Some(_), None) => {
            write_failed(state, inbox, &item, Some(project), "This file is not a PDF.");
            finish(inbox, &w.id);
            return false;
        }
        (None, _) => None,
    };
    let page = req.page.as_ref().map(|p| BrowserPage {
        url: p.url.clone(),
        title: p.title.clone(),
        authors: p.authors.clone(),
        year: p.year,
        doi: p.doi.clone(),
        arxiv: p.arxiv.clone(),
        venue: p.venue.clone(),
    });
    let input = BrowserItem { page, pasted: req.pasted.clone(), pdf };

    let env = Env::of(state);
    let mut opts = env.options();
    let r = root.clone();
    let queue = blocking(move || LibraryService::new(&r).queue_collection()).await.ok().flatten();
    if let Some(q) = queue {
        opts.collections = vec![q];
    }
    opts.now = Some(state.now());
    let pipeline = env.pipeline(&root);

    let data_cb = data.clone();
    let item_cb = item.clone();
    let project_cb = project.clone();
    let mut on_paper = |paper: &BrowserPaper| {
        let record = ledger.get_or_insert_with(|| ItemRecord {
            item: item_cb.clone(),
            project: project_cb.id.clone(),
            citekey: paper.citekey.clone(),
            contributions: Vec::new(),
        });
        record.project = project_cb.id.clone();
        record.citekey = paper.citekey.clone();
        if paper.created {
            merge_record_contribution(
                record,
                &project_cb.id,
                &BrowserContribution { citekey: paper.citekey.clone(), paper_added: true, pdf_added: None },
            );
        }
        if let Err(e) = save_record(&data_cb, record) {
            tracing::warn!(error = %e, "browser item record write failed");
        }
        let mut st = ItemState::new(&item_cb, Phase::Working);
        st.project = Some(project_cb.clone());
        fill_paper_state(&mut st, paper);
        st.entry = if paper.has_entry { Part::Ok } else { Part::Missing };
        st.pdf = Part::Pending;
        write_state(state, inbox, &st);
    };
    let result = pipeline.browser_save(&input, &opts, known_key.as_deref(), item_added_paper, &mut on_paper).await;
    drop(on_paper);

    match result {
        BrowserSaveResult::Offline => {
            let mut st = inbox.result(&item).unwrap_or_else(|| ItemState::new(&item, Phase::Waiting));
            st.item = item;
            st.phase = Phase::Waiting;
            st.project = Some(project);
            write_state_if_changed(state, inbox, &st);
            true
        }
        BrowserSaveResult::Failed(msg) => {
            write_failed(state, inbox, &item, Some(project), &msg);
            finish(inbox, &w.id);
            false
        }
        BrowserSaveResult::Done(done) => {
            let record = ledger.get_or_insert_with(|| ItemRecord {
                item: item.clone(),
                project: project.id.clone(),
                citekey: done.paper.citekey.clone(),
                contributions: Vec::new(),
            });
            record.project = project.id.clone();
            record.citekey = done.paper.citekey.clone();
            for c in &done.contributions {
                merge_record_contribution(record, &project.id, c);
            }
            enrich_record_identities(state, &root, record).await;
            if let Err(e) = save_record(&data, record) {
                tracing::warn!(error = %e, "browser item record write failed");
            }
            let mut st = ItemState::new(&item, Phase::Done);
            st.project = Some(project);
            st.outcome = Some(match done.outcome {
                BrowserOutcome::Added => Outcome::Added,
                BrowserOutcome::PdfAdded => Outcome::PdfAdded,
                BrowserOutcome::AlreadyThere => Outcome::AlreadyThere,
            });
            fill_paper_state(&mut st, &done.paper);
            st.entry = if done.paper.has_entry { Part::Ok } else { Part::Missing };
            st.pdf = if done.paper.has_pdf { Part::Ok } else { Part::Missing };
            st.message = done.message.clone();
            write_state(state, inbox, &st);
            finish(inbox, &w.id);
            emit_save_events(state, project_id, &root, &done).await;
            false
        }
    }
}

async fn enrich_record_identities(state: &AppState, root: &Path, record: &mut ItemRecord) {
    let keys: Vec<String> = record.contributions.iter().map(|c| c.citekey.clone()).collect();
    if keys.is_empty() {
        return;
    }
    let root = root.to_path_buf();
    let ids = blocking(move || {
        let svc = LibraryService::new(&root);
        let mut out = Vec::new();
        for key in keys {
            if let Ok(paper) = svc.paper(&key) {
                out.push((key, paper.title, paper.doi, paper.arxiv));
            }
        }
        Ok(out)
    })
    .await
    .unwrap_or_default();
    for (key, title, doi, arxiv) in ids {
        if let Some(c) = record.contributions.iter_mut().find(|c| c.citekey == key) {
            c.title = Some(title);
            c.doi = doi;
            c.arxiv = arxiv;
        }
    }
    let _ = state;
}

async fn emit_save_events(state: &AppState, project: ProjectId, root: &Path, done: &BrowserDone) {
    let created: Vec<String> = done.contributions.iter().filter(|c| c.paper_added).map(|c| c.citekey.clone()).collect();
    if !created.is_empty()
        && let Err(e) = crate::services::library::papers_added(state, project, created.clone()).await
    {
        tracing::warn!(error = %e, "browser paper index update failed");
    }
    let mut updated: Vec<String> = Vec::new();
    for c in &done.contributions {
        if !c.paper_added && c.pdf_added.is_some() && !created.contains(&c.citekey) && !updated.contains(&c.citekey) {
            updated.push(c.citekey.clone());
        }
    }
    if done.paper_changed && !created.contains(&done.paper.citekey) && !updated.contains(&done.paper.citekey) {
        updated.push(done.paper.citekey.clone());
    }
    if !updated.is_empty() {
        let ctx = crate::services::library_index::Ctx::from_state(state);
        crate::services::library::changed(&ctx, project, root, Kind::Updated, updated, done.paper_changed).await;
        crate::services::library_index::spawn_fulltext(&ctx, project, root.to_path_buf());
    }
}

// ── Shared checks ──────────────────────────────────────────────────────────

/// Has the user worked with `paper`? Highlights, notes or any citation in the manuscript.
async fn paper_has_work(state: &AppState, project: ProjectId, root: &Path, paper: &PaperFile) -> bool {
    if !paper.highlights.is_empty() {
        return true;
    }
    if root.join(notes::PaperNote::rel_path(&paper.citekey)).is_file() {
        return true;
    }
    let pid = project.to_string();
    if let Ok(rows) = state.store.notes_list(Some(&pid))
        && rows
            .iter()
            .any(|n| n.paper.as_deref() == Some(paper.citekey.as_str()) || n.cites.iter().any(|c| c == &paper.citekey))
    {
        return true;
    }
    let ctx = crate::services::library_index::Ctx::from_state(state);
    let snap = crate::services::library_index::cites(&ctx, project, root).await;
    !snap.usages_of(&paper.citekey).is_empty()
}

// ── Undo ───────────────────────────────────────────────────────────────────

/// Pending Save requests for `item` other than the current request. When the app is
/// offline this Save waits in the inbox; Undo cancels it and Move changes its project.
fn pending_waiting_saves(inbox: &Inbox, item: &str, current_request: &str) -> Vec<Waiting> {
    inbox
        .waiting()
        .into_iter()
        .filter(|w| w.id != current_request && matches!(&w.request, InboxRequest::Save(save) if save.item == item))
        .collect()
}

enum UndoAction {
    RemovePaper { project: ProjectId, root: PathBuf, citekey: String },
    RemovePdf { project: ProjectId, root: PathBuf, citekey: String, sha: String },
}

fn find_contribution_paper(svc: &LibraryService, c: &Contribution, old_key: &str) -> AppResult<Option<String>> {
    if let Some(sha) = c.pdf_added.as_deref() {
        for p in svc.papers()? {
            if p.citekey != old_key && p.attachments.iter().any(|a| a.sha == sha) {
                return Ok(Some(p.citekey));
            }
        }
    }
    if let Some(k) = svc.find_duplicate(c.doi.as_deref(), c.arxiv.as_deref(), None)?
        && k != old_key
    {
        return Ok(Some(k));
    }
    if let Some(title) = c.title.as_deref()
        && let Some(k) = svc.find_by_title(title)?
        && k != old_key
    {
        return Ok(Some(k));
    }
    Ok(None)
}

/// Refuse an undo/move. A saved paper stays "done" with its outcome/project/cite
/// key; only the message says why. Without a saved result it is a failure.
fn refuse_action(state: &AppState, inbox: &Inbox, item: &str, base: Option<ItemState>, message: &str, w: &Waiting) {
    let mut st = match base {
        Some(b) if b.phase == Phase::Done => {
            let mut s = b;
            s.item = item.to_string();
            s
        }
        Some(b) => {
            let mut s = b;
            s.item = item.to_string();
            s.phase = Phase::Failed;
            s.outcome = None;
            s
        }
        None => ItemState::new(item, Phase::Failed),
    };
    st.message = Some(message.to_string());
    write_state(state, inbox, &st);
    finish(inbox, &w.id);
}

async fn process_undo(state: &AppState, inbox: &Inbox, w: &Waiting, item: &str) {
    let data = state.paths.data.clone();
    if !is_item_id(item) {
        finish(inbox, &w.id);
        return;
    }
    let base = inbox.result(item);
    let pending_saves = pending_waiting_saves(inbox, item, &w.id);
    let cancelled_save = !pending_saves.is_empty();
    if cancelled_save {
        for save in &pending_saves {
            finish(inbox, &save.id);
            state.browser_inbox.retry_at.lock().expect("retry lock").remove(&save.id);
        }
    }
    let Some(record) = load_record(&data, item) else {
        if cancelled_save {
            // A Save that waited offline added nothing: cancel it and answer undone.
            let mut st = base.unwrap_or_else(|| ItemState::new(item, Phase::Done));
            st.item = item.to_string();
            st.phase = Phase::Done;
            st.outcome = Some(Outcome::Undone);
            st.message = None;
            write_state(state, inbox, &st);
            finish(inbox, &w.id);
            return;
        }
        refuse_action(state, inbox, item, base, NO_RECORD_MESSAGE, w);
        return;
    };
    let mut actions: Vec<UndoAction> = Vec::new();
    for c in &record.contributions {
        if !c.paper_added && c.pdf_added.is_none() {
            continue;
        }
        let Ok(pid) = c.project.parse::<ProjectId>() else {
            refuse_action(state, inbox, item, base, "The project of this paper was not found.", w);
            return;
        };
        let Some(summary) = project_any(state, pid) else {
            refuse_action(state, inbox, item, base, "The project of this paper was not found.", w);
            return;
        };
        let root = summary.path.clone();
        let key = c.citekey.clone();
        let root2 = root.clone();
        let key2 = key.clone();
        let read = blocking(move || LibraryService::new(&root2).paper(&key2)).await;
        match read {
            Ok(paper) => {
                if paper_has_work(state, pid, &root, &paper).await {
                    refuse_action(state, inbox, item, base, WORKED_MESSAGE, w);
                    return;
                }
                if c.paper_added {
                    actions.push(UndoAction::RemovePaper { project: pid, root, citekey: key });
                } else if let Some(sha) = c.pdf_added.clone() {
                    if !paper.attachments.iter().any(|a| a.sha == sha) {
                        continue;
                    }
                    actions.push(UndoAction::RemovePdf { project: pid, root, citekey: key, sha });
                }
            }
            Err(e) if e.kind == tw_core::ErrorKind::NotFound => {
                // Not under its key: renamed (still in the library) or gone for good.
                // Only a paper not found in a project that can be read counts as gone.
                let c2 = c.clone();
                let key2 = key.clone();
                let root2 = root.clone();
                let found = blocking(move || {
                    // The project folder itself must be reachable and readable; a missing
                    // papers folder alone would look like an empty library.
                    let _ = std::fs::read_dir(&root2)?;
                    let svc = LibraryService::new(&root2);
                    svc.papers()?;
                    find_contribution_paper(&svc, &c2, &key2)
                })
                .await;
                match found {
                    Ok(Some(_)) => {
                        refuse_action(state, inbox, item, base, RENAMED_MESSAGE, w);
                        return;
                    }
                    Ok(None) => continue,
                    Err(_) => {
                        refuse_action(state, inbox, item, base, UNDO_UNREADABLE, w);
                        return;
                    }
                }
            }
            Err(_) => {
                refuse_action(state, inbox, item, base, UNDO_UNREADABLE, w);
                return;
            }
        }
    }

    for action in actions {
        match action {
            UndoAction::RemovePaper { project, root, citekey } => {
                if let Err(e) = crate::services::library::remove(state, project, vec![citekey.clone()]).await {
                    // Deleted meanwhile in a readable project counts as gone; any other
                    // error (trash refused, files locked) keeps the item for a later try.
                    let gone = if e.kind == tw_core::ErrorKind::NotFound {
                        let root = root.clone();
                        blocking(move || {
                            let _ = std::fs::read_dir(&root)?;
                            LibraryService::new(&root).papers()?;
                            Ok(true)
                        })
                        .await
                        .unwrap_or(false)
                    } else {
                        false
                    };
                    if !gone {
                        tracing::warn!(error = %e, citekey = %citekey, "browser undo: paper could not be removed");
                        refuse_action(state, inbox, item, base.clone(), UNDO_REMOVE_PAPER_FAILED, w);
                        return;
                    }
                }
            }
            UndoAction::RemovePdf { project, root, citekey, sha } => {
                let root2 = root.clone();
                let key2 = citekey.clone();
                let sha2 = sha.clone();
                let moved = blocking(move || -> AppResult<bool> {
                    let svc = LibraryService::new(&root2);
                    let mut paper = svc.paper(&key2)?;
                    if !paper.attachments.iter().any(|a| a.sha == sha2) {
                        return Ok(false);
                    }
                    let used_elsewhere =
                        svc.papers()?.iter().any(|p| p.citekey != key2 && p.attachments.iter().any(|a| a.sha == sha2));
                    if !used_elsewhere {
                        let src = svc.pdf_path(&sha2);
                        if src.is_file() {
                            // Same trash as LibraryService::remove, never a hard delete.
                            // Move it before saving the paper so a refused trash leaves the
                            // paper untouched and the record can be retried.
                            let token = ulid::Ulid::new().to_string();
                            let dir = root2.join(".thesis/library/trash").join(&token).join("pdf");
                            std::fs::create_dir_all(&dir)?;
                            fsutil::rename(&src, dir.join(format!("{sha2}.pdf")))?;
                        }
                    }
                    let was_primary = paper.attachments.iter().any(|a| a.primary && a.sha == sha2);
                    paper.attachments.retain(|a| a.sha != sha2);
                    if was_primary && let Some(first) = paper.attachments.first_mut() {
                        first.primary = true;
                    }
                    svc.save(&paper)?;
                    Ok(true)
                })
                .await;
                match moved {
                    Ok(true) => {
                        let ctx = crate::services::library_index::Ctx::from_state(state);
                        crate::services::library::changed(
                            &ctx,
                            project,
                            &root,
                            Kind::Updated,
                            vec![citekey.clone()],
                            false,
                        )
                        .await;
                        crate::services::library_index::spawn_fulltext(&ctx, project, root);
                    }
                    Ok(false) => {}
                    Err(e) => {
                        tracing::warn!(error = %e, citekey = %citekey, "browser undo: PDF could not be removed");
                        refuse_action(state, inbox, item, base.clone(), UNDO_REMOVE_PDF_FAILED, w);
                        return;
                    }
                }
            }
        }
    }
    remove_record(&data, item);
    let mut st = base.unwrap_or_else(|| ItemState::new(item, Phase::Done));
    st.item = item.to_string();
    st.phase = Phase::Done;
    st.outcome = Some(Outcome::Undone);
    st.message = None;
    write_state(state, inbox, &st);
    finish(inbox, &w.id);
}

// ── Move ───────────────────────────────────────────────────────────────────

struct MoveCopy {
    key: String,
    created: bool,
    /// sha16 of a PDF this move gave to an existing target paper.
    pdf_added: Option<String>,
}

fn moved_state(item: &str, summary: &ProjectSummary, paper: &PaperFile, outcome: Outcome) -> ItemState {
    let mut st = ItemState::new(item, Phase::Done);
    st.outcome = Some(outcome);
    st.project = Some(PanelProject { id: summary.id.to_string(), title: summary.title.clone() });
    st.citekey = Some(paper.citekey.clone());
    st.title = nonempty(&paper.title);
    st.authors_short = nonempty(&dto::authors_short(&paper.authors));
    st.year = paper.year;
    st.entry = if entry_present(paper) { Part::Ok } else { Part::Missing };
    st.pdf = if paper.primary_pdf().is_some() { Part::Ok } else { Part::Missing };
    st.message = (paper.needs_review && entry_present(paper)).then(|| CHECK_DETAILS.to_string());
    st
}

fn carry_attachment_fields(svc: &LibraryService, citekey: &str, old: &library::model::Attachment) -> AppResult<()> {
    svc.update(citekey, |p| {
        if let Some(att) = p.primary_pdf_mut() {
            let sha = att.sha.clone();
            *att = old.clone();
            att.sha = sha;
            att.primary = true;
        }
        Ok(())
    })?;
    Ok(())
}

async fn process_move(state: &AppState, inbox: &Inbox, w: &Waiting, item: &str, target: &str) {
    let data = state.paths.data.clone();
    if !is_item_id(item) {
        finish(inbox, &w.id);
        return;
    }
    let mut ledger = load_record(&data, item);
    let base = inbox.result(item);
    let Some(to_summary) = target.trim().parse::<ProjectId>().ok().and_then(|id| active_project(state, id)) else {
        refuse_action(state, inbox, item, base, "Project not found.", w);
        return;
    };
    // A Move of a Save that waits offline only changes the Save's project; the Save
    // stays in the inbox and the Move answers waiting with the new project.
    let pending_saves = pending_waiting_saves(inbox, item, &w.id);
    if !pending_saves.is_empty() {
        let target_id = to_summary.id.to_string();
        for waiting in &pending_saves {
            let InboxRequest::Save(mut save) = waiting.request.clone() else { continue };
            save.project = Some(target_id.clone());
            let request = InboxRequest::Save(save);
            let path = inbox.folder().join(&waiting.id).join("request.json");
            let written = serde_json::to_vec_pretty(&request)
                .map_err(|e| tw_core::AppError::internal(e.to_string()))
                .and_then(|bytes| fsutil::write_atomic(&path, &bytes).map_err(Into::into));
            if let Err(e) = written {
                tracing::warn!(error = %e, request = %waiting.id, "browser move: waiting save project not changed");
                refuse_action(state, inbox, item, base, MOVE_PROJECT_FAILED, w);
                return;
            }
        }
        let mut st = inbox
            .result(item)
            .filter(|s| s.phase == Phase::Waiting)
            .unwrap_or_else(|| ItemState::new(item, Phase::Waiting));
        st.item = item.to_string();
        st.phase = Phase::Waiting;
        st.outcome = None;
        st.project = Some(PanelProject { id: target_id, title: to_summary.title.clone() });
        st.message = None;
        write_state(state, inbox, &st);
        finish(inbox, &w.id);
        return;
    }
    let old = if let Some(rec) = ledger.as_ref() {
        rec.project.parse::<ProjectId>().ok().map(|p| (p, rec.citekey.clone()))
    } else {
        base.as_ref().and_then(|b| {
            let p = b.project.as_ref()?.id.parse::<ProjectId>().ok()?;
            let k = b.citekey.clone()?;
            Some((p, k))
        })
    };
    let Some((from_pid, from_key)) = old else {
        refuse_action(state, inbox, item, base, "Unknown item.", w);
        return;
    };
    if to_summary.id == from_pid {
        let root = to_summary.path.clone();
        let key = from_key.clone();
        let paper = blocking(move || Ok::<_, tw_core::AppError>(LibraryService::new(&root).paper(&key).ok()))
            .await
            .ok()
            .flatten();
        let st = match paper {
            Some(p) => moved_state(item, &to_summary, &p, Outcome::AlreadyThere),
            None => {
                let mut st = base.unwrap_or_else(|| ItemState::new(item, Phase::Done));
                st.phase = Phase::Done;
                st.outcome = Some(Outcome::AlreadyThere);
                st.project = Some(PanelProject { id: to_summary.id.to_string(), title: to_summary.title.clone() });
                st
            }
        };
        write_state(state, inbox, &st);
        finish(inbox, &w.id);
        return;
    }
    let Some(from_summary) = project_any(state, from_pid) else {
        refuse_action(state, inbox, item, base, "Paper not found.", w);
        return;
    };
    let from_root = from_summary.path.clone();
    let from_key_c = from_key.clone();
    let source = blocking(move || LibraryService::new(&from_root).paper(&from_key_c)).await;
    let Ok(source) = source else {
        // Source paper is not under its key. If it already lives in the target, finish there.
        let root = to_summary.path.clone();
        let key = from_key.clone();
        let target_paper = blocking(move || Ok::<_, tw_core::AppError>(LibraryService::new(&root).paper(&key).ok()))
            .await
            .ok()
            .flatten();
        let Some(target_paper) = target_paper else {
            refuse_action(state, inbox, item, base, "Paper not found.", w);
            return;
        };
        let record = ledger.get_or_insert_with(|| ItemRecord {
            item: item.to_string(),
            project: to_summary.id.to_string(),
            citekey: target_paper.citekey.clone(),
            contributions: Vec::new(),
        });
        record.project = to_summary.id.to_string();
        record.citekey = target_paper.citekey.clone();
        if let Err(e) = save_record(&data, record) {
            tracing::warn!(error = %e, "browser item record write failed");
        }
        let st = moved_state(item, &to_summary, &target_paper, Outcome::AlreadyThere);
        write_state(state, inbox, &st);
        finish(inbox, &w.id);
        return;
    };

    let has_work = paper_has_work(state, from_pid, &from_summary.path, &source).await;
    let pid_str = from_pid.to_string();
    let added_by_item = ledger.as_ref().is_some_and(|r| {
        r.contributions.iter().any(|c| c.project == pid_str && c.citekey == from_key && c.paper_added)
    });
    // Only a paper this item added, still untouched, leaves the old project.
    let remove_source = added_by_item && !has_work;

    let from_root = from_summary.path.clone();
    let to_root = to_summary.path.clone();
    let old_key = from_key.clone();
    let now = state.now();
    let pattern = state.settings().citations.citekey_pattern;
    let copied = blocking(move || {
        let src = LibraryService::new(&from_root);
        let dst = LibraryService::new(&to_root);
        let mut paper = src.paper(&old_key)?;
        let primary = paper.primary_pdf().cloned();
        let primary_path = primary.as_ref().map(|a| src.pdf_path(&a.sha)).filter(|p| p.is_file());
        let others: Vec<_> = paper.attachments.iter().filter(|a| !a.primary).cloned().collect();
        // Collections and reading queue are per project; the paper travels as it is.
        paper.collections.clear();
        paper.reading.queue_position = None;
        paper.added = now;
        paper.attachments.clear();
        match dst.add_paper_with(paper, primary_path.as_deref(), &pattern)? {
            Added::Added { citekey } => {
                if let Some(old) = &primary {
                    carry_attachment_fields(&dst, &citekey, old)?;
                }
                for a in others {
                    let path = src.pdf_path(&a.sha);
                    if path.is_file() {
                        dst.store_pdf(&path)?;
                        dst.update(&citekey, |p| {
                            p.attachments.push(a.clone());
                            Ok(())
                        })?;
                    }
                }
                Ok(MoveCopy { key: citekey, created: true, pdf_added: None })
            }
            Added::Duplicate { citekey } => {
                let mut pdf_added = None;
                if let (Some(att), Some(path)) = (&primary, &primary_path) {
                    let target = dst.paper(&citekey)?;
                    if target.primary_pdf().is_none()
                        && let PdfJoin::Added { sha } =
                            dst.add_pdf_to_paper(&citekey, path, att.source_url.clone(), att.file_name.clone())?
                    {
                        carry_attachment_fields(&dst, &citekey, att)?;
                        pdf_added = Some(sha);
                    }
                }
                Ok(MoveCopy { key: citekey, created: false, pdf_added })
            }
        }
    })
    .await;

    let Ok(copied) = copied else {
        refuse_action(state, inbox, item, base, "Paper not found.", w);
        return;
    };

    if remove_source && let Err(e) = crate::services::library::remove(state, from_pid, vec![from_key.clone()]).await {
        tracing::warn!(error = %e, "browser move: paper could not be removed from the old project");
    }
    let record = ledger.get_or_insert_with(|| ItemRecord {
        item: item.to_string(),
        project: to_summary.id.to_string(),
        citekey: copied.key.clone(),
        contributions: Vec::new(),
    });
    let from_p = from_pid.to_string();
    let to_p = to_summary.id.to_string();
    if remove_source {
        if copied.created {
            for c in record.contributions.iter_mut() {
                if c.project == from_p && c.citekey == from_key {
                    c.project = to_p.clone();
                    c.citekey = copied.key.clone();
                }
            }
        } else {
            // The target already had the paper; the copy this item added in the source is gone.
            record.contributions.retain(|c| !(c.project == from_p && c.citekey == from_key));
        }
    }
    // A copy we made in the target and a PDF we gave to an existing target are ours
    // to undo, even when the old paper stays where it was.
    if copied.created && !remove_source {
        merge_record_contribution(
            record,
            &to_p,
            &BrowserContribution { citekey: copied.key.clone(), paper_added: true, pdf_added: None },
        );
    }
    if !copied.created
        && let Some(sha) = copied.pdf_added.clone()
    {
        merge_record_contribution(
            record,
            &to_p,
            &BrowserContribution { citekey: copied.key.clone(), paper_added: false, pdf_added: Some(sha) },
        );
    }
    record.project = to_p;
    record.citekey = copied.key.clone();
    enrich_record_identities(state, &to_summary.path, record).await;
    if let Err(e) = save_record(&data, record) {
        tracing::warn!(error = %e, "browser item record write failed");
    }

    if copied.created {
        if let Err(e) = crate::services::library::papers_added(state, to_summary.id, vec![copied.key.clone()]).await {
            tracing::warn!(error = %e, "browser move: target index update failed");
        }
    } else if copied.pdf_added.is_some() {
        let ctx = crate::services::library_index::Ctx::from_state(state);
        crate::services::library::changed(
            &ctx,
            to_summary.id,
            &to_summary.path,
            Kind::Updated,
            vec![copied.key.clone()],
            false,
        )
        .await;
        crate::services::library_index::spawn_fulltext(&ctx, to_summary.id, to_summary.path.clone());
    }
    let root = to_summary.path.clone();
    let key = copied.key.clone();
    let paper = blocking(move || LibraryService::new(&root).paper(&key)).await.unwrap_or(source);
    let outcome = if copied.created { Outcome::Added } else { Outcome::AlreadyThere };
    let mut st = moved_state(item, &to_summary, &paper, outcome);
    if !remove_source {
        st.message = Some(BOTH_PROJECTS_MESSAGE.to_string());
    }
    write_state(state, inbox, &st);
    finish(inbox, &w.id);
}

// ── Show ───────────────────────────────────────────────────────────────────

fn process_show(state: &AppState, _w: &Waiting, item: Option<&str>) {
    let data = state.paths.data.clone();
    let (project, citekey) = if let Some(item) = item {
        if let Some(rec) = load_record(&data, item) {
            (Some(rec.project), Some(rec.citekey))
        } else if let Some(res) = Inbox::new(&data).result(item) {
            (res.project.map(|p| p.id), res.citekey)
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };
    let project = project.or_else(|| app_facts(state).project);
    let citekey = citekey.filter(|k| !k.is_empty());
    #[cfg(test)]
    state.browser_inbox.shows.lock().expect("shows lock").push((project.clone().unwrap_or_default(), citekey.clone()));
    let Some(app) = state.browser_inbox.app.lock().expect("app lock").clone() else { return };
    if let Some(project) = project.filter(|p| !p.is_empty())
        && let Err(e) = (BrowserShowPaper { project_id: project, citekey }).emit(&app)
    {
        tracing::warn!(error = %e, "browser show-paper event failed");
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use browser::protocol::{PagePaper, PagePdf};
    use chrono::Utc;
    use library::import::browser::ENTRY_NOT_CHANGED;
    use library::import::resolve::Endpoints;
    use library::model::{Highlight, HighlightColor, HighlightKind, PaperFile};
    use serde_json::json;
    use tw_core::Paths;
    use tw_core::project::ProjectStatus;
    use wiremock::matchers::{path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::cli::Cli;
    use crate::events::{FsChanged, LibraryChanged, ResearchEvent, VcsStatus};
    use crate::state::Notifier;

    #[derive(Default)]
    struct Events {
        library: Mutex<Vec<LibraryChanged>>,
    }

    impl Notifier for Events {
        fn projects_changed(&self) {}
        fn fs_changed(&self, _: FsChanged) {}
        fn vcs_status(&self, _: VcsStatus) {}
        fn research_event(&self, e: ResearchEvent) {
            if let ResearchEvent::LibraryChanged(c) = e {
                self.library.lock().unwrap().push(c);
            }
        }
    }

    struct Demo {
        _tmp: tempfile::TempDir,
        state: AppState,
        id: ProjectId,
        root: PathBuf,
        seminar: ProjectId,
        seminar_root: PathBuf,
        events: Arc<Events>,
        server: MockServer,
    }

    fn fx(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/../../fixtures/http/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// A PDF whose first page says what a real paper's does (title, authors, stamp).
    fn paper_pdf(title: &str, authors: &str, stamp: &str, variant: &str) -> Vec<u8> {
        use tw_demo::research::pdf::{Block, Page, Run, build, layout};
        let page = Page {
            blocks: vec![
                Block::Header(stamp.to_string()),
                Block::Title(title.to_string()),
                Block::Centered(authors.to_string()),
                Block::Heading("Abstract".into()),
                Block::Para(vec![Run::plain(format!(
                    "We study {variant}. Language models are evaluated on many tasks."
                ))]),
            ],
        };
        let (streams, _) = layout(&[page]);
        build(&streams, title, authors)
    }

    fn pdfium() -> bool {
        pdf::PdfEngine::global().library_path().is_some()
    }

    fn endpoints(base: &str) -> Endpoints {
        Endpoints {
            crossref: base.into(),
            arxiv: base.into(),
            semantic_scholar: base.into(),
            unpaywall: base.into(),
            arxiv_pdf: base.into(),
        }
    }

    fn separate_json() -> String {
        json!({
            "status": "ok",
            "message": {
                "type": "journal-article",
                "title": ["A Separate Paper"],
                "DOI": "10.9999/separate0001",
                "author": [{"given": "Tess", "family": "Tester"}],
                "issued": {"date-parts": [[2024]]},
                "container-title": ["Journal of Tests"]
            }
        })
        .to_string()
    }

    fn slow_json(n: usize) -> String {
        json!({
            "status": "ok",
            "message": {
                "type": "journal-article",
                "title": [format!("{} Slow Paper", ["Alpha", "Beta", "Gamma", "Delta"][n - 1])],
                "DOI": format!("10.9999/slow000{n}"),
                "author": [{"given": "Sam", "family": "Sloane"}],
                "issued": {"date-parts": [[2025]]},
                "container-title": ["Journal of Slow Tests"]
            }
        })
        .to_string()
    }

    async fn mount(server: &MockServer) {
        let xml = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/atom+xml");
        let json = |rel: &str| ResponseTemplate::new(200).set_body_raw(fx(rel), "application/json");
        for (id, file) in [
            ("9912.11370", "arxiv/toolwright.xml"),
            ("9912.26101", "arxiv/published-doi.xml"),
            ("9912.10274", "arxiv/dps.xml"),
            ("9912.10000", "arxiv/grounded.xml"),
        ] {
            Mock::given(path("/api/query")).and(query_param("id_list", id)).respond_with(xml(file)).mount(server).await;
        }
        Mock::given(path("/works/10.5555/2026.4444"))
            .respond_with(json("crossref/work-harbor.json"))
            .mount(server)
            .await;
        Mock::given(path("/works/10.5555/2020.1857")).respond_with(json("crossref/work-dps.json")).mount(server).await;
        Mock::given(path("/works/10.9999/separate0001"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(separate_json(), "application/json"))
            .mount(server)
            .await;
        for n in 1..=4 {
            Mock::given(path(format!("/works/10.9999/slow000{n}")))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_raw(slow_json(n), "application/json")
                        .set_delay(Duration::from_secs(2)),
                )
                .mount(server)
                .await;
        }
        Mock::given(path("/works")).respond_with(json("crossref/search-dps.json")).mount(server).await;
        Mock::given(path("/graph/v1/paper/search"))
            .respond_with(json("semanticscholar/search-toolwright.json"))
            .mount(server)
            .await;
        let harbor_pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "harbor",
        );
        Mock::given(path("/pdf/9912.26101"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(harbor_pdf))
            .mount(server)
            .await;
    }

    async fn demo() -> Demo {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let store = store::Store::open(&paths.db()).unwrap();
        let report = tw_demo::seed(&paths, &store).unwrap();
        let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
        let seminar: ProjectId = tw_demo::SEMINAR_PAPER_ID.parse().unwrap();
        let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
        let seminar_root = report.projects.iter().find(|(p, _)| *p == seminar).unwrap().1.clone();
        let state = AppState::new(Cli::default(), paths, store).unwrap();
        let events = Arc::new(Events::default());
        state.set_notifier(events.clone());
        let server = MockServer::start().await;
        mount(&server).await;
        *state.import.endpoints.lock().unwrap() = Some(endpoints(&server.uri()));
        Demo { _tmp: tmp, state, id, root, seminar, seminar_root, events, server }
    }

    fn inbox_of(d: &Demo) -> Inbox {
        Inbox::new(&d.state.paths.data)
    }

    fn item() -> String {
        ulid::Ulid::new().to_string()
    }

    fn page(title: &str, authors: &[&str], year: Option<i32>, doi: Option<&str>, arxiv: Option<&str>) -> PagePaper {
        PagePaper {
            url: "https://example.org/paper".into(),
            title: Some(title.into()),
            authors: authors.iter().map(|a| a.to_string()).collect(),
            year,
            doi: doi.map(str::to_string),
            arxiv: arxiv.map(str::to_string),
            venue: None,
        }
    }

    fn page_pdf(bytes: &[u8]) -> PagePdf {
        PagePdf {
            file_name: Some("paper.pdf".into()),
            source_url: Some("https://example.org/paper.pdf".into()),
            bytes: bytes.len() as u32,
        }
    }

    fn save(
        item: &str,
        project: Option<&str>,
        page: Option<PagePaper>,
        pasted: Option<&str>,
        pdf: Option<PagePdf>,
    ) -> SaveRequest {
        SaveRequest {
            item: item.into(),
            project: project.map(str::to_string),
            page,
            pasted: pasted.map(str::to_string),
            pdf,
        }
    }

    fn submit(inbox: &Inbox, req: SaveRequest, pdf: Option<&[u8]>) -> String {
        let staged = pdf.map(|bytes| {
            let dir = inbox.stage().unwrap();
            std::fs::write(dir.join("paper.pdf"), bytes).unwrap();
            dir
        });
        inbox.submit(&InboxRequest::Save(Box::new(req)), staged).unwrap()
    }

    fn submit_req(inbox: &Inbox, req: InboxRequest) -> String {
        inbox.submit(&req, None).unwrap()
    }

    async fn run(d: &Demo) {
        tick(&d.state, true, false).await;
    }

    fn result(d: &Demo, item: &str) -> ItemState {
        inbox_of(d).result(item).expect("item result")
    }

    fn paper_count(root: &Path) -> usize {
        LibraryService::new(root).papers().unwrap().len()
    }

    fn manual_paper(root: &Path, key: &str, title: &str, doi: Option<&str>, year: Option<i32>, family: &str) {
        let svc = LibraryService::new(root);
        let mut p = PaperFile::new(key, Utc::now());
        p.title = title.into();
        p.authors = vec![library::Author { family: family.into(), given: None }];
        p.year = year;
        p.doi = doi.map(str::to_string);
        svc.save(&p).unwrap();
    }

    #[tokio::test]
    async fn page_save_writes_working_then_done_and_attaches_pdf() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "harbor",
        );
        let before = paper_count(&d.root);
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    None,
                    Some("9912.26101"),
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;

        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.entry, Part::Ok);
        assert_eq!(res.pdf, Part::Ok);
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(res.title.as_deref(), Some("HARBOR: External State for Frozen Long-Context Models"));
        assert_eq!(res.authors_short.as_deref(), Some("Northcott, Lindqvist, Quarles"));
        assert_eq!(res.year, Some(2026));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.id.to_string().as_str()));
        assert_eq!(res.message, None);

        let history = d.state.browser_inbox.history.lock().unwrap().clone();
        let working = history.iter().find(|s| s.item == id && s.phase == Phase::Working).expect("working write");
        assert_eq!(working.entry, Part::Ok);
        assert_eq!(working.pdf, Part::Pending);
        assert_eq!(working.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(working.title.as_deref(), Some("HARBOR: External State for Frozen Long-Context Models"));
        let working_at = history.iter().position(|s| s.item == id && s.phase == Phase::Working).unwrap();
        let done_at = history.iter().position(|s| s.item == id && s.phase == Phase::Done).unwrap();
        assert!(working_at < done_at, "working comes before done");

        assert!(inbox.waiting().is_empty(), "request folder was removed");
        assert!(inbox.result(&id).is_some(), "result file is on disk");
        let ledger = load_record(&d.state.paths.data, &id).expect("item record survived");
        assert_eq!(ledger.project, d.id.to_string());
        assert_eq!(ledger.citekey, "northcott2026harbor");
        assert_eq!(ledger.contributions.len(), 1);
        assert!(ledger.contributions[0].paper_added);
        assert!(ledger.contributions[0].pdf_added.is_some());

        let svc = LibraryService::new(&d.root);
        let paper = svc.paper("northcott2026harbor").unwrap();
        assert_eq!(paper.attachments.len(), 1);
        assert!(svc.pdf_path(&paper.attachments[0].sha).is_file());
        assert_eq!(paper.attachments[0].source_url.as_deref(), Some("https://example.org/paper.pdf"));
        assert_eq!(paper.attachments[0].file_name.as_deref(), Some("paper.pdf"));
        assert!(paper.collections.iter().any(|c| c == "to-read"), "{:?}", paper.collections);
        assert_eq!(paper_count(&d.root), before + 1);
        assert!(d.state.library.is_fresh(d.id, "northcott2026harbor"));
        assert!(
            d.events
                .library
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.kind == Kind::Added && c.citekeys.iter().any(|k| k == "northcott2026harbor"))
        );
    }

    #[tokio::test]
    async fn page_own_data_is_check_details_and_pasted_bibtex_is_as_is() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let bib_item = item();
        submit(
            &inbox,
            save(
                &bib_item,
                None,
                None,
                Some(
                    "@article{doe2024new, title={A New Paper on Retrieval}, author={Doe, Jane}, journal={J}, year={2024}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let res = result(&d, &bib_item);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.entry, Part::Ok);
        assert_eq!(res.pdf, Part::Missing);
        assert_eq!(res.citekey.as_deref(), Some("doe2024new"));
        assert_eq!(res.message, None);
        let paper = LibraryService::new(&d.root).paper("doe2024new").unwrap();
        assert_eq!(paper.title, "A New Paper on Retrieval");
        assert!(!paper.needs_review);

        let page_item = item();
        submit(
            &inbox,
            save(
                &page_item,
                None,
                Some(page("A Page Paper About Retrieval", &["Doe, Jane"], Some(2020), None, None)),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        let res = result(&d, &page_item);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.entry, Part::Ok);
        assert_eq!(res.pdf, Part::Missing);
        assert_eq!(res.message.as_deref(), Some("Check details"));
        let key = res.citekey.clone().unwrap();
        let paper = LibraryService::new(&d.root).paper(&key).unwrap();
        assert!(paper.needs_review);
        assert_eq!(paper.authors[0].family, "Doe");
        assert_eq!(paper.year, Some(2020));
        assert_eq!(paper_count(&d.root), before + 2);

        // Only a title: saved, but nobody claims that there is BibTeX.
        let title_item = item();
        submit(
            &inbox,
            save(&title_item, None, Some(page("What Is Teaching Good For?", &[], None, None, None)), None, None),
            None,
        );
        run(&d).await;
        let res = result(&d, &title_item);
        assert_eq!((res.outcome, res.entry), (Some(Outcome::Added), Part::Missing));
        assert_eq!(res.message, None);
        assert!(LibraryService::new(&d.root).paper(&res.citekey.unwrap()).unwrap().needs_review);
    }

    #[tokio::test]
    async fn pdf_and_bibtex_work_in_both_orders() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);

        // BibTeX first, PDF later.
        let a = item();
        let bib =
            "@article{doe2024order, title={Ordered Retrieval Study}, author={Doe, Jane}, journal={J}, year={2024}}";
        submit(&inbox, save(&a, None, None, Some(bib), None), None);
        run(&d).await;
        let first = result(&d, &a);
        assert_eq!((first.outcome, first.entry, first.pdf), (Some(Outcome::Added), Part::Ok, Part::Missing));
        let pdf = paper_pdf("Ordered Retrieval Study", "Jane Doe", "", "ordered");
        submit(&inbox, save(&a, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let later = result(&d, &a);
        assert_eq!(later.outcome, Some(Outcome::PdfAdded));
        assert_eq!(later.citekey.as_deref(), Some("doe2024order"));
        assert_eq!((later.entry, later.pdf), (Part::Ok, Part::Ok));
        let paper = LibraryService::new(&d.root).paper("doe2024order").unwrap();
        assert_eq!(paper.attachments.len(), 1);
        assert_eq!(paper_count(&d.root), before + 1);

        // PDF first, BibTeX later fills an uncertain entry on the same paper.
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text half");
            return;
        }
        let b = item();
        let pdf = paper_pdf("Unseen Handmade Study", "Zed Zephyr", "", "unseen");
        submit(&inbox, save(&b, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let first = result(&d, &b);
        assert_eq!(first.outcome, Some(Outcome::Added));
        // Title and author without a year is no entry yet: the panel asks for the BibTeX.
        assert_eq!(first.message, None);
        let key = first.citekey.clone().unwrap();
        assert_eq!((first.entry, first.pdf), (Part::Missing, Part::Ok));
        submit(
            &inbox,
            save(
                &b,
                None,
                None,
                Some(
                    "@article{zephyr2025unseen, title={Unseen Handmade Study Fixed}, author={Zephyr, Zed}, journal={J}, year={2025}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let later = result(&d, &b);
        assert_eq!(later.citekey.as_deref(), Some(key.as_str()), "same paper");
        assert_eq!(later.title.as_deref(), Some("Unseen Handmade Study Fixed"));
        assert_eq!(later.year, Some(2025));
        assert_eq!(later.message, None);
        assert_eq!((later.entry, later.pdf), (Part::Ok, Part::Ok));
        let paper = LibraryService::new(&d.root).paper(&key).unwrap();
        assert_eq!(paper.title, "Unseen Handmade Study Fixed");
        assert_eq!(paper.year, Some(2025));
        assert!(!paper.needs_review);
        assert_eq!(paper.attachments.len(), 1);
        assert_eq!(paper_count(&d.root), before + 2, "no second paper for the same item");
    }

    #[tokio::test]
    async fn existing_paper_without_pdf_gets_pdf_and_with_pdf_is_unchanged() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        manual_paper(
            &d.root,
            "khan2018manual",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let before = paper_count(&d.root);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "harbor",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::PdfAdded));
        assert_eq!(res.citekey.as_deref(), Some("khan2018manual"));
        assert_eq!((res.entry, res.pdf), (Part::Ok, Part::Ok));
        let paper = LibraryService::new(&d.root).paper("khan2018manual").unwrap();
        assert_eq!(paper.attachments.len(), 1);
        assert_eq!(paper_count(&d.root), before, "no paper was added");

        let before = paper_count(&d.root);
        let seeded = LibraryService::new(&d.root).paper("ballard2020twotower").unwrap();
        let seeded_sha = seeded.attachments[0].sha.clone();
        let id2 = item();
        let pdf2 = paper_pdf(
            "Two-Tower Models for Open-Domain Passage Search",
            "Rosa Ballard",
            "arXiv:9912.10274v3 [cs.CL]",
            "other",
        );
        submit(
            &inbox,
            save(
                &id2,
                None,
                Some(page(
                    "Two-Tower Models for Open-Domain Passage Search",
                    &["Rosa Ballard"],
                    Some(2020),
                    Some("10.5555/2020.1857"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf2)),
            ),
            Some(&pdf2),
        );
        run(&d).await;
        let res = result(&d, &id2);
        assert_eq!(res.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(res.citekey.as_deref(), Some("ballard2020twotower"));
        assert_eq!((res.entry, res.pdf), (Part::Ok, Part::Ok));
        let after = LibraryService::new(&d.root).paper("ballard2020twotower").unwrap();
        assert_eq!(after.attachments.len(), 1);
        assert_eq!(after.attachments[0].sha, seeded_sha, "nothing was replaced");
        assert_eq!(paper_count(&d.root), before);
    }

    #[tokio::test]
    async fn pdf_with_another_doi_becomes_its_own_paper_and_undo_removes_both() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text test");
            return;
        }
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let id = item();
        let pdf = paper_pdf("A Separate Paper", "Tess Tester", "doi:10.9999/separate0001", "separate");
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(res.message.as_deref(), Some("This PDF belongs to a different paper."));
        assert_eq!((res.entry, res.pdf), (Part::Ok, Part::Missing));
        let svc = LibraryService::new(&d.root);
        let main = svc.paper("northcott2026harbor").unwrap();
        assert!(main.attachments.is_empty(), "PDF did not join the entry's paper");
        let extra = svc.paper("tester2024separate").unwrap();
        assert_eq!(extra.title, "A Separate Paper");
        assert_eq!(extra.attachments.len(), 1);
        assert_eq!(paper_count(&d.root), before + 2);
        let ledger = load_record(&d.state.paths.data, &id).unwrap();
        assert_eq!(ledger.contributions.iter().filter(|c| c.paper_added).count(), 2);
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));
        assert!(svc.paper("northcott2026harbor").is_err());
        assert!(svc.paper("tester2024separate").is_err());
        assert_eq!(paper_count(&d.root), before);
    }

    #[tokio::test]
    async fn offline_waits_without_writing_page_data_then_retries() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints("http://127.0.0.1:9"));
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        let wait = result(&d, &id);
        assert_eq!(wait.phase, Phase::Waiting);
        assert_eq!((wait.entry, wait.pdf), (Part::Pending, Part::Pending));
        assert_eq!(paper_count(&d.root), before, "page data is not written offline");
        assert_eq!(inbox.waiting().len(), 1, "request stays in the inbox");
        assert!(inbox.result(&id).is_some(), "waiting state is visible");

        *d.state.import.endpoints.lock().unwrap() = Some(endpoints(&d.server.uri()));
        run(&d).await;
        let done = result(&d, &id);
        assert_eq!(done.phase, Phase::Done);
        assert_eq!(done.outcome, Some(Outcome::Added));
        assert_eq!(done.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(paper_count(&d.root), before + 1);
        assert!(inbox.waiting().is_empty());
    }

    #[tokio::test]
    async fn closed_app_request_is_added_once_on_the_next_start() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let id = item();
        // The helper wrote the request while no app was processing the inbox.
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                None,
            ),
            None,
        );
        assert_eq!(inbox.waiting().len(), 1);
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Added));
        assert_eq!(paper_count(&d.root), before + 1);
        // Another start: the request is gone, nothing is added twice.
        run(&d).await;
        assert_eq!(paper_count(&d.root), before + 1);
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Added));
    }

    #[tokio::test]
    async fn crash_midway_never_makes_a_second_paper() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        // First attempt wrote the paper, then the app crashed before the result file.
        manual_paper(
            &d.root,
            "northcott2026harbor",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let before = paper_count(&d.root);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "harbor",
        );
        let req = save(
            &id,
            None,
            Some(page(
                "HARBOR: External State for Frozen Long-Context Models",
                &["Yara Northcott"],
                Some(2026),
                Some("10.5555/2026.4444"),
                None,
            )),
            None,
            Some(page_pdf(&pdf)),
        );
        submit(&inbox, req.clone(), Some(&pdf));
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::PdfAdded));
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(paper_count(&d.root), before, "no second paper after the crash");
        assert_eq!(LibraryService::new(&d.root).paper("northcott2026harbor").unwrap().attachments.len(), 1);
        // The result was lost in the crash too: the same request again stays one paper.
        std::fs::remove_file(Inbox::new(&d.state.paths.data).root().join("results").join(format!("{id}.json")))
            .unwrap();
        submit(&inbox, req, Some(&pdf));
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(paper_count(&d.root), before);
    }

    #[tokio::test]
    async fn undo_removes_paper_or_only_pdf_and_deleted_papers_can_be_added_again() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "harbor",
        );
        let req = save(
            &id,
            None,
            Some(page(
                "HARBOR: External State for Frozen Long-Context Models",
                &["Yara Northcott"],
                Some(2026),
                Some("10.5555/2026.4444"),
                None,
            )),
            None,
            Some(page_pdf(&pdf)),
        );
        submit(&inbox, req.clone(), Some(&pdf));
        run(&d).await;
        assert_eq!(paper_count(&d.root), before + 1);
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        let undone = result(&d, &id);
        assert_eq!(undone.phase, Phase::Done);
        assert_eq!(undone.outcome, Some(Outcome::Undone));
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_err());
        assert_eq!(paper_count(&d.root), before);
        assert!(load_record(&d.state.paths.data, &id).is_none());

        // Saving the same item again adds it again.
        submit(&inbox, req.clone(), Some(&pdf));
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Added));
        assert_eq!(paper_count(&d.root), before + 1);
        // Deleting the paper by hand and saving the same item adds it again too.
        crate::services::library::remove(&d.state, d.id, vec!["northcott2026harbor".into()]).await.unwrap();
        assert_eq!(paper_count(&d.root), before);
        submit(&inbox, req, Some(&pdf));
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Added));
        assert_eq!(paper_count(&d.root), before + 1);

        // A PDF added to a paper that was there before: undo removes only the PDF.
        manual_paper(
            &d.root,
            "khan2018undo",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let id2 = item();
        let pdf2 = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "undo-pdf",
        );
        submit(
            &inbox,
            save(
                &id2,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf2)),
            ),
            Some(&pdf2),
        );
        run(&d).await;
        let res = result(&d, &id2);
        // The seeded copy already exists, so drop its PDF first to test pdf-added.
        assert_eq!(res.citekey.as_deref(), Some("khan2018undo"));
        let svc = LibraryService::new(&d.root);
        assert_eq!(res.outcome, Some(Outcome::PdfAdded));
        let sha = svc.paper("khan2018undo").unwrap().attachments[0].sha.clone();
        assert!(svc.pdf_path(&sha).is_file());
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id2).outcome, Some(Outcome::Undone));
        let paper = svc.paper("khan2018undo").unwrap();
        assert!(paper.attachments.is_empty(), "only the added PDF was removed");
        assert!(!svc.pdf_path(&sha).is_file(), "unused stored PDF was cleaned up");
    }

    #[tokio::test]
    async fn move_moves_between_typst_and_latex_and_already_there() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "move",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_ok());
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_err());
        let moved = LibraryService::new(&d.seminar_root).paper("northcott2026harbor").unwrap();
        assert_eq!(moved.attachments.len(), 1);
        assert!(LibraryService::new(&d.seminar_root).pdf_path(&moved.attachments[0].sha).is_file());
        let ledger = load_record(&d.state.paths.data, &id).unwrap();
        assert_eq!(ledger.project, d.seminar.to_string());
        // Undo after the move removes the paper from its new project.
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert!(LibraryService::new(&d.seminar_root).paper("northcott2026harbor").is_err());

        // Target already has the paper: outcome already-there, source copy removed.
        let id2 = item();
        submit(
            &inbox,
            save(
                &id2,
                None,
                None,
                Some("@article{doe2024move, title={A Move Study}, author={Doe, Jane}, journal={J}, year={2024}}"),
                None,
            ),
            None,
        );
        run(&d).await;
        assert!(LibraryService::new(&d.root).paper("doe2024move").is_ok());
        manual_paper(&d.seminar_root, "doe2024move", "A Move Study", None, Some(2024), "Doe");
        submit_req(&inbox, InboxRequest::Move { item: id2.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let res = result(&d, &id2);
        assert_eq!(res.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(res.citekey.as_deref(), Some("doe2024move"));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert!(LibraryService::new(&d.root).paper("doe2024move").is_err());
        assert!(LibraryService::new(&d.seminar_root).paper("doe2024move").is_ok());
    }

    #[tokio::test]
    async fn free_search_runs_without_browser_pdf_and_bad_requests_fail() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    None,
                    Some("9912.26101"),
                )),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!((res.entry, res.pdf), (Part::Ok, Part::Ok));
        let paper = LibraryService::new(&d.root).paper("northcott2026harbor").unwrap();
        assert_eq!(paper.attachments.len(), 1);
        assert!(paper.attachments[0].source_url.as_deref().unwrap().ends_with("/pdf/9912.26101"));
        assert_eq!(paper_count(&d.root), before + 1);

        // Unknown project fails cleanly.
        let bad_project = item();
        submit(
            &inbox,
            save(
                &bad_project,
                Some(&ulid::Ulid::new().to_string()),
                Some(page("Another Paper About Retrieval", &["Doe, Jane"], Some(2024), None, None)),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        let failed = result(&d, &bad_project);
        assert_eq!(failed.phase, Phase::Failed);
        assert_eq!(failed.message.as_deref(), Some("Project not found."));
        assert_eq!(paper_count(&d.root), before + 1);
        assert!(inbox.waiting().is_empty());

        // Not a PDF fails cleanly.
        let bad_pdf = item();
        let bytes = b"<html>not a pdf</html>";
        submit(&inbox, save(&bad_pdf, None, None, None, Some(page_pdf(bytes))), Some(bytes));
        run(&d).await;
        let failed = result(&d, &bad_pdf);
        assert_eq!(failed.phase, Phase::Failed);
        assert_eq!(failed.message.as_deref(), Some("This file is not a PDF."));
        assert_eq!(paper_count(&d.root), before + 1);
    }

    #[tokio::test]
    async fn restart_keeps_item_for_pdf_later_and_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let make = || {
            let store = store::Store::open(&paths.db()).unwrap();
            tw_demo::seed_if_needed(&paths, &store).unwrap().unwrap()
        };
        let report = make();
        let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
        let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
        let server = MockServer::start().await;
        mount(&server).await;

        let item_id = item();
        let pdf = paper_pdf("Ordered Retrieval Study", "Jane Doe", "", "restart");
        let bib =
            "@article{doe2024restart, title={Ordered Retrieval Study}, author={Doe, Jane}, journal={J}, year={2024}}";
        {
            let store = store::Store::open(&paths.db()).unwrap();
            let state = AppState::new(Cli::default(), paths.clone(), store).unwrap();
            state.set_notifier(Arc::new(Events::default()));
            *state.import.endpoints.lock().unwrap() = Some(endpoints(&server.uri()));
            let inbox = Inbox::new(&state.paths.data);
            submit(&inbox, save(&item_id, None, None, Some(bib), None), None);
            tick(&state, true, false).await;
            let res = inbox.result(&item_id).unwrap();
            assert_eq!(res.outcome, Some(Outcome::Added));
            assert_eq!(res.pdf, Part::Missing);
        }
        // Restart: the paper exists (with no PDF) and the item record still knows it.
        {
            let store = store::Store::open(&paths.db()).unwrap();
            let state = AppState::new(Cli::default(), paths.clone(), store).unwrap();
            state.set_notifier(Arc::new(Events::default()));
            *state.import.endpoints.lock().unwrap() = Some(endpoints(&server.uri()));
            let inbox = Inbox::new(&state.paths.data);
            submit(&inbox, save(&item_id, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
            tick(&state, true, false).await;
            let res = inbox.result(&item_id).unwrap();
            assert_eq!(res.outcome, Some(Outcome::PdfAdded));
            assert_eq!(res.citekey.as_deref(), Some("doe2024restart"));
            assert_eq!(res.pdf, Part::Ok);
            assert_eq!(LibraryService::new(&root).paper("doe2024restart").unwrap().attachments.len(), 1);
        }
        // Restart again, then undo: the item's paper (and not the seeded ones) is removed.
        {
            let store = store::Store::open(&paths.db()).unwrap();
            let state = AppState::new(Cli::default(), paths.clone(), store).unwrap();
            state.set_notifier(Arc::new(Events::default()));
            let inbox = Inbox::new(&state.paths.data);
            let before = LibraryService::new(&root).papers().unwrap().len();
            submit_req(&inbox, InboxRequest::Undo { item: item_id.clone() });
            tick(&state, true, false).await;
            assert_eq!(inbox.result(&item_id).unwrap().outcome, Some(Outcome::Undone));
            assert!(LibraryService::new(&root).paper("doe2024restart").is_err());
            assert_eq!(LibraryService::new(&root).papers().unwrap().len(), before - 1);
        }
    }

    #[tokio::test]
    async fn undo_cancels_save_that_waits_offline() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints("http://127.0.0.1:9"));
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        assert_eq!(result(&d, &id).phase, Phase::Waiting);
        assert_eq!(inbox.waiting().len(), 1, "the offline Save waits in the inbox");

        // Undo cancels that waiting Save: both leave the inbox, nothing reaches the library.
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        tick(&d.state, false, false).await;
        assert!(inbox.waiting().is_empty(), "Save and Undo left the inbox");
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Undone));
        assert_eq!(paper_count(&d.root), before, "nothing was added to the library");
        assert!(load_record(&d.state.paths.data, &id).is_none());

        // Network is back: nothing is added later.
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints(&d.server.uri()));
        run(&d).await;
        assert_eq!(paper_count(&d.root), before);
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_err());
    }

    #[tokio::test]
    async fn entry_missing_pdf_then_bibtex_fills_it() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text test");
            return;
        }
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf("", "", "", "nothing");
        submit(&inbox, save(&id, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let first = result(&d, &id);
        assert_eq!(first.phase, Phase::Done);
        assert_eq!(first.outcome, Some(Outcome::Added));
        assert_eq!(first.entry, Part::Missing, "PDF without metadata has an entry missing");
        assert_eq!(first.pdf, Part::Ok);
        assert_eq!(first.title, None);
        let key = first.citekey.clone().unwrap();
        assert!(LibraryService::new(&d.root).paper(&key).is_ok());
        let count = paper_count(&d.root);

        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{zephyr2025filled, title={Filled In Later}, author={Zephyr, Zed}, journal={J}, year={2025}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let done = result(&d, &id);
        assert_eq!(done.citekey.as_deref(), Some(key.as_str()));
        assert_eq!(done.title.as_deref(), Some("Filled In Later"));
        assert_eq!(done.year, Some(2025));
        assert_eq!(done.entry, Part::Ok);
        assert_eq!(done.pdf, Part::Ok);
        assert_eq!(done.message, None);
        let paper = LibraryService::new(&d.root).paper(&key).unwrap();
        assert_eq!(paper.title, "Filled In Later");
        assert_eq!(paper.attachments.len(), 1);
        assert_eq!(paper_count(&d.root), count, "same paper got the entry");
    }

    fn old_ulid(ms_ago: u64, random: u128) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        ulid::Ulid::from_parts(now.saturating_sub(ms_ago), random).to_string()
    }

    fn submit_show_at(inbox: &Inbox, id: &str) {
        let fresh = submit_req(inbox, InboxRequest::Show { item: None });
        tw_core::fsutil::rename(inbox.folder().join(&fresh), inbox.folder().join(id)).unwrap();
    }

    fn add_highlight(root: &Path, key: &str) {
        let svc = LibraryService::new(root);
        svc.update(key, |p| {
            p.highlights.push(Highlight {
                id: ulid::Ulid::new().to_string(),
                color: HighlightColor::Yellow,
                kind: HighlightKind::Text,
                page: 0,
                created: Utc::now(),
                edited: None,
                text: "worked with".into(),
                rects: vec![[0.0, 0.0, 1.0, 1.0]],
                anchor: None,
                section: None,
                note: None,
                used_in: Vec::new(),
                not_found: false,
            });
            Ok(())
        })
        .unwrap();
    }

    fn trash_has_pdf(root: &Path, sha: &str) -> bool {
        std::fs::read_dir(root.join(".thesis/library/trash"))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.path().join("pdf").join(format!("{sha}.pdf")).is_file())
    }

    #[tokio::test]
    async fn show_finishes_once_skips_stale_and_runs_startup_old_show() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        submit_req(&inbox, InboxRequest::Show { item: None });
        tick(&d.state, true, false).await;
        assert!(inbox.waiting().is_empty(), "show request is finished");
        let shows = d.state.browser_inbox.shows.lock().unwrap().clone();
        assert_eq!(shows.len(), 1);
        assert_eq!(shows[0].0, d.id.to_string());
        tick(&d.state, true, false).await;
        assert_eq!(d.state.browser_inbox.shows.lock().unwrap().len(), 1, "show never repeats");

        // A show older than 60 s that arrives while the app runs is dropped.
        submit_show_at(&inbox, &old_ulid(120_000, 11));
        tick(&d.state, true, false).await;
        assert!(inbox.waiting().is_empty());
        assert_eq!(d.state.browser_inbox.shows.lock().unwrap().len(), 1, "stale show dropped");

        // An old show that waited at the start (it started the app) runs once.
        submit_show_at(&inbox, &old_ulid(120_000, 12));
        tick(&d.state, true, true).await;
        assert!(inbox.waiting().is_empty());
        assert_eq!(d.state.browser_inbox.shows.lock().unwrap().len(), 2, "startup show ran once");
        tick(&d.state, true, false).await;
        assert_eq!(d.state.browser_inbox.shows.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn inbox_watcher_wakes_on_new_request_and_fallback_poll_is_two_seconds() {
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path());
        let wake = Arc::new(Notify::new());
        assert!(watch_inbox(&inbox.folder(), wake.clone()).is_err(), "missing folder cannot be watched");
        std::fs::create_dir_all(inbox.folder()).unwrap();
        let _watcher = watch_inbox(&inbox.folder(), wake.clone()).unwrap();
        tokio::time::sleep(Duration::from_millis(80)).await;
        inbox.submit(&InboxRequest::Show { item: None }, None).unwrap();
        tokio::time::timeout(Duration::from_secs(3), wake.notified()).await.expect("watcher wakes the worker");
        assert_eq!(FALLBACK_POLL, Duration::from_secs(2));
    }

    #[test]
    fn clean_data_removes_old_results_and_item_records() {
        let tmp = tempfile::tempdir().unwrap();
        let inbox = Inbox::new(tmp.path());
        let item = item();
        inbox.write_result(&ItemState::new(&item, Phase::Done)).unwrap();
        let record = ItemRecord {
            item: item.clone(),
            project: "01JC8ZK6Q3MZ2T5YH0A1B2C3D1".into(),
            citekey: "old2020paper".into(),
            contributions: Vec::new(),
        };
        save_record(tmp.path(), &record).unwrap();
        let old = SystemTime::now() - ITEMS_KEPT - Duration::from_secs(3600);
        for path in [inbox.root().join("results").join(format!("{item}.json")), record_path(tmp.path(), &item).unwrap()]
        {
            let f = std::fs::File::options().write(true).open(&path).unwrap();
            f.set_times(std::fs::FileTimes::new().set_modified(old).set_accessed(old)).unwrap();
        }
        clean_data(tmp.path());
        assert!(inbox.result(&item).is_none(), "old result removed");
        assert!(load_record(tmp.path(), &item).is_none(), "old item record removed");
    }

    #[tokio::test]
    async fn failed_move_keeps_saved_result_done() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        let saved = result(&d, &id);
        assert_eq!((saved.phase, saved.outcome), (Phase::Done, Some(Outcome::Added)));
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: ulid::Ulid::new().to_string() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done, "failed move keeps the saved result");
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.citekey, saved.citekey);
        assert_eq!(res.project, saved.project);
        assert_eq!(res.message.as_deref(), Some("Project not found."));
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_ok());

        // Unknown item with no result is still a failed result.
        let unknown = item();
        submit_req(&inbox, InboxRequest::Move { item: unknown.clone(), project: ulid::Ulid::new().to_string() });
        run(&d).await;
        assert_eq!(result(&d, &unknown).phase, Phase::Failed);
    }

    #[tokio::test]
    async fn opening_two_projects_in_turn_updates_state_json() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        sync_facts(&d.state);
        crate::services::projects::open(&d.state, d.id).await.unwrap();
        assert_eq!(inbox.facts().project.as_deref(), Some(d.id.to_string().as_str()));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        crate::services::projects::open(&d.state, d.seminar).await.unwrap();
        let facts = inbox.facts();
        assert_eq!(facts.project.as_deref(), Some(d.seminar.to_string().as_str()), "project opened last");
        assert_eq!(facts.projects[0].id, d.seminar.to_string());
    }

    #[tokio::test]
    async fn state_file_is_written_at_start_and_on_projects_changed_only() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        assert!(!inbox.root().join("state.json").is_file());
        sync_facts(&d.state); // what start does
        let facts = inbox.facts();
        let ids: Vec<&str> = facts.projects.iter().map(|p| p.id.as_str()).collect();
        assert!(ids.contains(&d.id.to_string().as_str()), "Typst project listed");
        assert!(ids.contains(&d.seminar.to_string().as_str()), "LaTeX project listed");
        assert!(!ids.contains(&"01JC8ZK6Q3MZ2T5YH0A1B2C3D8"), "archived project hidden");
        assert_eq!(facts.projects[0].id, d.id.to_string(), "last opened first");
        assert_eq!(facts.project.as_deref(), Some(d.id.to_string().as_str()));

        // A store change alone (no projects_changed, no timer) leaves state.json alone.
        let later = chrono::DateTime::parse_from_rfc3339("2026-12-02T10:00:00Z").unwrap().with_timezone(&chrono::Utc);
        d.state.store.touch_project(d.seminar, later).unwrap();
        assert_eq!(inbox.facts().project.as_deref(), Some(d.id.to_string().as_str()));

        // Opening a project / changing projects sends projects_changed: state.json is rewritten.
        d.state.projects_changed();
        let facts = inbox.facts();
        assert_eq!(facts.project.as_deref(), Some(d.seminar.to_string().as_str()));
        assert_eq!(facts.projects[0].id, d.seminar.to_string());
        d.state.store.set_project_status(d.id, ProjectStatus::Archived).unwrap();
        d.state.projects_changed();
        let facts = inbox.facts();
        assert!(!facts.projects.iter().any(|p| p.id == d.id.to_string()), "archived project removed");
        assert!(inbox.root().starts_with(&d.state.paths.data), "demo worlds use the demo data folder");
    }

    #[tokio::test]
    async fn move_copies_and_leaves_source_when_item_did_not_add_paper() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        manual_paper(
            &d.root,
            "harbor2026copied",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "copy",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::PdfAdded));
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert_eq!(res.message.as_deref(), Some(BOTH_PROJECTS_MESSAGE));
        assert!(LibraryService::new(&d.root).paper("harbor2026copied").is_ok(), "old paper left alone");
        let target = LibraryService::new(&d.seminar_root).paper("harbor2026copied").unwrap();
        assert_eq!(target.attachments.len(), 1);
        let ledger = load_record(&d.state.paths.data, &id).unwrap();
        assert!(
            ledger
                .contributions
                .iter()
                .any(|c| c.project == d.seminar.to_string() && c.citekey == "harbor2026copied" && c.paper_added),
            "made copy recorded: {:?}",
            ledger.contributions
        );
        // Undo removes both the made copy and the PDF added to the old paper.
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));
        assert!(LibraryService::new(&d.seminar_root).paper("harbor2026copied").is_err(), "copy undone");
        let source = LibraryService::new(&d.root).paper("harbor2026copied").unwrap();
        assert!(source.attachments.is_empty(), "added PDF undone too");
    }

    #[tokio::test]
    async fn move_with_work_leaves_source_and_message_says_both_projects() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "work",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        add_highlight(&d.root, "northcott2026harbor");
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message.as_deref(), Some(BOTH_PROJECTS_MESSAGE));
        let source = LibraryService::new(&d.root).paper("northcott2026harbor").unwrap();
        assert_eq!(source.highlights.len(), 1, "worked-on source stays");
        let target = LibraryService::new(&d.seminar_root).paper("northcott2026harbor").unwrap();
        assert_eq!(target.attachments.len(), 1, "target copy gets the PDF");
    }

    #[tokio::test]
    async fn move_gives_missing_pdf_to_existing_target_and_removes_untouched_source() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        manual_paper(
            &d.seminar_root,
            "target2025manual",
            "Target Paper Without Pdf",
            Some("10.5555/2025.7777"),
            Some(2025),
            "Doe",
        );
        let id = item();
        let pdf = paper_pdf("Target Paper Without Pdf", "Jane Doe", "", "target");
        let bib = "@article{doe2025target, title={Target Paper Without Pdf}, author={Doe, Jane}, journal={J}, year={2025}, doi={10.5555/2025.7777}}";
        submit(&inbox, save(&id, None, None, Some(bib), Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        assert!(LibraryService::new(&d.root).paper("doe2025target").is_ok());
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(res.citekey.as_deref(), Some("target2025manual"));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert!(LibraryService::new(&d.root).paper("doe2025target").is_err(), "untouched source removed");
        let target = LibraryService::new(&d.seminar_root).paper("target2025manual").unwrap();
        assert_eq!(target.attachments.len(), 1, "existing target got the PDF");
        let ledger = load_record(&d.state.paths.data, &id).unwrap();
        assert!(
            ledger.contributions.iter().any(|c| c.project == d.seminar.to_string()
                && c.citekey == "target2025manual"
                && !c.paper_added
                && c.pdf_added.is_some()),
            "PDF given to existing target recorded: {:?}",
            ledger.contributions
        );
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));
        let target = LibraryService::new(&d.seminar_root).paper("target2025manual").unwrap();
        assert!(target.attachments.is_empty(), "PDF given to target undone; target paper stays");
    }

    #[tokio::test]
    async fn undo_refuses_work_and_moves_pdf_to_trash() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "undo-work",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        add_highlight(&d.root, "northcott2026harbor");
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done, "saved result stays done");
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.id.to_string().as_str()));
        assert_eq!(res.message.as_deref(), Some(WORKED_MESSAGE));
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_ok(), "paper with work kept");
        assert!(load_record(&d.state.paths.data, &id).is_some(), "record kept after refused undo");

        // A PDF added to a paper with a highlight: undo refuses; after clearing it, PDF goes to trash.
        manual_paper(
            &d.root,
            "harbor2026pdftrash",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let id2 = item();
        let pdf2 = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "trash-pdf",
        );
        submit(
            &inbox,
            save(
                &id2,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf2)),
            ),
            Some(&pdf2),
        );
        run(&d).await;
        assert_eq!(result(&d, &id2).outcome, Some(Outcome::PdfAdded));
        add_highlight(&d.root, "harbor2026pdftrash");
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        let refused = result(&d, &id2);
        assert_eq!(refused.phase, Phase::Done);
        assert_eq!(refused.outcome, Some(Outcome::PdfAdded));
        assert_eq!(refused.citekey.as_deref(), Some("harbor2026pdftrash"));
        assert_eq!(refused.message.as_deref(), Some(WORKED_MESSAGE));
        let svc = LibraryService::new(&d.root);
        let sha = svc.paper("harbor2026pdftrash").unwrap().attachments[0].sha.clone();
        assert!(svc.pdf_path(&sha).is_file(), "PDF with highlights stays");
        svc.update("harbor2026pdftrash", |p| {
            p.highlights.clear();
            Ok(())
        })
        .unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id2).outcome, Some(Outcome::Undone));
        assert!(svc.paper("harbor2026pdftrash").unwrap().attachments.is_empty());
        assert!(!svc.pdf_path(&sha).is_file());
        assert!(trash_has_pdf(&d.root, &sha), "removed PDF goes to the same trash as papers");
    }

    #[tokio::test]
    async fn undo_fails_without_record_or_when_renamed_and_succeeds_when_deleted() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        // Renamed paper: failed with a clear message; not removed.
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some("@article{doe2024renamed, title={A Rename Study}, author={Doe, Jane}, journal={J}, year={2024}}"),
                None,
            ),
            None,
        );
        run(&d).await;
        LibraryService::new(&d.root).rename("doe2024renamed", "doe2024renamednow").unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message.as_deref(), Some(RENAMED_MESSAGE));
        assert!(LibraryService::new(&d.root).paper("doe2024renamednow").is_ok());
        // Deleted completely: nothing left to remove, so undone.
        crate::services::library::remove(&d.state, d.id, vec!["doe2024renamednow".into()]).await.unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));

        // No record any more: failed, paper stays.
        let id2 = item();
        submit(
            &inbox,
            save(
                &id2,
                None,
                None,
                Some("@article{doe2024norecord, title={A Record Study}, author={Doe, Jane}, journal={J}, year={2024}}"),
                None,
            ),
            None,
        );
        run(&d).await;
        remove_record(&d.state.paths.data, &id2);
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        let res = result(&d, &id2);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message.as_deref(), Some(NO_RECORD_MESSAGE));
        assert!(LibraryService::new(&d.root).paper("doe2024norecord").is_ok());

        // No saved result at all: only then is it a failed result.
        let unknown = item();
        submit_req(&inbox, InboxRequest::Undo { item: unknown.clone() });
        run(&d).await;
        let res = result(&d, &unknown);
        assert_eq!(res.phase, Phase::Failed);
        assert_eq!(res.message.as_deref(), Some(NO_RECORD_MESSAGE));
    }

    #[tokio::test]
    async fn pasted_bibtex_replaces_entry_of_item_paper_but_not_existing_paper() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{seed2025good, title={A Good Entry Paper}, author={Doe, Jane}, journal={J}, year={2025}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Added));
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{changed2025key, title={A Replaced Entry Paper}, author={Roe, Richard}, journal={K}, year={2026}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added), "item added the paper: keep Added so Undo stays");
        assert_eq!(res.citekey.as_deref(), Some("seed2025good"), "cite key stays");
        assert_eq!(res.title.as_deref(), Some("A Replaced Entry Paper"));
        assert_eq!(res.year, Some(2026));
        assert_eq!(res.message, None);
        let paper = LibraryService::new(&d.root).paper("seed2025good").unwrap();
        assert_eq!(paper.title, "A Replaced Entry Paper");
        assert_eq!(paper.authors[0].family, "Roe");

        // Several entries pasted on a known item paper: first replaces the BibTeX, note says so.
        let two = "@article{more2024one, title={First Of Two Papers}, author={Doe, Jane}, journal={J}, year={2024}}\n@article{more2024two, title={Second Of Two Papers}, author={Roe, Richard}, journal={J}, year={2024}}";
        submit(&inbox, save(&id, None, None, Some(two), None), None);
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.citekey.as_deref(), Some("seed2025good"));
        assert_eq!(res.title.as_deref(), Some("First Of Two Papers"));
        assert_eq!(res.message.as_deref(), Some("Only the first of 2 BibTeX entries was added."));
        assert_eq!(LibraryService::new(&d.root).paper("seed2025good").unwrap().title, "First Of Two Papers");

        // Paper that was there before: nothing replaced, clear message.
        manual_paper(
            &d.root,
            "harbor2026manual",
            "Manual Harbor Title",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let id2 = item();
        submit(
            &inbox,
            save(
                &id2,
                None,
                None,
                Some(
                    "@article{pasted2026harbor, title={Pasted Harbor Title}, author={Northcott, Yara}, journal={Array}, year={2026}, doi={10.5555/2026.4444}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let res = result(&d, &id2);
        assert_eq!(res.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(res.citekey.as_deref(), Some("harbor2026manual"));
        assert_eq!(res.title.as_deref(), Some("Manual Harbor Title"));
        assert_eq!(res.message.as_deref(), Some(ENTRY_NOT_CHANGED));
        assert_eq!(LibraryService::new(&d.root).paper("harbor2026manual").unwrap().title, "Manual Harbor Title");
    }

    #[tokio::test]
    async fn doi_conflict_allows_same_title_and_blocks_other_paper() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text test");
            return;
        }
        let d = demo().await;
        let inbox = inbox_of(&d);
        // PDF has another DOI in its header but contains the paper's title: no conflict.
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "doi:10.9999/separate0001",
            "same-title",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message, None);
        assert_eq!(res.citekey.as_deref(), Some("northcott2026harbor"));
        assert_eq!(res.pdf, Part::Ok);
        assert_eq!(LibraryService::new(&d.root).paper("northcott2026harbor").unwrap().attachments.len(), 1);
        assert!(LibraryService::new(&d.root).paper("tester2024separate").is_err());
    }

    #[tokio::test]
    async fn arxiv_mismatch_without_agreeing_doi_or_title_is_conflict() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text test");
            return;
        }
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf =
            paper_pdf("A Totally Different Work", "Some Other Author", "arXiv:9912.11370v1 [cs.CL]", "arxiv-other");
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    None,
                    Some("9912.26101"),
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.message.as_deref(), Some(library::import::browser::DIFFERENT_PAPER));
        assert_eq!(res.pdf, Part::Missing, "mismatched PDF did not join");
    }

    #[tokio::test]
    async fn same_metadata_less_pdf_dropped_twice_adds_one_paper_using_sha16() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping PDF text test");
            return;
        }
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let pdf = paper_pdf("", "", "", "nothing");
        let first = item();
        submit(&inbox, save(&first, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let res = result(&d, &first);
        assert_eq!(res.outcome, Some(Outcome::Added));
        let key = res.citekey.clone().unwrap();
        let second = item();
        submit(&inbox, save(&second, None, None, None, Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let res2 = result(&d, &second);
        assert_eq!(res2.outcome, Some(Outcome::AlreadyThere));
        assert_eq!(res2.citekey.as_deref(), Some(key.as_str()));
        assert_eq!(paper_count(&d.root), before + 1, "PDF hash found the existing paper");
        assert_eq!(LibraryService::new(&d.root).paper(&key).unwrap().attachments.len(), 1);
    }

    #[tokio::test]
    async fn slow_saves_run_three_at_once_and_do_not_block_undo_or_show() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        // Item C: quick paper to undo while slow saves are running.
        let c = item();
        submit(
            &inbox,
            save(
                &c,
                None,
                None,
                Some("@article{doe2024quick, title={A Quick Paper}, author={Doe, Jane}, journal={J}, year={2024}}"),
                None,
            ),
            None,
        );
        run(&d).await;
        assert!(LibraryService::new(&d.root).paper("doe2024quick").is_ok());

        let mut slow_items = Vec::new();
        for n in 1..=4 {
            let id = item();
            slow_items.push(id.clone());
            submit(
                &inbox,
                save(
                    &id,
                    None,
                    Some(page(
                        &format!("{} Slow Paper", ["Alpha", "Beta", "Gamma", "Delta"][n - 1]),
                        &["Sam Sloane"],
                        Some(2025),
                        Some(&format!("10.9999/slow000{n}")),
                        None,
                    )),
                    None,
                    None,
                ),
                None,
            );
        }
        submit_req(&inbox, InboxRequest::Undo { item: c.clone() });
        submit_req(&inbox, InboxRequest::Show { item: None });

        let tick_fut = tick(&d.state, true, false);
        tokio::pin!(tick_fut);
        // No clock: the undo only has to be done before the slow saves are.
        loop {
            tokio::select! {
                _ = &mut tick_fut => panic!("slow saves finished before undo was checked"),
                _ = tokio::time::sleep(Duration::from_millis(10)) => {
                    let undone = inbox.result(&c).is_some_and(|r| r.outcome == Some(Outcome::Undone));
                    if undone {
                        let shows = d.state.browser_inbox.shows.lock().unwrap().len();
                        assert_eq!(shows, 1, "show ran at once while saves were slow");
                        for id in &slow_items {
                            if let Some(res) = inbox.result(id) {
                                assert_ne!(res.phase, Phase::Done, "slow saves are still in flight");
                            }
                        }
                        break;
                    }
                }
            }
        }
        tokio::time::timeout(Duration::from_secs(60), &mut tick_fut).await.expect("slow saves finished");
        let max = d.state.browser_inbox.max_saves.load(Ordering::SeqCst);
        assert!(max <= 3, "at most 3 saves at once, saw {max}");
        assert_eq!(max, 3, "different items ran together");
        let before_slow = paper_count(&d.root);
        for id in &slow_items {
            let res = result(&d, id);
            assert_eq!(res.phase, Phase::Done, "{res:?}");
            assert_eq!(res.outcome, Some(Outcome::Added));
        }
        assert!(paper_count(&d.root) >= before_slow);
        assert!(inbox.waiting().is_empty());
    }

    #[tokio::test]
    async fn move_changes_project_of_save_that_waits_offline() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints("http://127.0.0.1:9"));
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                None,
            ),
            None,
        );
        run(&d).await;
        assert_eq!(result(&d, &id).phase, Phase::Waiting);
        assert_eq!(inbox.waiting().len(), 1);

        // Move of the waiting Save changes its project and answers waiting with it.
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        tick(&d.state, false, false).await;
        let waiting = inbox.waiting();
        assert_eq!(waiting.len(), 1, "the Save stays in the inbox");
        match &waiting[0].request {
            InboxRequest::Save(save) => {
                assert_eq!(save.project.as_deref(), Some(d.seminar.to_string().as_str()));
            }
            other => panic!("expected Save, got {other:?}"),
        }
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Waiting);
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert_eq!(paper_count(&d.root), before);

        // When the network is back the Save adds the paper in the new project.
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints(&d.server.uri()));
        run(&d).await;
        assert!(inbox.waiting().is_empty());
        let res = result(&d, &id);
        assert_eq!((res.phase, res.outcome), (Phase::Done, Some(Outcome::Added)));
        assert_eq!(res.project.as_ref().map(|p| p.id.as_str()), Some(d.seminar.to_string().as_str()));
        assert!(LibraryService::new(&d.seminar_root).paper("northcott2026harbor").is_ok());
        assert!(LibraryService::new(&d.root).paper("northcott2026harbor").is_err());
        assert_eq!(paper_count(&d.root), before);
    }

    #[tokio::test]
    async fn undo_refuses_when_project_cannot_be_read_and_retries_later() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{doe2024unreadable, title={An Unreadable Project Study}, author={Doe, Jane}, journal={J}, year={2024}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        assert!(LibraryService::new(&d.root).paper("doe2024unreadable").is_ok());
        // Point the project at a folder that is not reachable (as if unplugged or gone).
        let missing = d.root.with_file_name("masters-thesis-not-reachable");
        d.state.store.set_project_path(d.id, &missing).unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done, "saved result kept");
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message.as_deref(), Some(UNDO_UNREADABLE));
        assert!(load_record(&d.state.paths.data, &id).is_some(), "record kept for a later Undo");
        d.state.store.set_project_path(d.id, &d.root).unwrap();
        assert!(LibraryService::new(&d.root).paper("doe2024unreadable").is_ok());
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));
        assert!(LibraryService::new(&d.root).paper("doe2024unreadable").is_err());
        assert!(load_record(&d.state.paths.data, &id).is_none());
    }

    #[tokio::test]
    async fn undo_refuses_when_trash_refused_and_retries_later_for_paper_and_pdf() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{doe2024trash, title={A Trash Refused Study}, author={Doe, Jane}, journal={J}, year={2024}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        let trash = d.root.join(".thesis/library/trash");
        let _ = std::fs::remove_dir_all(&trash);
        std::fs::create_dir_all(trash.parent().unwrap()).unwrap();
        std::fs::write(&trash, "blocked").unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.message.as_deref(), Some(UNDO_REMOVE_PAPER_FAILED));
        assert!(load_record(&d.state.paths.data, &id).is_some(), "record stays for later");
        assert!(LibraryService::new(&d.root).paper("doe2024trash").is_ok());
        std::fs::remove_file(&trash).unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id).outcome, Some(Outcome::Undone));
        assert!(LibraryService::new(&d.root).paper("doe2024trash").is_err());

        // Same for removing only a PDF added by an item.
        manual_paper(
            &d.root,
            "harbor2026trashpdf",
            "HARBOR: External State for Frozen Long-Context Models",
            Some("10.5555/2026.4444"),
            Some(2026),
            "Northcott",
        );
        let id2 = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "trash-pdf-refused",
        );
        submit(
            &inbox,
            save(
                &id2,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        assert_eq!(result(&d, &id2).outcome, Some(Outcome::PdfAdded));
        let svc = LibraryService::new(&d.root);
        let sha = svc.paper("harbor2026trashpdf").unwrap().attachments[0].sha.clone();
        let _ = std::fs::remove_dir_all(&trash);
        std::fs::create_dir_all(trash.parent().unwrap()).unwrap();
        std::fs::write(&trash, "blocked").unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        let res = result(&d, &id2);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::PdfAdded));
        assert_eq!(res.message.as_deref(), Some(UNDO_REMOVE_PDF_FAILED));
        assert!(load_record(&d.state.paths.data, &id2).is_some(), "record stays for later");
        assert_eq!(svc.paper("harbor2026trashpdf").unwrap().attachments.len(), 1, "PDF attachment untouched");
        assert!(svc.pdf_path(&sha).is_file(), "PDF file untouched");
        std::fs::remove_file(&trash).unwrap();
        submit_req(&inbox, InboxRequest::Undo { item: id2.clone() });
        run(&d).await;
        assert_eq!(result(&d, &id2).outcome, Some(Outcome::Undone));
        assert!(svc.paper("harbor2026trashpdf").unwrap().attachments.is_empty());
        assert!(trash_has_pdf(&d.root, &sha));
    }

    #[tokio::test]
    async fn move_keeps_pdf_name_address_and_other_attachment_fields() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        let pdf = paper_pdf(
            "HARBOR: External State for Frozen Long-Context Models",
            "Yara Northcott",
            "arXiv:9912.26101v1 [cs.CL]",
            "move-fields",
        );
        submit(
            &inbox,
            save(
                &id,
                None,
                Some(page(
                    "HARBOR: External State for Frozen Long-Context Models",
                    &["Yara Northcott"],
                    Some(2026),
                    Some("10.5555/2026.4444"),
                    None,
                )),
                None,
                Some(page_pdf(&pdf)),
            ),
            Some(&pdf),
        );
        run(&d).await;
        let svc = LibraryService::new(&d.root);
        svc.update("northcott2026harbor", |p| {
            let att = p.primary_pdf_mut().unwrap();
            att.label = Some("arXiv v2".into());
            att.source_url = Some("https://example.org/orig.pdf".into());
            att.file_name = Some("harbor-orig.pdf".into());
            att.version_changed = true;
            att.pages = 9;
            Ok(())
        })
        .unwrap();
        let old = svc.paper("northcott2026harbor").unwrap().attachments[0].clone();
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        let moved = LibraryService::new(&d.seminar_root).paper("northcott2026harbor").unwrap();
        let att = moved.primary_pdf().unwrap();
        assert_eq!(att.file_name, old.file_name);
        assert_eq!(att.source_url, old.source_url);
        assert_eq!(att.label, old.label);
        assert_eq!(att.pages, old.pages);
        assert!(att.version_changed);
        assert_eq!(att.sha, old.sha);
    }

    #[tokio::test]
    async fn move_gives_existing_target_pdf_with_old_attachment_fields() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        manual_paper(
            &d.seminar_root,
            "target2025manual",
            "Target Paper Without Pdf",
            Some("10.5555/2025.7777"),
            Some(2025),
            "Doe",
        );
        let id = item();
        let pdf = paper_pdf("Target Paper Without Pdf", "Jane Doe", "", "target-fields");
        let bib = "@article{doe2025target, title={Target Paper Without Pdf}, author={Doe, Jane}, journal={J}, year={2025}, doi={10.5555/2025.7777}}";
        submit(&inbox, save(&id, None, None, Some(bib), Some(page_pdf(&pdf))), Some(&pdf));
        run(&d).await;
        let svc = LibraryService::new(&d.root);
        svc.update("doe2025target", |p| {
            let att = p.primary_pdf_mut().unwrap();
            att.label = Some("Publisher PDF".into());
            att.source_url = Some("https://example.org/target.pdf".into());
            att.file_name = Some("target-paper.pdf".into());
            att.pages = 12;
            Ok(())
        })
        .unwrap();
        let old = svc.paper("doe2025target").unwrap().attachments[0].clone();
        submit_req(&inbox, InboxRequest::Move { item: id.clone(), project: d.seminar.to_string() });
        run(&d).await;
        assert_eq!(result(&d, &id).citekey.as_deref(), Some("target2025manual"));
        let target = LibraryService::new(&d.seminar_root).paper("target2025manual").unwrap();
        let att = target.primary_pdf().unwrap();
        assert_eq!(att.file_name, old.file_name);
        assert_eq!(att.source_url, old.source_url);
        assert_eq!(att.label, old.label);
        assert_eq!(att.pages, old.pages);
    }

    #[tokio::test]
    async fn pasted_bibtex_many_entries_saves_first_and_says_how_many() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let before = paper_count(&d.root);
        let id = item();
        let bib = "@article{first2024one, title={First Paper About Retrieval}, author={Doe, Jane}, journal={J}, year={2024}}\n@article{second2024two, title={Second Paper About Retrieval}, author={Roe, Richard}, journal={J}, year={2024}}\n@article{third2024three, title={Third Paper About Retrieval}, author={Poe, Pat}, journal={J}, year={2024}}";
        submit(&inbox, save(&id, None, None, Some(bib), None), None);
        run(&d).await;
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Added));
        assert_eq!(res.citekey.as_deref(), Some("first2024one"));
        assert_eq!(res.message.as_deref(), Some("Only the first of 3 BibTeX entries was added."));
        let svc = LibraryService::new(&d.root);
        assert!(svc.paper("first2024one").is_ok());
        assert!(svc.paper("second2024two").is_err());
        assert!(svc.paper("third2024three").is_err());
        assert_eq!(paper_count(&d.root), before + 1);
    }

    #[tokio::test]
    async fn pasted_doi_or_title_that_finds_nothing_sets_message_on_known_paper() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        let id = item();
        submit(
            &inbox,
            save(
                &id,
                None,
                None,
                Some(
                    "@article{doe2024known, title={A Known Paper Study}, author={Doe, Jane}, journal={J}, year={2024}}",
                ),
                None,
            ),
            None,
        );
        run(&d).await;
        for query in ["10.9999/does-not-exist", "No Such Paper Anywhere In Fixtures"] {
            submit(&inbox, save(&id, None, None, Some(query), None), None);
            run(&d).await;
            let res = result(&d, &id);
            assert_eq!(res.phase, Phase::Done);
            assert_eq!(res.outcome, Some(Outcome::Added), "item added the paper");
            assert_eq!(res.citekey.as_deref(), Some("doe2024known"));
            assert_eq!(res.title.as_deref(), Some("A Known Paper Study"), "entry not changed");
            assert_eq!(res.message.as_deref(), Some(library::import::browser::PASTED_NOT_FOUND), "{query}");
        }
        assert_eq!(LibraryService::new(&d.root).paper("doe2024known").unwrap().title, "A Known Paper Study");
    }

    #[tokio::test]
    async fn unreadable_request_folder_is_kept_and_the_worker_tries_again() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        std::fs::create_dir_all(inbox.folder()).unwrap();
        let stuck = inbox.folder().join(item());
        std::fs::create_dir_all(stuck.join("request.json")).unwrap();
        let mut in_progress: HashSet<String> = HashSet::new();
        let mut tasks: FuturesUnordered<BoxFut<'_>> = FuturesUnordered::new();
        let saves = Arc::new(Semaphore::new(MAX_SAVES));
        let next = schedule(&d.state, &inbox, false, false, &mut in_progress, saves, &mut tasks);
        assert!(next.is_some(), "an I/O error asks for another wake without a new event");
        assert!(tasks.is_empty());
        assert!(stuck.join("request.json").is_dir(), "the folder is kept for another try");
        tick(&d.state, false, false).await;
        assert!(stuck.exists(), "still kept until it can be read");

        // Once the file can be read the next try handles it (no new folder event needed).
        std::fs::remove_dir(stuck.join("request.json")).unwrap();
        std::fs::write(stuck.join("request.json"), serde_json::to_vec(&InboxRequest::Show { item: None }).unwrap())
            .unwrap();
        tick(&d.state, false, false).await;
        assert!(!stuck.exists(), "request handled on the next try");
        assert_eq!(d.state.browser_inbox.shows.lock().unwrap().len(), 1);
    }
}
