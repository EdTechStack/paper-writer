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
