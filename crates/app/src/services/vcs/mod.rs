//! Issue 4 version history (slice `vcs`): [`VcsState`] with the autosave scheduler
//! (policy in [`policy`], fed by the project watcher and library/import hooks), version
//! save, the cached history list, restore + undo, milestones and the export hooks.
//!
//! Every git write of a project goes through its [`ProjectVcs::git`] lock inside
//! `services::blocking`. Buffers are flushed (DocumentStore → disk) before any commit.

mod compare;
pub mod export_hooks;
mod labels;
pub mod migrate;
pub mod policy;
mod restore;
mod suggest;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use store::Store;
use tw_core::{AppError, AppResult, ProjectId};
use vcs::{CommitRequest, Kind, LogEntry, Scope};

use crate::commands::history::{
    FileChangeDto, FileChangeStatus, HistoryArea, HistoryChanged, HistoryEntry, HistoryKind, HistoryPage,
    LatestVersion, MilestonePreview, RestorePreview, RestoreRequest, RestoreResult, RestoreScope, SaveMilestoneRequest,
    SavedMilestone,
};
use crate::services::blocking;
use crate::state::{AppState, Notifier};

pub use compare::{notes_compare, papers_compare};
pub use policy::Activity;
use policy::{AutosavePolicy, LibraryBatch};

pub const LIBRARY_DIR: &str = "library/";
pub const NOTES_DIR: &str = "notes/";
/// History page size (Issue 4 §2.1).
pub const PAGE: usize = 100;
/// A stale `.git/index.lock` older than this is removed at startup.
pub const STALE_LOCK: Duration = Duration::from_secs(60);

/// Everything a background commit needs (owned; no `AppState`).
#[derive(Clone)]
pub struct Ctx {
    pub project_id: ProjectId,
    pub root: PathBuf,
    pub store: Arc<Store>,
    pub notifier: Arc<dyn Notifier>,
    pub author: vcs::Author,
    /// Frozen "now" (`--screen`), for day labels.
    pub frozen_now: Option<DateTime<Utc>>,
}

impl Ctx {
    pub fn from_state(state: &AppState, project_id: ProjectId) -> AppResult<Ctx> {
        let root = state.store.require_project(project_id)?.path;
        Ok(Ctx::with_root(state, project_id, root))
    }

    pub fn with_root(state: &AppState, project_id: ProjectId, root: PathBuf) -> Ctx {
        Ctx {
            project_id,
            root,
            store: state.store.clone(),
            notifier: state.notifier(),
            author: author(state),
            frozen_now: state.frozen_now(),
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.frozen_now.unwrap_or_else(Utc::now)
    }
}

/// Commit author (Issue 4 §1): profile name + GitHub noreply email when connected,
/// else `local@paper-writer`.
pub fn author(state: &AppState) -> vcs::Author {
    let p = state.profile();
    let account = state.github.account().filter(|a| !a.needs_reconnect);
    let name = p.name.clone().or_else(|| account.as_ref().and_then(|a| a.name.clone()));
    // GitHub noreply email (`<id>+<login>@…` once the id is known; slice `sync` adds it).
    let email = match account {
        Some(a) => a.noreply_email(),
        None => "local@paper-writer".to_string(),
    };
    vcs::Author { name, email: Some(email), time: None }
}

/// A restore undo target: commit, area and the selected paths (if any).
pub(crate) type UndoPoint = (String, vcs::Area, Option<Vec<String>>);

/// Per-project scheduler state.
#[derive(Default)]
pub struct ProjectVcs {
    ctx: Mutex<Option<Ctx>>,
    /// Serializes git writes of this project.
    git: Mutex<()>,
    policy: Mutex<AutosavePolicy>,
    library: Mutex<LibraryBatch>,
    /// Parsed history entries by commit id (loaded from `app.db` once).
    cache: Mutex<Option<HashMap<String, LogEntry>>>,
    /// Undo tokens → (commit to go back to, area, selected paths).
    undo: Mutex<HashMap<String, UndoPoint>>,
}

impl ProjectVcs {
    /// Serialize other git writes (slice `sync`: fast-forward / merge) with ours.
    pub fn git_lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.git.lock().expect("vcs git")
    }

    /// Commit author (slice `sync` reuses it for merge commits).
    pub fn author(&self) -> Option<vcs::Author> {
        self.ctx().map(|c| c.author)
    }

    fn ctx(&self) -> Option<Ctx> {
        self.ctx.lock().expect("vcs ctx").clone()
    }
}

#[derive(Default)]
pub struct VcsState {
    projects: Mutex<HashMap<ProjectId, Arc<ProjectVcs>>>,
    ticker: AtomicBool,
    /// Wakes the autosave scheduler when there is new pending work.
    wake: tokio::sync::Notify,
    /// Open writing sessions: buffers are flushed before a scheduled autosave.
    write: std::sync::OnceLock<Arc<crate::services::write::WriteSessions>>,
    /// Backup scheduler: a new commit is pending work for it (Issue 5 perf).
    sync: std::sync::OnceLock<Arc<crate::services::sync::SyncState>>,
}

impl VcsState {
    /// Wire the writing sessions (called once when `AppState` is built).
    pub fn attach_write(&self, write: Arc<crate::services::write::WriteSessions>) {
        let _ = self.write.set(write);
    }

    /// Wire the backup scheduler (called once when `AppState` is built).
    pub fn attach_sync(&self, sync: Arc<crate::services::sync::SyncState>) {
        let _ = self.sync.set(sync);
    }

    /// A commit may be waiting to be pushed: wake the backup scheduler instead of
    /// having it poll.
    fn wake_sync(&self) {
        if let Some(sync) = self.sync.get() {
            sync.wake();
        }
    }

    fn write(&self) -> Option<Arc<crate::services::write::WriteSessions>> {
        self.write.get().cloned()
    }

    pub fn project(&self, id: ProjectId) -> Arc<ProjectVcs> {
        self.projects.lock().expect("vcs projects").entry(id).or_default().clone()
    }

