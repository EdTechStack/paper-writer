//! Browser handover intake (Issue 14 §2; slice `intake`): holds the "app is running"
//! lock, keeps `<data>/browser/state.json` current (Typst and LaTeX projects, without
//! archived or missing ones, last opened first), turns inbox requests into library
//! papers with `results/<item>.json`, and remembers what an item added in
//! `items/<item>.json` so undo, move and "PDF comes later" survive a restart.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use browser::inbox::{AppFacts, Inbox, InboxRequest, Running, Waiting, is_item_id};
use browser::protocol::{ItemState, Outcome, PanelProject, Part, Phase, SaveRequest};
use library::dto;
use library::import::browser::{
    BrowserContribution, BrowserDone, BrowserItem, BrowserOutcome, BrowserPage, BrowserPaper, BrowserPdf,
    BrowserSaveResult, CHECK_DETAILS, entry_present,
};
use library::model::PaperFile;
use library::service::{Added, LibraryService};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_specta::Event;
use tw_core::fsutil;
use tw_core::project::ProjectSummary;
use tw_core::{AppResult, ProjectId};

use crate::commands::browser::BrowserShowPaper;
use crate::events::LibraryChangeKind as Kind;
use crate::services::blocking;
use crate::services::import::Env;
use crate::state::AppState;

const RETRY_EVERY: Duration = Duration::from_secs(30);
const POLL_EVERY: Duration = Duration::from_millis(120);
const CLEAN_EVERY: Duration = Duration::from_secs(60);
const ITEMS_KEPT: Duration = Duration::from_secs(7 * 24 * 3600);

/// Intake state on `AppState`: poll loop knobs, the running lock and the Tauri handle
/// for "Show in Paper Writer".
pub struct BrowserInbox {
    app: Mutex<Option<tauri::AppHandle>>,
    running: Mutex<Option<Running>>,
    started: AtomicBool,
    retry_at: Mutex<HashMap<String, Instant>>,
    last_clean: Mutex<Option<Instant>>,
    /// After an offline item waits this long before the next try (shorter in tests).
    pub(crate) retry_every: Mutex<Duration>,
    pub(crate) poll_every: Mutex<Duration>,
    #[cfg(test)]
    pub(crate) history: Mutex<Vec<ItemState>>,
}

impl Default for BrowserInbox {
    fn default() -> Self {
        BrowserInbox {
            app: Mutex::new(None),
            running: Mutex::new(None),
            started: AtomicBool::new(false),
            retry_at: Mutex::new(HashMap::new()),
            last_clean: Mutex::new(None),
            retry_every: Mutex::new(RETRY_EVERY),
            poll_every: Mutex::new(POLL_EVERY),
            #[cfg(test)]
            history: Mutex::new(Vec::new()),
        }
    }
}

impl BrowserInbox {
    pub fn set_app(&self, app: tauri::AppHandle) {
        *self.app.lock().expect("app lock") = Some(app);
    }

    /// Hold `<data>/browser/app.lock` while the app runs.
    pub fn hold(&self, data: &Path) -> AppResult<()> {
        let mut slot = self.running.lock().expect("running lock");
        if slot.is_none() {
            *slot = Some(Inbox::new(data).hold()?);
        }
        Ok(())
    }
}

/// After the first paint: hold the lock, take what waited, then watch the folder.
pub fn start(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    state.browser_inbox.set_app(app.clone());
    if let Err(e) = state.browser_inbox.hold(&state.paths.data) {
        tracing::warn!(error = %e, "browser inbox could not hold the running lock");
    }
    if state.browser_inbox.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        tick(&state, false).await;
        loop {
            let wait = *state.browser_inbox.poll_every.lock().expect("poll lock");
            tokio::time::sleep(wait).await;
            tick(&state, false).await;
        }
    });
}