    /// Remember how to commit for `ctx.project_id` and start the scheduler.
    pub fn register(self: &Arc<Self>, ctx: Ctx) -> Arc<ProjectVcs> {
        let pv = self.project(ctx.project_id);
        let root = ctx.root.clone();
        if pv.ctx.lock().expect("vcs ctx").replace(ctx).is_none() {
            // First use this run: a crash mid-commit may have left a lock (Issue 4 §9).
            vcs::clean_stale_index_lock(&root, STALE_LOCK);
        }
        self.ensure_ticker();
        pv
    }

    fn register_state(self: &Arc<Self>, state: &AppState, id: ProjectId) -> AppResult<(Ctx, Arc<ProjectVcs>)> {
        let ctx = Ctx::from_state(state, id)?;
        let pv = self.register(ctx.clone());
        Ok((ctx, pv))
    }

    /// Library/import hook (one line in `services/library.rs` / `services/import.rs`).
    pub fn note_activity(self: &Arc<Self>, state: &AppState, id: ProjectId, a: Activity) {
        if let Err(e) = self.register_state(state, id) {
            tracing::debug!(error = %e, "vcs: activity for unknown project");
            return;
        }
        self.note(id, a);
    }

    /// Activity without `AppState` (background import jobs); ignored for unregistered projects.
    pub fn note(&self, id: ProjectId, a: Activity) {
        let pv = self.project(id);
        pv.policy.lock().expect("vcs policy").note_change(vcs::Area::Papers, Instant::now());
        pv.library.lock().expect("vcs library").note(Instant::now(), a);
        self.wake.notify_one();
    }

    /// A note was written through the notes service (4b finding 7). Registering it
    /// here as well as through the watcher makes note edits reliably create an
    /// autosave even if a platform watcher coalesces the atomic temp-file rename.
    pub fn note_edited(&self, id: ProjectId) {
        self.project(id).policy.lock().expect("vcs policy").note_change(vcs::Area::Notes, Instant::now());
        self.wake.notify_one();
    }

    /// Watcher hook: changed project-relative paths (also our own writes; git status decides).
    pub fn note_paths(&self, id: ProjectId, paths: &[String]) {
        let pv = self.project(id);
        let now = Instant::now();
        let mut noted = false;
        for p in paths {
            let Some(area) = vcs::Area::of(p) else { continue };
            {
                let mut policy = pv.policy.lock().expect("vcs policy");
                policy.note_change(area, now);
            }
            if area == vcs::Area::Papers {
                pv.library.lock().expect("vcs library").touch(now);
            }
            noted = true;
        }
        if noted {
            self.wake.notify_one();
        }
    }

    fn ensure_ticker(self: &Arc<Self>) {
        if self.ticker.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(self);
        crate::services::write::spawn(run_ticker(weak));
    }

    /// Projects whose autosave is due at `now`, with the areas to commit.
    fn due(&self, now: Instant) -> Vec<(Arc<ProjectVcs>, Vec<vcs::Area>)> {
        let all: Vec<Arc<ProjectVcs>> = self.projects.lock().expect("vcs projects").values().cloned().collect();
        all.into_iter()
            .filter_map(|pv| {
                let areas = {
                    let policy = pv.policy.lock().expect("vcs policy");
                    let library = pv.library.lock().expect("vcs library");
                    policy::due_areas(&policy, &library, now)
                };
                (!areas.is_empty()).then_some((pv, areas))
            })
            .collect()
    }

    /// Earliest autosave deadline across projects; `None` = nothing pending (no timer).
    fn next_wake(&self) -> Option<Instant> {
        let all: Vec<Arc<ProjectVcs>> = self.projects.lock().expect("vcs projects").values().cloned().collect();
        all.iter()
            .filter_map(|pv| {
                let policy = pv.policy.lock().expect("vcs policy");
                let library = pv.library.lock().expect("vcs library");
                policy::next_due(&policy, &library)
            })
            .min()
    }

    /// Commit everything pending of a project now (quit, project switch, before restore/pull).
    /// Buffers must already be flushed.
    pub fn settle_blocking(&self, id: ProjectId) -> AppResult<Option<String>> {
        let pv = self.project(id);
        let Some(ctx) = pv.ctx() else { return Ok(None) };
        let r = settle(&ctx, &pv);
        if r.is_ok() {
            self.wake_sync();
        }
        r
    }
}

async fn run_ticker(state: Weak<VcsState>) {
    loop {
        let Some(s) = state.upgrade() else { break };
        // No pending changes = no timer at all; a note change wakes us.
        match s.next_wake() {
            Some(at) => {
                let wait = at.saturating_duration_since(Instant::now());
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = s.wake.notified() => continue,
                }
            }
            None => {
                s.wake.notified().await;
                continue;
            }
        }
        for (pv, areas) in s.due(Instant::now()) {
            let Some(ctx) = pv.ctx() else {
                // Not open right now: keep the work pending, but don't spin.
                pv.policy.lock().expect("vcs policy").failed(Instant::now());
                continue;
            };
            let started = Instant::now();
            let project_id = ctx.project_id;
            // Never commit stale disk content: the save timer may not have fired yet.
            if let Some(write) = s.write()
                && let Some(session) = write.existing(ctx.project_id)
                && let Err(e) = session.flush().await
            {
                tracing::warn!(error = %e, "flush before autosave failed");
                pv.policy.lock().expect("vcs policy").failed(Instant::now());
                continue;
            }
            let r = {
                let pv = pv.clone();
                blocking(move || {
                    for area in areas {
                        autosave_area(&ctx, &pv, area, false)?;
                    }
                    Ok(())
                })
                .await
            };
            tracing::info!(project = %project_id, ms = started.elapsed().as_millis() as u64, "scheduled autosave");
            match r {
                Ok(()) => {
                    pv.policy.lock().expect("vcs policy").succeeded();
                    s.wake_sync();
                }
                Err(e) => {
                    // A commit that keeps failing (lock, permission) must not spin.
                    pv.policy.lock().expect("vcs policy").failed(Instant::now());
                    tracing::warn!(error = %e, "scheduled autosave failed");
                }
            }
        }
    }
}

// ── Commits (blocking) ──────────────────────────────────────────────────────

/// Git pathspecs for an area (staging filters paths again through `Area::of`).
pub fn area_scope(area: vcs::Area) -> Scope {
    match area {
        vcs::Area::Writing => Scope::Except(vec![LIBRARY_DIR.into(), NOTES_DIR.into()]),
        vcs::Area::Notes => Scope::Prefixes(vec![NOTES_DIR.into()]),
        vcs::Area::Papers => Scope::Prefixes(vec![LIBRARY_DIR.into(), "refs.bib".into()]),
    }
}

/// Compatibility: the old "manuscript" scope is the Writing area.
pub(crate) fn manuscript_scope() -> Scope {
    area_scope(vcs::Area::Writing)
}

pub fn filter_scope(area: HistoryArea) -> Scope {
    area_scope(labels::from_history_area(area))
}

/// Changed paths of exactly one area (the area map decides, not a path prefix).
fn changes_in_area(root: &Path, area: vcs::Area) -> AppResult<vcs::ChangeSet> {
    // The path scope keeps word counting away from the other areas; `Area::of`
    // still decides every path (Writing excludes `refs.bib`, for example).
    let mut set = vcs::changes(root, None, &area_scope(area))?;
    set.files.retain(|f| vcs::Area::of(&f.path) == Some(area));
    set.words = vcs::WordDelta::default();
    for f in &set.files {
        set.words.add(f.words);
    }
    Ok(set)
}

/// Cache a new commit, emit `vcs://history`.
pub fn after_commit(ctx: &Ctx, pv: &ProjectVcs, id: &str, kind: Kind) {
    let started = Instant::now();
    match vcs::entry_of(&ctx.root, id) {
        Ok(e) => {
            tracing::debug!(ms = started.elapsed().as_millis() as u64, "after_commit: entry");
            if let Err(err) = ctx.store.history_put(vec![labels::row(ctx.project_id, &e)]) {
                tracing::debug!(error = %err, "history cache write failed");
            }
            tracing::debug!(ms = started.elapsed().as_millis() as u64, "after_commit: store");
            if let Some(c) = pv.cache.lock().expect("vcs cache").as_mut() {
                c.insert(e.id.clone(), e);
            }
        }
        Err(e) => tracing::debug!(error = %e, "history entry after commit"),
    }
    let latest_started = Instant::now();
    let root = ctx.root.clone();
    let notifier = ctx.notifier.clone();
    let project_id = ctx.project_id;
    let head = id.to_string();
    let kind = labels::kind(kind, false);
    // The history list is already cached above; the event (git tag scan + webview
    // emit) must not sit on the autosave path.
    crate::services::write::spawn(async move {
        let latest = blocking(move || Ok(last_version(&root).ok().flatten().map(|(v, _)| v))).await.ok().flatten();
        tracing::debug!(ms = latest_started.elapsed().as_millis() as u64, "after_commit: version");
        notifier.history_changed(HistoryChanged {
            project_id: project_id.to_string(),
            kind,
            head,
            latest_version: latest,
        });
    });
}

fn author_now(ctx: &Ctx) -> vcs::Author {
    vcs::Author { time: ctx.frozen_now.filter(|_| ctx.author.time.is_none()), ..ctx.author.clone() }
}

/// Is every changed paper file a reading-progress-only change against HEAD?
fn progress_only(ctx: &Ctx, files: &[vcs::FileChange]) -> bool {
    if files.is_empty() {
        return false;
    }
    let head = vcs::head_id(&ctx.root);
    let Some(head) = head else { return false };
    files.iter().all(|f| {
        let name = f.path.strip_prefix("library/papers/").and_then(|n| n.strip_suffix(".toml"));
        let Some(_) = name.filter(|n| !n.contains('/')) else { return false };
        let Ok(before) = vcs::file_at(&ctx.root, &head, &f.path) else { return false };
        let Some(before) = before else { return false };
        let Ok(after) = std::fs::read_to_string(ctx.root.join(&f.path)) else { return false };
        let Ok(mut a) = library::model::PaperFile::parse(&before) else { return false };
        let Ok(mut b) = library::model::PaperFile::parse(&after) else { return false };
        // Reading progress only: page/percent/time changed; state, order and the
        // paper content are real changes.
        for p in [&mut a, &mut b] {
            p.reading.page = 0;
            p.reading.max_page = 0;
            p.reading.percent = 0;
            p.reading.seconds_read = 0;
            p.reading.last_opened = None;
        }
        a == b
    })
}

fn notes_title(root: &Path, set: &vcs::ChangeSet) -> String {
    let head = vcs::head_id(root);
    let mut rows: Vec<(String, doc_tools::summarize::NoteStatus, bool)> = Vec::new();
    for f in set.files.iter().filter(|f| f.path.starts_with("notes/") && f.path.ends_with(".md")) {
        let before = head
            .as_deref()
            .and_then(|h| vcs::file_at(root, h, &f.path).ok().flatten())
            .and_then(|t| notes::NoteFile::parse(&t).ok())
            .map(|n| n.meta.title);
        let after = std::fs::read_to_string(root.join(&f.path)).ok().and_then(|t| notes::NoteFile::parse(&t).ok());
        let status = match (before.is_some(), after.is_some()) {
            (false, true) => doc_tools::summarize::NoteStatus::Added,
            (true, false) => doc_tools::summarize::NoteStatus::Deleted,
            _ => doc_tools::summarize::NoteStatus::Edited,
        };
        let title = after.map(|n| n.meta.title).or(before).unwrap_or_else(|| "Untitled".into());
        rows.push((title, status, f.path.starts_with("notes/papers/")));
    }
    let changes: Vec<doc_tools::summarize::NoteChange<'_>> = rows
        .iter()
        .map(|(title, status, paper)| doc_tools::summarize::NoteChange {
            title: Some(title.as_str()),
            status: *status,
            paper: *paper,
        })
        .collect();
    doc_tools::summarize::notes_title(&changes)
}