async fn tick(state: &AppState, force: bool) {
    sync_facts(state);
    let data = state.paths.data.clone();
    let inbox = Inbox::new(&data);
    let clean = {
        let last = state.browser_inbox.last_clean.lock().expect("clean lock");
        last.is_none_or(|t| t.elapsed() >= CLEAN_EVERY)
    };
    if clean {
        inbox.clean(SystemTime::now());
        clean_items(&data, SystemTime::now());
        *state.browser_inbox.last_clean.lock().expect("clean lock") = Some(Instant::now());
    }
    process_waiting(state, &inbox, force).await;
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

fn sync_facts(state: &AppState) {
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

async fn process_waiting(state: &AppState, inbox: &Inbox, force: bool) {
    let waiting = inbox.waiting();
    let mut blocked: HashSet<String> = HashSet::new();
    for w in waiting {
        let item = item_of_request(&w.request).map(str::to_string);
        if let Some(item) = &item {
            if blocked.contains(item) {
                continue;
            }
            if !force {
                let due = state.browser_inbox.retry_at.lock().expect("retry lock").get(item).copied();
                if due.is_some_and(|t| Instant::now() < t) {
                    // The item's earlier request still waits: keep its later requests in order.
                    blocked.insert(item.clone());
                    continue;
                }
            }
        }
        let keep = process_request(state, inbox, &w).await;
        if let Some(item) = item {
            if keep {
                blocked.insert(item.clone());
                let wait = *state.browser_inbox.retry_every.lock().expect("retry lock");
                state.browser_inbox.retry_at.lock().expect("retry lock").insert(item, Instant::now() + wait);
            } else {
                state.browser_inbox.retry_at.lock().expect("retry lock").remove(&item);
            }
        }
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
            process_show(state, inbox, w, item.as_deref());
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
    if let Some(rec) = ledger.clone() {
        let pid = rec.project.parse::<ProjectId>().ok().and_then(|id| active_project(state, id));
        if let Some(summary) = pid {
            let root = summary.path.clone();
            let key = rec.citekey.clone();
            let exists = blocking(move || Ok(LibraryService::new(&root).paper(&key).is_ok())).await.unwrap_or(false);
            if exists {
                known_key = Some(rec.citekey.clone());
                chosen = Some(summary);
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
                    let msg = if requested.is_some() { "Project not found" } else { "No project yet" };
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
            write_failed(state, inbox, &item, Some(project), "This file is not a PDF");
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
    let result = pipeline.browser_save(&input, &opts, known_key.as_deref(), &mut on_paper).await;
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

// ── Undo ───────────────────────────────────────────────────────────────────

async fn process_undo(state: &AppState, inbox: &Inbox, w: &Waiting, item: &str) {
    let data = state.paths.data.clone();
    if !is_item_id(item) {
        finish(inbox, &w.id);
        return;
    }
    let base = inbox.result(item);
    if let Some(record) = load_record(&data, item) {
        for c in &record.contributions {
            let Ok(pid) = c.project.parse::<ProjectId>() else { continue };
            let Some(summary) = project_any(state, pid) else { continue };
            let root = summary.path.clone();
            if c.paper_added {
                if let Err(e) = crate::services::library::remove(state, pid, vec![c.citekey.clone()]).await {
                    tracing::debug!(error = %e, citekey = %c.citekey, "browser undo: paper already gone");
                }
            } else if let Some(sha) = c.pdf_added.clone() {
                let key = c.citekey.clone();
                let root2 = root.clone();
                let changed = blocking(move || {
                    let svc = LibraryService::new(&root2);
                    let Ok(mut paper) = svc.paper(&key) else { return Ok(false) };
                    let before = paper.attachments.len();
                    let mut was_primary = false;
                    paper.attachments.retain(|a| {
                        if a.sha == sha {
                            was_primary |= a.primary;
                            false
                        } else {
                            true
                        }
                    });
                    if paper.attachments.len() == before {
                        return Ok(false);
                    }
                    if was_primary && let Some(first) = paper.attachments.first_mut() {
                        first.primary = true;
                    }
                    svc.save(&paper)?;
                    let used = svc.papers()?.iter().any(|p| p.attachments.iter().any(|a| a.sha == sha));
                    if !used {
                        let _ = std::fs::remove_file(svc.pdf_path(&sha));
                    }
                    Ok(true)
                })
                .await;
                if matches!(changed, Ok(true)) {
                    let ctx = crate::services::library_index::Ctx::from_state(state);
                    crate::services::library::changed(&ctx, pid, &root, Kind::Updated, vec![c.citekey.clone()], false)
                        .await;
                }
            }
        }
        remove_record(&data, item);
    }
    let mut st = base.unwrap_or_else(|| ItemState::new(item, Phase::Done));
    st.item = item.to_string();
    st.phase = Phase::Done;
    st.outcome = Some(Outcome::Undone);
    st.message = None;
    write_state(state, inbox, &st);
    finish(inbox, &w.id);
}

// ── Move ───────────────────────────────────────────────────────────────────

enum Moved {
    Copied(String),
    AlreadyThere(String),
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

async fn process_move(state: &AppState, inbox: &Inbox, w: &Waiting, item: &str, target: &str) {
    let data = state.paths.data.clone();
    if !is_item_id(item) {
        finish(inbox, &w.id);
        return;
    }
    let mut ledger = load_record(&data, item);
    let base = inbox.result(item);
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
        write_failed(state, inbox, item, None, "Unknown item");
        finish(inbox, &w.id);
        return;
    };
    let Some(to_summary) = target.trim().parse::<ProjectId>().ok().and_then(|id| active_project(state, id)) else {
        write_failed(state, inbox, item, None, "Project not found");
        finish(inbox, &w.id);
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
        write_failed(state, inbox, item, None, "Paper not found");
        finish(inbox, &w.id);
        return;
    };
    let from_root = from_summary.path.clone();
    let from_key_c = from_key.clone();
    let source = blocking(move || Ok(LibraryService::new(&from_root).paper(&from_key_c).ok())).await.ok().flatten();
    let Some(source) = source else {
        let root = to_summary.path.clone();
        let key = from_key.clone();
        let target_paper = blocking(move || Ok(LibraryService::new(&root).paper(&key).ok())).await.ok().flatten();
        let Some(target_paper) = target_paper else {
            write_failed(state, inbox, item, None, "Paper not found");
            finish(inbox, &w.id);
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

    let from_root = from_summary.path.clone();
    let to_root = to_summary.path.clone();
    let old_key = from_key.clone();
    let now = state.now();
    let pattern = state.settings().citations.citekey_pattern;
    let moved = blocking(move || {
        let src = LibraryService::new(&from_root);
        let dst = LibraryService::new(&to_root);
        let mut paper = src.paper(&old_key)?;
        let pdf = paper.primary_pdf().map(|a| src.pdf_path(&a.sha)).filter(|p| p.is_file());
        let others: Vec<_> = paper.attachments.iter().filter(|a| !a.primary).cloned().collect();
        // Collections and reading queue are per project; the paper travels as it is.
        paper.collections.clear();
        paper.reading.queue_position = None;
        paper.added = now;
        paper.attachments.clear();
        match dst.add_paper_with(paper, pdf.as_deref(), &pattern)? {
            Added::Duplicate { citekey } => Ok(Moved::AlreadyThere(citekey)),
            Added::Added { citekey } => {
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
                Ok(Moved::Copied(citekey))
            }
        }
    })
    .await;

    match moved {
        Ok(Moved::Copied(new_key)) => {
            if let Err(e) = crate::services::library::remove(state, from_pid, vec![from_key.clone()]).await {
                tracing::warn!(error = %e, "browser move: paper could not be removed from the old project");
            }
            let record = ledger.get_or_insert_with(|| ItemRecord {
                item: item.to_string(),
                project: to_summary.id.to_string(),
                citekey: new_key.clone(),
                contributions: Vec::new(),
            });
            let from_p = from_pid.to_string();
            let to_p = to_summary.id.to_string();
            for c in record.contributions.iter_mut() {
                if c.project == from_p && c.citekey == from_key {
                    c.project = to_p.clone();
                    c.citekey = new_key.clone();
                }
            }
            record.project = to_p;
            record.citekey = new_key.clone();
            if let Err(e) = save_record(&data, record) {
                tracing::warn!(error = %e, "browser item record write failed");
            }
            if let Err(e) = crate::services::library::papers_added(state, to_summary.id, vec![new_key.clone()]).await {
                tracing::warn!(error = %e, "browser move: target index update failed");
            }
            let root = to_summary.path.clone();
            let key = new_key.clone();
            let paper = blocking(move || LibraryService::new(&root).paper(&key)).await.unwrap_or(source);
            let st = moved_state(item, &to_summary, &paper, Outcome::Added);
            write_state(state, inbox, &st);
            finish(inbox, &w.id);
        }
        Ok(Moved::AlreadyThere(target_key)) => {
            if let Err(e) = crate::services::library::remove(state, from_pid, vec![from_key.clone()]).await {
                tracing::warn!(error = %e, "browser move: paper could not be removed from the old project");
            }
            let from_p = from_pid.to_string();
            let record = ledger.get_or_insert_with(|| ItemRecord {
                item: item.to_string(),
                project: to_summary.id.to_string(),
                citekey: target_key.clone(),
                contributions: Vec::new(),
            });
            record.contributions.retain(|c| !(c.project == from_p && c.citekey == from_key));
            record.project = to_summary.id.to_string();
            record.citekey = target_key.clone();
            if let Err(e) = save_record(&data, record) {
                tracing::warn!(error = %e, "browser item record write failed");
            }
            let root = to_summary.path.clone();
            let key = target_key.clone();
            let paper = blocking(move || LibraryService::new(&root).paper(&key)).await.unwrap_or(source);
            let st = moved_state(item, &to_summary, &paper, Outcome::AlreadyThere);
            write_state(state, inbox, &st);
            finish(inbox, &w.id);
        }
        Err(e) => {
            write_failed(
                state,
                inbox,
                item,
                Some(PanelProject { id: from_summary.id.to_string(), title: from_summary.title.clone() }),
                &e.message,
            );
            finish(inbox, &w.id);
        }
    }
}

// ── Show ───────────────────────────────────────────────────────────────────

fn process_show(state: &AppState, _inbox: &Inbox, _w: &Waiting, item: Option<&str>) {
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
    let Some(app) = state.browser_inbox.app.lock().expect("app lock").clone() else { return };
    if let Some(project) = project.filter(|p| !p.is_empty()) {
        let citekey = citekey.filter(|k| !k.is_empty());
        if let Err(e) = (BrowserShowPaper { project_id: project, citekey }).emit(&app) {
            tracing::warn!(error = %e, "browser show-paper event failed");
        }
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
    use library::import::resolve::Endpoints;
    use library::model::PaperFile;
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
        tick(&d.state, true).await;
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
        assert_eq!(first.message.as_deref(), Some("Check details"));
        let key = first.citekey.clone().unwrap();
        assert_eq!((first.entry, first.pdf), (Part::Ok, Part::Ok));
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
        assert_eq!(res.message.as_deref(), Some("This PDF belongs to a different paper"));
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
        assert_eq!(failed.message.as_deref(), Some("Project not found"));
        assert_eq!(paper_count(&d.root), before + 1);
        assert!(inbox.waiting().is_empty());

        // Not a PDF fails cleanly.
        let bad_pdf = item();
        let bytes = b"<html>not a pdf</html>";
        submit(&inbox, save(&bad_pdf, None, None, None, Some(page_pdf(bytes))), Some(bytes));
        run(&d).await;
        let failed = result(&d, &bad_pdf);
        assert_eq!(failed.phase, Phase::Failed);
        assert_eq!(failed.message.as_deref(), Some("This file is not a PDF"));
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
            tick(&state, true).await;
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
            tick(&state, true).await;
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
            tick(&state, true).await;
            assert_eq!(inbox.result(&item_id).unwrap().outcome, Some(Outcome::Undone));
            assert!(LibraryService::new(&root).paper("doe2024restart").is_err());
            assert_eq!(LibraryService::new(&root).papers().unwrap().len(), before - 1);
        }
    }

    #[tokio::test]
    async fn requests_for_one_item_run_in_order() {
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
        // A later request for the same item waits behind the offline one (not due yet).
        submit_req(&inbox, InboxRequest::Undo { item: id.clone() });
        tick(&d.state, false).await;
        assert_eq!(inbox.waiting().len(), 2, "undo waits behind the offline save");
        assert_eq!(result(&d, &id).phase, Phase::Waiting, "undo did not run out of order");
        assert_eq!(paper_count(&d.root), before);

        // Network is back: the save runs first, then the undo in the same order.
        *d.state.import.endpoints.lock().unwrap() = Some(endpoints(&d.server.uri()));
        run(&d).await;
        assert!(inbox.waiting().is_empty());
        let res = result(&d, &id);
        assert_eq!(res.phase, Phase::Done);
        assert_eq!(res.outcome, Some(Outcome::Undone));
        assert_eq!(paper_count(&d.root), before);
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

    #[tokio::test]
    async fn state_file_lists_typst_and_latex_and_updates() {
        let d = demo().await;
        let inbox = inbox_of(&d);
        sync_facts(&d.state);
        let facts = inbox.facts();
        let ids: Vec<&str> = facts.projects.iter().map(|p| p.id.as_str()).collect();
        assert!(ids.contains(&d.id.to_string().as_str()), "Typst project listed");
        assert!(ids.contains(&d.seminar.to_string().as_str()), "LaTeX project listed");
        assert!(!ids.contains(&"01JC8ZK6Q3MZ2T5YH0A1B2C3D8"), "archived project hidden");
        assert_eq!(facts.projects[0].id, d.id.to_string(), "last opened first");
        assert_eq!(facts.project.as_deref(), Some(d.id.to_string().as_str()));

        // Opening another project and archiving the old one rewrites state.json.
        let later = chrono::DateTime::parse_from_rfc3339("2026-12-02T10:00:00Z").unwrap().with_timezone(&chrono::Utc);
        d.state.store.touch_project(d.seminar, later).unwrap();
        d.state.store.set_project_status(d.id, ProjectStatus::Archived).unwrap();
        sync_facts(&d.state);
        let facts = inbox.facts();
        assert_eq!(facts.project.as_deref(), Some(d.seminar.to_string().as_str()));
        assert_eq!(facts.projects[0].id, d.seminar.to_string());
        assert!(!facts.projects.iter().any(|p| p.id == d.id.to_string()), "archived project removed");
        assert!(inbox.root().starts_with(&d.state.paths.data), "demo worlds use the demo data folder");
    }
}