/// Counts for the Papers subject: added/removed papers, annotated papers.
#[derive(Default)]
struct PaperChangeSummary {
    added: u32,
    removed: u32,
    annotated: Vec<String>,
    collections: bool,
    highlights: u32,
    margin_notes: u32,
}

fn paper_changes(root: &Path, set: &vcs::ChangeSet, base: Option<&str>) -> PaperChangeSummary {
    let head = base.map(str::to_string).or_else(|| vcs::head_id(root));
    let mut out = PaperChangeSummary::default();
    for f in &set.files {
        if f.path == "library/collections.toml" {
            out.collections = true;
            continue;
        }
        let citekey = f.path.strip_prefix("library/papers/").and_then(|n| n.strip_suffix(".toml"));
        let Some(citekey) = citekey.filter(|n| !n.contains('/')) else { continue };
        match f.status {
            vcs::ChangeStatus::Added => {
                out.added += 1;
                continue;
            }
            vcs::ChangeStatus::Deleted => {
                out.removed += 1;
                continue;
            }
            vcs::ChangeStatus::Modified => {}
        }
        let before = head
            .as_deref()
            .and_then(|h| vcs::file_at(root, h, &f.path).ok().flatten())
            .and_then(|t| library::model::PaperFile::parse(&t).ok());
        let after =
            std::fs::read_to_string(root.join(&f.path)).ok().and_then(|t| library::model::PaperFile::parse(&t).ok());
        let (Some(before), Some(after)) = (before, after) else { continue };
        let ids = |p: &library::model::PaperFile| {
            p.highlights.iter().map(|h| h.id.clone()).collect::<std::collections::HashSet<_>>()
        };
        let (a, b) = (ids(&before), ids(&after));
        let changed = a.symmetric_difference(&b).count()
            + after.highlights.iter().filter(|h| before.highlights.iter().any(|x| x.id == h.id && x != *h)).count();
        if changed > 0 {
            out.highlights += changed as u32;
            out.annotated.push(citekey.to_string());
        }
        let notes_changed =
            after.highlights.iter().filter(|h| before.highlights.iter().any(|x| x.id == h.id && x.note != h.note));
        out.margin_notes += notes_changed.count() as u32;
        if before.reading != after.reading {
            out.annotated.push(citekey.to_string());
        }
    }
    out.annotated.sort();
    out.annotated.dedup();
    out
}

/// Commit one area's pending changes. `force` = close/quit/milestone/restore/export
/// (also commits throttled reading progress).
pub fn autosave_area(ctx: &Ctx, pv: &ProjectVcs, area: vcs::Area, force: bool) -> AppResult<Option<String>> {
    let set = changes_in_area(&ctx.root, area)?;
    autosave_set(ctx, pv, area, force, set)
}

/// One area's slice of a full `vcs::changes(Scope::All)` scan (autosave_all shares
/// one git status instead of scanning the repository per area).
fn area_set(all: &vcs::ChangeSet, area: vcs::Area) -> vcs::ChangeSet {
    let mut set = all.clone();
    set.files.retain(|f| vcs::Area::of(&f.path) == Some(area));
    set.words = vcs::WordDelta::default();
    for f in &set.files {
        set.words.add(f.words);
    }
    set
}

fn autosave_set(
    ctx: &Ctx,
    pv: &ProjectVcs,
    area: vcs::Area,
    force: bool,
    mut set: vcs::ChangeSet,
) -> AppResult<Option<String>> {
    let started = Instant::now();
    let _g = pv.git.lock().expect("vcs git");
    tracing::debug!(ms = started.elapsed().as_millis() as u64, ?area, "autosave: scan");
    // A file over 50 MB is never committed (Issue 4 §9.1), even before the first backup.
    // The scan only runs when such a file is actually pending.
    let too_large =
        |p: &str| std::fs::metadata(ctx.root.join(p)).map(|m| m.len() > vcs::sync::LARGE_FILE_LIMIT).unwrap_or(false);
    if set.files.iter().any(|f| too_large(&f.path)) {
        let _ = vcs::sync::exclude_large_files(&ctx.root, vcs::sync::LARGE_FILE_LIMIT);
        set = changes_in_area(&ctx.root, area)?;
    }
    if set.is_empty() {
        pv.policy.lock().expect("vcs policy").committed(area);
        return Ok(None);
    }
    let progress = area == vcs::Area::Papers && progress_only(ctx, &set.files);
    if progress && !force && !pv.policy.lock().expect("vcs policy").progress_allowed(Instant::now()) {
        pv.policy.lock().expect("vcs policy").committed(area);
        return Ok(None);
    }
    if progress {
        pv.policy.lock().expect("vcs policy").progress_committed(Instant::now());
    }
    let batch = if area == vcs::Area::Papers {
        pv.library.lock().expect("vcs library").take()
    } else {
        LibraryBatch::default()
    };
    let (title, mut trailers) = if progress {
        ("Reading progress".to_string(), vcs::Trailers { kind: Some(Kind::Progress), ..Default::default() })
    } else if area == vcs::Area::Writing {
        let base = vcs::head_id(&ctx.root);
        let title = suggest::title(&ctx.root, base.as_deref(), &set);
        (title, vcs::Trailers { kind: Some(Kind::Autosave), ..Default::default() })
    } else if area == vcs::Area::Notes {
        let title = notes_title(&ctx.root, &set);
        (title, vcs::Trailers { kind: Some(Kind::Autosave), notes: Some(set.files.len() as u32), ..Default::default() })
    } else {
        let p = paper_changes(&ctx.root, &set, vcs::head_id(&ctx.root).as_deref());
        if let Some(import) = batch.import.clone() {
            let mut t = vcs::Trailers {
                kind: Some(Kind::Import),
                count: Some(import.count),
                source: Some(import.source.clone()),
                ..Default::default()
            };
            if !import.collections.is_empty() {
                t.extra.push((labels::COLLECTIONS.into(), import.collections.join(", ")));
            }
            let title = format!(
                "Imported {} from {}",
                labels::count_label(import.count, "paper", "papers"),
                labels::source_label_public(&import.source)
            );
            (doc_tools::summarize::fit(&title), t)
        } else {
            let annotated: Vec<String> = p.annotated.iter().map(|k| labels::paper_ref(&ctx.root, k)).collect();
            let annotated_refs: Vec<&str> = annotated.iter().map(String::as_str).collect();
            let title = doc_tools::summarize::papers_title(&doc_tools::summarize::PapersChange {
                added: p.added,
                removed: p.removed,
                annotated: &annotated_refs,
                collections: p.collections,
                ..Default::default()
            });
            let mut t = vcs::Trailers {
                kind: Some(Kind::Autosave),
                papers: p.annotated.iter().cloned().chain(batch.papers.iter().cloned()).collect(),
                highlights: (p.highlights > 0).then_some(p.highlights),
                margin_notes: (p.margin_notes > 0).then_some(p.margin_notes),
                ..Default::default()
            };
            t.papers.sort();
            t.papers.dedup();
            (title, t)
        }
    };
    trailers.area = Some(area);
    trailers.words = Some((set.words.added, set.words.removed));
    if !set.files.is_empty() {
        trailers.files = set.paths();
    }
    let kind = trailers.kind.unwrap_or(Kind::Autosave);
    let subject = format!("{}: {}", area.label(), title);
    let paths = set.paths();
    tracing::debug!(ms = started.elapsed().as_millis() as u64, ?area, "autosave: label");
    let info = vcs::commit_paths(
        &ctx.root,
        &CommitRequest { title: subject, trailers, scope: Scope::All, author: author_now(ctx), ..Default::default() },
        paths,
    )?;
    tracing::debug!(ms = started.elapsed().as_millis() as u64, ?area, "autosave: commit");
    pv.policy.lock().expect("vcs policy").committed(area);
    Ok(info.map(|i| {
        after_commit(ctx, pv, &i.id, kind);
        tracing::debug!(ms = started.elapsed().as_millis() as u64, ?area, "autosave: after_commit");
        i.id
    }))
}

/// Commit pending changes of every area (milestone, export, quit, restore).
pub fn autosave_all(ctx: &Ctx, pv: &ProjectVcs, force: bool) -> AppResult<Option<String>> {
    // One repository status for all areas: the forced path used to run three scans.
    let started = Instant::now();
    let all = vcs::changes(&ctx.root, None, &vcs::Scope::All)?;
    tracing::debug!(ms = started.elapsed().as_millis() as u64, "autosave: full scan");
    let mut last = None;
    for area in vcs::Area::ALL {
        if let Some(id) = autosave_set(ctx, pv, area, force, area_set(&all, area))? {
            last = Some(id);
        }
    }
    Ok(last)
}

/// Autosave all areas (compatibility name used by tests and the quit path).
pub fn autosave_commit(ctx: &Ctx, pv: &ProjectVcs) -> AppResult<Option<String>> {
    autosave_all(ctx, pv, false)
}

/// Papers activity becomes one commit (kept for the library/import call sites).
pub fn library_commit(ctx: &Ctx, pv: &ProjectVcs) -> AppResult<Option<String>> {
    autosave_area(ctx, pv, vcs::Area::Papers, false)
}

/// Every area now. Returns the new HEAD if anything was committed.
fn settle(ctx: &Ctx, pv: &ProjectVcs) -> AppResult<Option<String>> {
    autosave_all(ctx, pv, true)
}

/// HEAD + milestone tags: commits and tags both change the labels, and tagging
/// does not move HEAD.
fn history_key(root: &Path) -> Option<String> {
    let head = vcs::head_id(root)?;
    let repo = git2::Repository::open(root).ok()?;
    let tags = repo.tag_names(Some("milestone/*")).ok()?;
    let mut names: Vec<String> = tags.iter().flatten().map(str::to_string).collect();
    names.sort();
    Some(format!("{head}|{}", names.join(",")))
}

/// Labels (`v21`, `v21.1`, …) of one area, derived from the history order.
/// Memoized by (HEAD id + tags, area): labels never change until history does.
pub(crate) fn labels_cached(root: &Path, area: vcs::Area) -> Arc<HashMap<String, String>> {
    type Memo = Mutex<HashMap<(String, vcs::Area), Arc<HashMap<String, String>>>>;
    static MEMO: std::sync::LazyLock<Memo> = std::sync::LazyLock::new(Mutex::default);
    let Some(key) = history_key(root) else { return Arc::new(HashMap::new()) };
    if let Some(hit) = MEMO.lock().expect("labels memo").get(&(key.clone(), area)) {
        return hit.clone();
    }
    let labels = Arc::new(vcs::labels(root, area).unwrap_or_default());
    let mut memo = MEMO.lock().expect("labels memo");
    if memo.len() > 512 {
        memo.clear();
    }
    memo.insert((key, area), labels.clone());
    labels
}

/// The latest milestone (number, commit) reachable from HEAD. Memoized by HEAD +
/// tags (a new tag does not change HEAD).
pub(crate) fn last_version(root: &Path) -> AppResult<Option<(u32, String)>> {
    type Memo = Mutex<HashMap<String, Option<(u32, String)>>>;
    static MEMO: std::sync::LazyLock<Memo> = std::sync::LazyLock::new(Mutex::default);
    let Some(key) = history_key(root) else { return Ok(None) };
    if let Some(hit) = MEMO.lock().expect("latest memo").get(&key) {
        return Ok(hit.clone());
    }
    let latest = vcs::latest_version(root)?;
    let mut memo = MEMO.lock().expect("latest memo");
    if memo.len() > 512 {
        memo.clear();
    }
    memo.insert(key, latest.clone());
    Ok(latest)
}

pub struct VersionOutcome {
    pub version: u32,
    pub commit: String,
    /// `false` = nothing changed; `version` is the existing latest one.
    pub created: bool,
}

/// Milestone preview data (05C, Issue 4 §5).
struct MilestoneState {
    next: u32,
    last: Option<(u32, String)>,
    changes: vcs::ChangeSet,
    writing: vcs::WordDelta,
    notes: u32,
    highlights: u32,
}

fn milestone_state(ctx: &Ctx) -> AppResult<MilestoneState> {
    let last = last_version(&ctx.root)?;
    let base = last.as_ref().map(|(_, c)| c.as_str());
    let changes = vcs::changes(&ctx.root, base, &Scope::All)?;
    let mut writing = vcs::WordDelta::default();
    let mut notes = 0;
    for f in &changes.files {
        match vcs::Area::of(&f.path) {
            Some(vcs::Area::Writing) => writing.add(f.words),
            Some(vcs::Area::Notes) if f.path.ends_with(".md") => notes += 1,
            _ => {}
        }
    }
    let papers = paper_changes(&ctx.root, &changes, base);
    Ok(MilestoneState {
        next: vcs::next_number(&ctx.root)?,
        last,
        changes,
        writing,
        notes,
        highlights: papers.highlights,
    })
}

fn milestone_summary(s: &MilestoneState) -> String {
    if s.changes.is_empty() {
        return match &s.last {
            Some((v, _)) => format!("No changes since v{v}"),
            None => "No changes yet".into(),
        };
    }
    let mut parts = vec![format!("v{}", s.next)];
    if s.writing.added > 0 || s.writing.removed > 0 {
        parts.push(format!("Writing {}", labels::words_text(s.writing)));
    }
    if s.notes > 0 {
        parts.push(labels::count_label(s.notes, "note", "notes"));
    }
    if s.highlights > 0 {
        parts.push(labels::count_label(s.highlights, "highlight", "highlights"));
    }
    if parts.len() == 1 {
        parts.push("Papers".into());
    }
    parts.join(" · ")
}

fn suggested_milestone_title(ctx: &Ctx, s: &MilestoneState) -> String {
    if s.changes.is_empty() {
        return String::new();
    }
    let mut writing = s.changes.clone();
    writing.files.retain(|f| vcs::Area::of(&f.path) == Some(vcs::Area::Writing));
    if !writing.files.is_empty() {
        let base = s.last.as_ref().map(|(_, c)| c.as_str());
        return suggest::title(&ctx.root, base, &writing);
    }
    let has_notes = s.changes.files.iter().any(|f| vcs::Area::of(&f.path) == Some(vcs::Area::Notes));
    let has_papers = s.changes.files.iter().any(|f| vcs::Area::of(&f.path) == Some(vcs::Area::Papers));
    match (has_notes, has_papers) {
        (true, false) => "Organised reading notes".into(),
        (false, true) => "Organised reading papers".into(),
        (true, true) => "Updated notes and papers".into(),
        (false, false) => "Updated project".into(),
    }
}

pub fn milestone_preview_blocking(ctx: &Ctx) -> AppResult<MilestonePreview> {
    let s = milestone_state(ctx)?;
    let previous_label = s.last.as_ref().map(|(v, _)| format!("v{v}"));
    // 05C's unchanged state quotes the milestone: "Everything is already saved in …".
    let previous_title = s
        .last
        .as_ref()
        .and_then(|(v, _)| {
            vcs::milestones(&ctx.root).ok()?.into_iter().find(|m| m.version == Some(*v)).map(|m| m.title)
        })
        // A version row without a tag still has its commit subject ("Drafted Table 3.1 and §3.1").
        .or_else(|| s.last.as_ref().and_then(|(_, c)| vcs::entry_of(&ctx.root, c).ok().map(|e| e.title)));
    Ok(MilestonePreview {
        has_changes: !s.changes.is_empty(),
        next_label: format!("v{}", s.next),
        suggested_title: suggested_milestone_title(ctx, &s),
        summary: milestone_summary(&s),
        previous_label,
        previous_title,
    })
}

/// Save a milestone: autosave every area, then tag HEAD `milestone/vN`.
pub fn save_milestone_blocking(
    ctx: &Ctx,
    pv: &ProjectVcs,
    title: &str,
    note: Option<String>,
) -> AppResult<SavedMilestone> {
    let autosaved = autosave_all(ctx, pv, true)?;
    let last = last_version(&ctx.root)?;
    let head = vcs::head_id(&ctx.root).ok_or_else(|| AppError::internal("No history yet"))?;
    // Changes since the last milestone: an autosave just happened, or commits after
    // the last milestone already exist (no need to diff the whole tree again).
    let has_changes = autosaved.is_some() || last.as_ref().is_none_or(|(_, c)| *c != head);
    if !has_changes {
        return Err(match &last {
            Some((v, _)) => AppError::invalid(format!("No changes since v{v}")),
            None => AppError::invalid("No changes yet"),
        });
    }
    let title = title.trim();
    let title =
        if title.is_empty() { suggested_milestone_title(ctx, &milestone_state(ctx)?) } else { title.to_string() };
    let next = vcs::next_number(&ctx.root)?;
    let info =
        vcs::MilestoneInfo { title: title.clone(), note: note.filter(|n| !n.trim().is_empty()), ..Default::default() };
    vcs::create_milestone(&ctx.root, &head, next, &info, &author_now(ctx))?;
    after_commit(ctx, pv, &head, Kind::Autosave);
    let e = vcs::entry_of(&ctx.root, &head)?;
    let milestones = vcs::milestones(&ctx.root).unwrap_or_default();
    let labels = vcs::labels(&ctx.root, vcs::Area::Writing).unwrap_or_default();
    let area = e.trailers.area.map(labels::area).unwrap_or(HistoryArea::Writing);
    Ok(SavedMilestone {
        entry: labels::entry_dto(&ctx.root, &e, &milestones, ctx.now(), area, labels.get(&e.id).map(String::as_str)),
    })
}

/// Compatibility for the restore/export slices: autosave every area and report the
/// latest milestone. Restoring keeps the current text in history as an autosave;
/// no extra named milestone is created.
pub fn save_version_blocking(
    ctx: &Ctx,
    pv: &ProjectVcs,
    _title: &str,
    _milestone: Option<vcs::MilestoneInfo>,
    _allow_unchanged: bool,
) -> AppResult<VersionOutcome> {
    autosave_all(ctx, pv, true)?;
    let (version, commit) = last_version(&ctx.root)?.unwrap_or((1, vcs::head_id(&ctx.root).unwrap_or_default()));
    Ok(VersionOutcome { version, commit, created: false })
}

// ── Async API (commands) ────────────────────────────────────────────────────

/// Write unsaved buffers of the project to disk (no-op without a write session).
pub async fn flush(state: &AppState, id: ProjectId) -> AppResult<()> {
    if let Some(s) = state.write.existing(id) {
        s.flush().await?;
    }
    Ok(())
}

/// Flush + commit everything pending (quit, project switch, before restore / pull; slice `sync`).
pub async fn autosave_now(state: &AppState, id: ProjectId) -> AppResult<Option<String>> {
    let started = Instant::now();
    flush(state, id).await?;
    tracing::debug!(ms = started.elapsed().as_millis() as u64, %id, "autosave: flush");
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    let out = blocking(move || {
        // Every area with on-disk changes, not only the policy-pending ones: the
        // policy clears throttled reading progress, but restore/pull/quit must not
        // leave those files dirty. One full git status; the idle timer keeps the
        // cheap per-area path.
        settle(&ctx, &pv)
    })
    .await;
    if out.is_ok() {
        state.vcs.wake_sync();
    }
    tracing::info!(project = %id, ms = started.elapsed().as_millis() as u64, "autosave");
    out
}

/// Leaving a project (switch / close): autosave in the background.
pub fn leave(state: &AppState, id: ProjectId) {
    if state.frozen_now().is_some() {
        return; // deterministic demo screens: never commit the seeded draft
    }
    let session = state.write.existing(id);
    let vcs = state.vcs.clone();
    crate::services::write::spawn(async move {
        if let Some(s) = session
            && let Err(e) = s.flush().await
        {
            tracing::warn!(error = %e, "flush on project switch failed");
        }
        if let Err(e) = blocking(move || vcs.settle_blocking(id)).await {
            tracing::warn!(error = %e, "autosave on project switch failed");
        }
    });
}

/// Quit (after `flush_all`): settle every registered project, within `budget`.
pub fn on_quit_blocking(vcs: &VcsState, budget: Duration) {
    let started = Instant::now();
    let ids: Vec<ProjectId> = vcs.projects.lock().expect("vcs projects").keys().copied().collect();
    for id in ids {
        if started.elapsed() > budget {
            tracing::warn!("autosave on quit: time budget exhausted");
            break;
        }
        if let Err(e) = vcs.settle_blocking(id) {
            tracing::warn!(project = %id, error = %e, "autosave on quit failed");
        }
    }
}

fn load_cache(ctx: &Ctx, pv: &ProjectVcs) {
    let mut slot = pv.cache.lock().expect("vcs cache");
    if slot.is_some() {
        return;
    }
    let rows = ctx.store.history_all(&ctx.project_id.to_string()).unwrap_or_default();
    *slot = Some(rows.iter().filter_map(labels::from_row).map(|e| (e.id.clone(), e)).collect());
}

pub async fn list(
    state: &AppState,
    id: ProjectId,
    area: HistoryArea,
    cursor: Option<String>,
    limit: Option<u32>,
) -> AppResult<HistoryPage> {
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    blocking(move || list_blocking(&ctx, &pv, area, cursor, limit.map(|l| l as usize).unwrap_or(PAGE))).await
}

pub fn list_blocking(
    ctx: &Ctx,
    pv: &ProjectVcs,
    area: HistoryArea,
    cursor: Option<String>,
    limit: usize,
) -> AppResult<HistoryPage> {
    load_cache(ctx, pv);
    let varea = labels::from_history_area(area);
    let page = {
        let cache = pv.cache.lock().expect("vcs cache");
        let map = cache.as_ref();
        vcs::log(&ctx.root, &vcs::LogQuery { start: cursor, limit, area: Some(varea) }, &|id| {
            map.and_then(|m| m.get(id).cloned())
        })?
    };
    if !page.computed.is_empty() {
        let rows = page.computed.iter().map(|e| labels::row(ctx.project_id, e)).collect();
        if let Err(e) = ctx.store.history_put(rows) {
            tracing::debug!(error = %e, "history cache write failed");
        }
        if let Some(c) = pv.cache.lock().expect("vcs cache").as_mut() {
            for e in &page.computed {
                c.insert(e.id.clone(), e.clone());
            }
        }
    }
    let milestones = vcs::milestones(&ctx.root).unwrap_or_default();
    let latest = latest_cached(ctx, pv)?;
    let now = ctx.now();
    let labels = labels_cached(&ctx.root, varea);
    let entries = page
        .entries
        .iter()
        .map(|e| {
            let mut dto =
                labels::entry_dto(&ctx.root, e, &milestones, now, area, labels.get(&e.id).map(String::as_str));
            match area {
                HistoryArea::Notes => {
                    if dto.kind != HistoryKind::Milestone
                        && let Some((title, meta)) = labels::note_summary(&ctx.root, e)
                    {
                        dto.title = title;
                        dto.meta = Some(meta);
                        dto.files_label = None;
                    }
                }
                HistoryArea::Papers => {
                    if dto.kind == HistoryKind::Autosave || dto.kind == HistoryKind::Import {
                        dto.meta = Some(labels::papers_meta(e));
                        dto.files_label = None;
                    }
                }
                HistoryArea::Writing => {}
            }
            dto
        })
        .collect();
    Ok(HistoryPage {
        entries,
        next_cursor: page.next,
        latest_version: latest,
        versions_label: labels::versions_label(latest),
    })
}

/// Latest version number: cache max (fast) confirmed by the walk when the cache is cold.
fn latest_cached(ctx: &Ctx, _pv: &ProjectVcs) -> AppResult<Option<u32>> {
    Ok(last_version(&ctx.root)?.map(|(v, _)| v))
}

pub async fn entry(state: &AppState, id: ProjectId, rev: String) -> AppResult<HistoryEntry> {
    let ctx = Ctx::from_state(state, id)?;
    blocking(move || {
        let e = vcs::entry_of(&ctx.root, &rev)?;
        let milestones = vcs::milestones(&ctx.root).unwrap_or_default();
        let area = e.trailers.area.or_else(|| e.areas().first().copied()).unwrap_or(vcs::Area::Writing);
        let labels = labels_cached(&ctx.root, area);
        Ok(labels::entry_dto(
            &ctx.root,
            &e,
            &milestones,
            ctx.now(),
            labels::area(area),
            labels.get(&e.id).map(String::as_str),
        ))
    })
    .await
}

pub async fn milestone_preview(state: &AppState, id: ProjectId) -> AppResult<MilestonePreview> {
    flush(state, id).await?;
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    blocking(move || {
        autosave_all(&ctx, &pv, true)?;
        milestone_preview_blocking(&ctx)
    })
    .await
}

pub async fn save_milestone(state: &AppState, id: ProjectId, req: SaveMilestoneRequest) -> AppResult<SavedMilestone> {
    flush(state, id).await?;
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    blocking(move || {
        // Warm the cache so the tagged commit is there for the returned entry.
        load_cache(&ctx, &pv);
        save_milestone_blocking(&ctx, &pv, &req.title, req.note)
    })
    .await
}

/// Bridge the IPC contract's area/scope to the restore service's [`restore::RestoreSpec`].
fn spec_from_request(req: &RestoreRequest) -> restore::RestoreSpec {
    restore::RestoreSpec {
        target: req.target.clone(),
        area: labels::from_history_area(req.area),
        only: match &req.scope {
            RestoreScope::Paths(p) if !p.is_empty() => Some(p.clone()),
            _ => None,
        },
    }
}

pub async fn restore_preview(state: &AppState, id: ProjectId, req: RestoreRequest) -> AppResult<RestorePreview> {
    flush(state, id).await?;
    let ctx = Ctx::from_state(state, id)?;
    let spec = spec_from_request(&req);
    blocking(move || restore::preview_blocking(&ctx, &spec)).await
}

pub async fn restore(state: &AppState, id: ProjectId, req: RestoreRequest) -> AppResult<RestoreResult> {
    restore::restore(state, id, spec_from_request(&req)).await
}

pub async fn undo_restore(state: &AppState, id: ProjectId, token: String) -> AppResult<RestoreResult> {
    restore::undo(state, id, token).await
}

pub async fn latest_version(state: &AppState, id: ProjectId) -> AppResult<Option<LatestVersion>> {
    let ctx = Ctx::from_state(state, id)?;
    blocking(move || {
        if !ctx.root.join(".git").exists() {
            return Ok(None);
        }
        let Some((v, commit)) = last_version(&ctx.root)? else { return Ok(None) };
        let e = vcs::entry_of(&ctx.root, &commit)?;
        let title = vcs::milestones(&ctx.root)
            .unwrap_or_default()
            .into_iter()
            .find(|m| m.commit == commit)
            .map(|m| m.title)
            .unwrap_or(e.title);
        Ok(Some(LatestVersion { version: v, label: format!("v{v}"), title, time: e.time.to_rfc3339(), id: commit }))
    })
    .await
}

/// Files changed since the last version (disk + unsaved buffers), `library/` excluded.
pub async fn changed_files(state: &AppState, id: ProjectId) -> AppResult<Vec<String>> {
    let ctx = Ctx::from_state(state, id)?;
    let dirty = match state.write.existing(id) {
        Some(s) => s.store.lock().await.dirty_paths(),
        None => Vec::new(),
    };
    blocking(move || {
        if !ctx.root.join(".git").exists() {
            return Ok(Vec::new());
        }
        let base = last_version(&ctx.root)?.map(|(_, c)| c);
        // Paths only: this runs after every save. Word deltas (a diff of every
        // changed chapter against the last milestone) belong to the milestone UI.
        let mut out = vcs::changed_since(&ctx.root, base.as_deref(), &manuscript_scope())?;
        out.extend(dirty);
        out.sort();
        out.dedup();
        Ok(out)
    })
    .await
}

pub async fn file_text(state: &AppState, id: ProjectId, rev: String, path: String) -> AppResult<Option<String>> {
    let ctx = Ctx::from_state(state, id)?;
    blocking(move || vcs::file_at(&ctx.root, &rev, &path)).await
}

pub async fn compare_files(
    state: &AppState,
    id: ProjectId,
    base: String,
    target: Option<String>,
) -> AppResult<Vec<FileChangeDto>> {
    if target.is_none() {
        flush(state, id).await?;
    }
    let ctx = Ctx::from_state(state, id)?;
    blocking(move || {
        let set = match target {
            Some(t) => vcs::compare(&ctx.root, &base, &t)?,
            None => vcs::changes(&ctx.root, Some(&base), &Scope::All)?,
        };
        Ok(set
            .files
            .into_iter()
            .map(|f| FileChangeDto {
                path: f.path,
                status: match f.status {
                    vcs::ChangeStatus::Added => FileChangeStatus::Added,
                    vcs::ChangeStatus::Modified => FileChangeStatus::Modified,
                    vcs::ChangeStatus::Deleted => FileChangeStatus::Deleted,
                },
                words_added: f.words.added,
                words_removed: f.words.removed,
            })
            .collect())
    })
    .await
}

/// `HistoryKind` for a vcs kind (DTO mapping lives in `labels`).
pub fn kind_dto(k: Kind) -> HistoryKind {
    labels::kind(k, false)
}
