//! Import orchestration (Issue 3 §2; owner: slice `import`): bounded worker pool (4),
//! offline retry queue, progress batching (≤ 1 `import://progress` per frame per batch),
//! 01C lookup cache, staged onboarding import (runs into the first project created;
//! hooked into `services::projects::create`), Citations "Fetch from Crossref".
//!
//! Per-item work lives in `library::import::pipeline`; this module schedules it, reports
//! progress and hands written papers to the library index (`NEW` rows, refs.bib).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use library::LibraryService;
use library::import::http::{Http, HttpConfig};
use library::import::meta::{AuthorEvidence, Meta};
use library::import::parse::{self, Query};
use library::import::pipeline::{ItemInput, ItemOptions, Outcome, Pipeline, candidate};
use library::import::resolve::{Endpoints, Hints, Resolution, Resolver};
use library::import::*;
use tokio::sync::Semaphore;
use tw_core::settings::{Settings, StagedLibraryImport};
use tw_core::{AppError, AppResult, ProjectId, fsutil};

use crate::events::{ImportProgressEvent, LibraryChangeKind as Kind, ResearchEvent};
use crate::services::blocking;
use crate::services::library_index::{Ctx, ensure_indexed, spawn_fulltext};
use crate::services::write::spawn;
use crate::state::AppState;

/// Items imported at once (§2.2).
const POOL: usize = 4;
/// A row says "Fetching metadata…" this long before it turns "Offline · will retry".
const OFFLINE_AFTER: Duration = Duration::from_secs(10);
/// Offline items are retried this often.
const RETRY_EVERY: Duration = Duration::from_secs(30);
/// Progress events are coalesced to at most one per frame per batch.
const FRAME: Duration = Duration::from_millis(16);
/// 01C: an open-access PDF that takes longer is fetched again on "Add Paper".
const LOOKUP_PDF_TIMEOUT: Duration = Duration::from_secs(6);

/// Worker pool, batches, retry queue, lookup cache. Slice-owned.
pub struct ImportState {
    /// The shared resolver client (rebuilt when the Unpaywall email changes, which is
    /// also Crossref's polite-pool `mailto`).
    http: Mutex<Option<(Option<String>, Arc<Http>)>>,
    pool: Arc<Semaphore>,
    batches: Mutex<HashMap<String, Arc<Batch>>>,
    /// 01C results per (project, query).
    lookups: Mutex<HashMap<String, Cached>>,
    retrying: AtomicBool,
    /// Tests point the resolvers at a mock server.
    pub(crate) endpoints: Mutex<Option<Endpoints>>,
    /// Shorter delays in tests.
    pub(crate) offline_after: Mutex<Duration>,
}

impl Default for ImportState {
    fn default() -> Self {
        ImportState {
            http: Mutex::new(None),
            pool: Arc::new(Semaphore::new(POOL)),
            batches: Mutex::new(HashMap::new()),
            lookups: Mutex::new(HashMap::new()),
            retrying: AtomicBool::new(false),
            endpoints: Mutex::new(None),
            offline_after: Mutex::new(OFFLINE_AFTER),
        }
    }
}

#[derive(Clone)]
struct Cached {
    result: LookupResult,
    meta: Option<Meta>,
    /// Downloaded open-access PDF (in `<cache>/import`).
    pdf: Option<PathBuf>,
    /// URL of the downloaded PDF (for "Download again" later).
    pdf_url: Option<String>,
}

impl ImportState {
    /// Rows still importing in a project ("2 importing").
    pub fn importing(&self, project: ProjectId) -> u32 {
        let batches = self.batches.lock().expect("batches lock");
        batches
            .values()
            .filter(|b| b.project == project)
            .map(|b| {
                b.items
                    .lock()
                    .expect("items lock")
                    .iter()
                    .filter(|i| {
                        matches!(i.pending.state, PendingState::Queued | PendingState::Fetching | PendingState::Offline)
                    })
                    .count() as u32
            })
            .sum()
    }
}

/// Everything background work needs (cloneable into tasks).
#[derive(Clone)]
struct Env {
    ctx: Ctx,
    import: Arc<ImportState>,
    settings: Settings,
    cache: PathBuf,
    /// Issue 4: import batches become history entries.
    vcs: Arc<crate::services::vcs::VcsState>,
    /// Commit identity + frozen clock for the batch's history entry.
    vcs_author: vcs::Author,
    frozen_now: Option<DateTime<Utc>>,
}

impl Env {
    fn of(state: &AppState) -> Env {
        Env {
            ctx: Ctx::from_state(state),
            import: state.import.clone(),
            settings: state.settings(),
            cache: state.paths.cache.clone(),
            vcs: state.vcs.clone(),
            vcs_author: crate::services::vcs::author(state),
            frozen_now: state.frozen_now(),
        }
    }

    fn http(&self) -> Arc<Http> {
        let email = self.settings.library.unpaywall_email.clone().filter(|e| e.contains('@'));
        let mut slot = self.import.http.lock().expect("http lock");
        if let Some((e, h)) = slot.as_ref()
            && *e == email
        {
            return h.clone();
        }
        let http = Arc::new(Http::new(HttpConfig::new(Some(self.cache.join("http")), email.as_deref())));
        *slot = Some((email, http.clone()));
        http
    }

    fn resolver(&self) -> Resolver {
        let lib = &self.settings.library;
        let mut r = Resolver::new(self.http(), lib.sources.clone(), lib.unpaywall_email.clone());
        if let Some(e) = self.import.endpoints.lock().expect("endpoints lock").clone() {
            r.endpoints = e;
        }
        r
    }

    fn pipeline(&self, root: &Path) -> Pipeline {
        Pipeline { root: root.to_path_buf(), resolver: Arc::new(self.resolver()), tmp_dir: self.cache.join("import") }
    }

    fn options(&self) -> ItemOptions {
        ItemOptions {
            pattern: self.settings.citations.citekey_pattern.clone(),
            fetch_open_access: self.settings.library.fetch_open_access,
            ..Default::default()
        }
    }
}

fn root_of(state: &AppState, project: ProjectId) -> AppResult<PathBuf> {
    Ok(state.store.require_project(project)?.path)
}

// ── Batches ────────────────────────────────────────────────────────────────

struct Item {
    pending: PendingImport,
    input: ItemInput,
    opts: ItemOptions,
    started: Option<Instant>,
}

struct Batch {
    id: String,
    project: ProjectId,
    root: PathBuf,
    items: Mutex<Vec<Item>>,
    /// Indices changed since the last event.
    dirty: Mutex<Vec<usize>>,
    cancelled: AtomicBool,
    started: Instant,
    /// A flusher task is running.
    flushing: AtomicBool,
}

impl Batch {
    fn set(&self, i: usize, state: PendingState, message: Option<String>, citekey: Option<String>) {
        {
            let mut items = self.items.lock().expect("items lock");
            let it = &mut items[i];
            it.pending.state = state;
            it.pending.message = message;
            if citekey.is_some() {
                it.pending.citekey = citekey;
            }
            if state == PendingState::Fetching {
                it.started.get_or_insert_with(Instant::now);
            }
        }
        let mut d = self.dirty.lock().expect("dirty lock");
        if !d.contains(&i) {
            d.push(i);
        }
    }

    fn settled(&self) -> bool {
        self.items
            .lock()
            .expect("items lock")
            .iter()
            .all(|i| !matches!(i.pending.state, PendingState::Queued | PendingState::Fetching))
    }

    fn progress(&self, finished: bool) -> ImportProgress {
        let dirty: Vec<usize> = std::mem::take(&mut *self.dirty.lock().expect("dirty lock"));
        let items = self.items.lock().expect("items lock");
        let total = items.len() as u32;
        let count = |s: PendingState| items.iter().filter(|i| i.pending.state == s).count() as u32;
        let (added, dups, failed, offline) = (
            count(PendingState::Done),
            count(PendingState::Duplicate),
            count(PendingState::Failed),
            count(PendingState::Offline),
        );
        let done = added + dups + failed;
        let elapsed = self.started.elapsed().as_secs_f32();
        let eta_secs =
            (done > 0 && done < total).then(|| (elapsed / done as f32 * (total - done) as f32).ceil() as u32);
        let summary = finished.then(|| summary(added, dups, failed, offline));
        ImportProgress {
            project_id: self.project.to_string(),
            batch_id: self.id.clone(),
            done,
            total,
            eta_secs,
            items: dirty.into_iter().filter_map(|i| items.get(i).map(|x| x.pending.clone())).collect(),
            finished,
            summary,
        }
    }
}

/// "Imported 212 papers · 2 duplicates · 1 offline, will retry".
fn summary(added: u32, dups: u32, failed: u32, offline: u32) -> String {
    let papers = if added == 1 { "paper" } else { "papers" };
    let mut s = format!("Imported {added} {papers}");
    if dups > 0 {
        s.push_str(&format!(" · {dups} duplicate{}", if dups == 1 { "" } else { "s" }));
    }
    if failed > 0 {
        s.push_str(&format!(" · {failed} failed"));
    }
    if offline > 0 {
        s.push_str(&format!(" · {offline} offline, will retry"));
    }
    s
}

fn emit(env: &Env, p: ImportProgress) {
    env.ctx.notifier.research_event(ResearchEvent::ImportProgress(ImportProgressEvent { progress: p }));
}

/// Start a batch: rows appear at once (`Queued`), items run on the pool.
fn start(env: &Env, project: ProjectId, root: PathBuf, inputs: Vec<(ItemInput, ItemOptions)>) -> ImportBatch {
    let id = ulid::Ulid::new().to_string();
    let items: Vec<Item> = inputs
        .into_iter()
        .enumerate()
        .map(|(n, (input, opts))| Item {
            pending: PendingImport {
                id: format!("{id}-{n}"),
                batch_id: id.clone(),
                label: input.label(),
                state: PendingState::Queued,
                message: None,
                citekey: None,
            },
            input,
            opts,
            started: None,
        })
        .collect();
    let rows: Vec<PendingImport> = items.iter().map(|i| i.pending.clone()).collect();
    let n = items.len();
    let batch = Arc::new(Batch {
        id: id.clone(),
        project,
        root,
        items: Mutex::new(items),
        dirty: Mutex::new(Vec::new()),
        cancelled: AtomicBool::new(false),
        started: Instant::now(),
        flushing: AtomicBool::new(false),
    });
    env.import.batches.lock().expect("batches lock").insert(id.clone(), batch.clone());
    run_items(env, &batch, (0..n).collect());
    ImportBatch { batch_id: id, items: rows }
}

/// Run `indices` of a batch on the pool and report until they settle.
fn run_items(env: &Env, batch: &Arc<Batch>, indices: Vec<usize>) {
    let pipeline = Arc::new(env.pipeline(&batch.root));
    for i in indices {
        let (env, batch, pipeline) = (env.clone(), batch.clone(), pipeline.clone());
        spawn(async move { run_item(&env, &batch, &pipeline, i).await });
    }
    flush(env, batch);
}

async fn run_item(env: &Env, batch: &Arc<Batch>, pipeline: &Pipeline, i: usize) {
    let Ok(permit) = env.import.pool.clone().acquire_owned().await else { return };
    if batch.cancelled.load(Ordering::SeqCst) {
        batch.set(i, PendingState::Failed, Some("Cancelled".into()), None);
        return;
    }
    batch.set(i, PendingState::Fetching, None, None);
    let (input, opts) = {
        let items = batch.items.lock().expect("items lock");
        (items[i].input.clone(), items[i].opts.clone())
    };
    let outcome = pipeline.process(&input, &opts).await;
    drop(permit);
    match outcome {
        Outcome::Added { citekey, message } => {
            papers_added(&env.ctx, batch.project, &batch.root, vec![citekey.clone()]).await;
            batch.set(i, PendingState::Done, message, Some(citekey));
        }
        Outcome::Duplicate { citekey } => {
            batch.set(i, PendingState::Duplicate, Some("Already in library".into()), Some(citekey));
        }
        Outcome::Failed(m) => batch.set(i, PendingState::Failed, Some(m), None),
        Outcome::Offline => {
            // Keep "Fetching metadata…" for 10 s before saying "Offline · will retry".
            let after = *env.import.offline_after.lock().expect("offline lock");
            let started = batch.items.lock().expect("items lock")[i].started.unwrap_or_else(Instant::now);
            let wait = after.saturating_sub(started.elapsed());
            tokio::time::sleep(wait).await;
            batch.set(i, PendingState::Offline, Some("Offline · will retry".into()), None);
            schedule_retry(env);
        }
    }
}

/// Coalesce item changes into ≤ 1 event per frame; the last one says `finished`.
fn flush(env: &Env, batch: &Arc<Batch>) {
    if batch.flushing.swap(true, Ordering::SeqCst) {
        return;
    }
    let (env, batch) = (env.clone(), batch.clone());
    spawn(async move {
        loop {
            tokio::time::sleep(FRAME).await;
            let settled = batch.settled();
            let has_dirty = !batch.dirty.lock().expect("dirty lock").is_empty();
            if settled {
                batch.flushing.store(false, Ordering::SeqCst);
                emit(&env, batch.progress(true));
                forget_if_done(&env, &batch);
                return;
            }
            if has_dirty {
                emit(&env, batch.progress(false));
            }
        }
    });
}

/// Batches without offline items are dropped once settled.
fn forget_if_done(env: &Env, batch: &Batch) {
    let offline = batch.items.lock().expect("items lock").iter().any(|i| i.pending.state == PendingState::Offline);
    if !offline {
        env.import.batches.lock().expect("batches lock").remove(&batch.id);
    }
}

/// Offline items of `project` (all projects: `None`) go back on the pool.
fn retry_offline(env: &Env, project: Option<ProjectId>) -> usize {
    let batches: Vec<Arc<Batch>> = env.import.batches.lock().expect("batches lock").values().cloned().collect();
    let mut n = 0;
    for b in batches.into_iter().filter(|b| project.is_none_or(|p| p == b.project)) {
        let idx: Vec<usize> = {
            let mut items = b.items.lock().expect("items lock");
            items
                .iter_mut()
                .enumerate()
                .filter(|(_, i)| i.pending.state == PendingState::Offline)
                .map(|(n, i)| {
                    i.started = None;
                    n
                })
                .collect()
        };
        if idx.is_empty() {
            continue;
        }
        n += idx.len();
        for &i in &idx {
            b.set(i, PendingState::Queued, None, None);
        }
        run_items(env, &b, idx);
    }
    n
}

/// One background loop retries offline items every 30 s until none are left.
fn schedule_retry(env: &Env) {
    if env.import.retrying.swap(true, Ordering::SeqCst) {
        return;
    }
    let env = env.clone();
    spawn(async move {
        loop {
            tokio::time::sleep(RETRY_EVERY).await;
            if retry_offline(&env, None) == 0 {
                env.import.retrying.store(false, Ordering::SeqCst);
                return;
            }
        }
    });
}

/// Index new papers, mark them NEW, write refs.bib, emit `library://changed` `added`.
async fn papers_added(ctx: &Ctx, project: ProjectId, root: &Path, keys: Vec<String>) {
    if let Err(e) = ensure_indexed(ctx, project, root).await {
        tracing::warn!(error = %e, "library index unavailable");
    }
    ctx.lib.mark_fresh(project, &keys);
    crate::services::library::changed(ctx, project, root, Kind::Added, keys, true).await;
    spawn_fulltext(ctx, project, root.to_path_buf());
}

/// New collections in `thesis.toml` → index + `library://changed` `collections`.
async fn collections_changed(ctx: &Ctx, project: ProjectId, root: &Path) -> AppResult<()> {
    let r = root.to_path_buf();
    let defs = blocking(move || LibraryService::new(&r).collections()).await?;
    ctx.store.library_set_collections(project, defs)?;
    ctx.emit(project, Kind::Collections, Vec::new());
    Ok(())
}

// ── Sources → items ────────────────────────────────────────────────────────

/// PDFs under `path` (recursive, hidden entries skipped).
fn pdfs_in(path: &Path, out: &mut Vec<PathBuf>) {
    let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
    if path.is_dir() {
        if hidden {
            return;
        }
        let Ok(rd) = std::fs::read_dir(path) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for e in entries {
            pdfs_in(&e, out);
        }
    } else if !hidden && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        out.push(path.to_path_buf());
    }
}

fn is_bib(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bib"))
}

fn bib_items(path: &Path, opts: &ItemOptions, now: DateTime<Utc>) -> AppResult<Vec<(ItemInput, ItemOptions)>> {
    let (papers, failed) = bibtex_file::read_bib_file(path, now)?;
    if !failed.is_empty() {
        tracing::info!(count = failed.len(), "BibTeX entries skipped");
    }
    Ok(papers.into_iter().map(|p| (ItemInput::Imported(Box::new(p)), opts.clone())).collect())
}

pub async fn paths(state: &AppState, project_id: ProjectId, paths: Vec<String>) -> AppResult<ImportBatch> {
    let env = Env::of(state);
    let root = root_of(state, project_id)?;
    let opts = env.options();
    let now = state.now();
    let o = opts.clone();
    let inputs = blocking(move || {
        let mut inputs = Vec::new();
        for p in paths {
            let p = PathBuf::from(p);
            if is_bib(&p) {
                inputs.extend(bib_items(&p, &o, now)?);
                continue;
            }
            let mut pdfs = Vec::new();
            pdfs_in(&p, &mut pdfs);
            inputs.extend(pdfs.into_iter().map(|f| (ItemInput::Pdf(f), o.clone())));
        }
        Ok(inputs)
    })
    .await?;
    if inputs.is_empty() {
        return Err(AppError::invalid("No PDFs or BibTeX files to import"));
    }
    Ok(start(&env, project_id, root, inputs))
}

pub async fn paste(state: &AppState, project_id: ProjectId, text: String) -> AppResult<ImportBatch> {
    let env = Env::of(state);
    let root = root_of(state, project_id)?;
    let opts = env.options();
    let mut inputs = Vec::new();
    for q in parse::paste_items(&text) {
        match q {
            // Every entry of pasted BibTeX is its own row.
            Query::Bibtex(t) => {
                let (papers, _) = bibtex_file::papers_from_bib_text(&t, &root, state.now());
                inputs.extend(papers.into_iter().map(|p| (ItemInput::Imported(Box::new(p)), opts.clone())));
            }
            q => inputs.push((ItemInput::Query(q), opts.clone())),
        }
    }
    if inputs.is_empty() {
        return Err(AppError::invalid("Paste a DOI, arXiv link or BibTeX"));
    }
    Ok(start(&env, project_id, root, inputs))
}

// ── 01C lookup + Add Paper ─────────────────────────────────────────────────

fn lookup_key(project: ProjectId, q: &Query) -> String {
    format!("{project}|{}", q.key())
}

pub async fn lookup(state: &AppState, project_id: ProjectId, query: String) -> AppResult<LookupResult> {
    let q = parse::classify(&query);
    if matches!(q, Query::Invalid | Query::Bibtex(_)) {
        return Ok(LookupResult { query, status: LookupStatus::Invalid, candidate: None });
    }
    let key = lookup_key(project_id, &q);
    if let Some(c) = state.import.lookups.lock().expect("lookups lock").get(&key) {
        return Ok(LookupResult { query, ..c.result.clone() });
    }
    let env = Env::of(state);
    let root = root_of(state, project_id)?;
    let pipeline = env.pipeline(&root);
    let (status, meta, existing) = pipeline.lookup(&q).await?;
    let mut pdf_file = None;
    let mut pdf_url = None;
    let candidate = match (&meta, status) {
        (Some(m), LookupStatus::Found) => {
            let citekey = pipeline.proposed_key(m, &env.settings.citations.citekey_pattern).await?;
            let mut pdf = None;
            let mut thumb = None;
            if env.settings.library.fetch_open_access {
                match tokio::time::timeout(LOOKUP_PDF_TIMEOUT, pipeline.fetch_pdf(m)).await {
                    Ok(Ok(Some((path, pages, url)))) => {
                        thumb = lookup_thumb(state, project_id, &path).await;
                        pdf = Some(PdfAvailability { open_access: true, pages });
                        pdf_file = Some(path);
                        pdf_url = Some(url);
                    }
                    // Still downloading: "PDF found", fetched again on Add.
                    Err(_) if m.arxiv.is_some() || m.pdf_url.is_some() => {
                        pdf = Some(PdfAvailability { open_access: true, pages: None })
                    }
                    Ok(Err(e)) => tracing::debug!(error = %e, "lookup PDF"),
                    _ => {}
                }
            }
            Some(candidate(m, citekey, pdf, thumb))
        }
        (Some(m), LookupStatus::Duplicate) => Some(candidate(m, existing.unwrap_or_default(), None, None)),
        _ => None,
    };
    let result = LookupResult { query: query.clone(), status, candidate };
    if status != LookupStatus::Offline {
        state
            .import
            .lookups
            .lock()
            .expect("lookups lock")
            .insert(key, Cached { result: result.clone(), meta, pdf: pdf_file, pdf_url });
    }
    Ok(result)
}

/// Render the downloaded PDF's thumbnail into the paper thumbnail cache (keyed by sha),
/// so `twthumb://paper/…` shows it before the paper exists.
async fn lookup_thumb(state: &AppState, project: ProjectId, pdf: &Path) -> Option<String> {
    let p = pdf.to_path_buf();
    let (_, sha) = blocking(move || pdf::hash_file(&p)).await.ok()?;
    crate::services::reader::ensure_thumbnail(state, pdf, &sha).ok()?;
    Some(format!("twthumb://paper/{project}/{sha}"))
}

pub async fn add(state: &AppState, project_id: ProjectId, request: AddPaperRequest) -> AppResult<AddedPaper> {
    let q = parse::classify(&request.query);
    if matches!(q, Query::Invalid | Query::Bibtex(_)) {
        return Err(AppError::invalid("Paste a DOI, arXiv link or title"));
    }
    let key = lookup_key(project_id, &q);
    let cached = state.import.lookups.lock().expect("lookups lock").get(&key).cloned();
    let cached = match cached {
        Some(c) => c,
        None => {
            lookup(state, project_id, request.query.clone()).await?;
            state
                .import
                .lookups
                .lock()
                .expect("lookups lock")
                .get(&key)
                .cloned()
                .ok_or_else(|| AppError::network("You're offline"))?
        }
    };
    let env = Env::of(state);
    let root = root_of(state, project_id)?;
    let Some(meta) = cached.meta.clone() else { return Err(AppError::not_found("No match: add manually")) };
    if cached.result.status == LookupStatus::Duplicate {
        let k = cached.result.candidate.as_ref().map(|c| c.citekey.clone()).unwrap_or_default();
        let row = state.store.library_rows(project_id, std::slice::from_ref(&k))?.into_iter().next();
        let row = row.ok_or_else(|| AppError::invalid("Already in library").with_detail(k.clone()))?;
        return Ok(AddedPaper { row, pending: None });
    }
    // Collections: the chosen one + the To Read queue.
    let mut collections: Vec<String> = request.collection.clone().into_iter().collect();
    if request.to_read {
        let r = root.clone();
        if let Some(q) = blocking(move || LibraryService::new(&r).queue_collection()).await? {
            collections.push(q);
        }
    }
    let has_pdf = cached.pdf.as_ref().is_some_and(|p| p.is_file());
    let opts = ItemOptions {
        collections,
        citekey: request.citekey.clone().filter(|k| !k.trim().is_empty()),
        // A missing PDF is fetched in the background after the paper is written.
        fetch_open_access: false,
        ..env.options()
    };
    let pipeline = env.pipeline(&root);
    let outcome = pipeline
        .process(
            &ItemInput::Resolved {
                meta: Box::new(meta.clone()),
                pdf: cached.pdf.clone(),
                source_url: cached.pdf_url.clone(),
            },
            &opts,
        )
        .await;
    state.import.lookups.lock().expect("lookups lock").remove(&key);
    if let Some(p) = &cached.pdf {
        let _ = std::fs::remove_file(p);
    }
    let citekey = match outcome {
        Outcome::Added { citekey, .. } => citekey,
        Outcome::Duplicate { citekey } => {
            let row = state.store.library_rows(project_id, std::slice::from_ref(&citekey))?.into_iter().next();
            return row
                .map(|row| AddedPaper { row, pending: None })
                .ok_or_else(|| AppError::invalid("Already in library"));
        }
        Outcome::Failed(m) => return Err(AppError::invalid(m)),
        Outcome::Offline => return Err(AppError::network("You're offline")),
    };
    papers_added(&env.ctx, project_id, &root, vec![citekey.clone()]).await;
    let pending = (!has_pdf
        && env.settings.library.fetch_open_access
        && (meta.arxiv.is_some() || meta.pdf_url.is_some() || meta.doi.is_some()))
    .then(|| attach_pdf_later(&env, project_id, root.clone(), citekey.clone(), meta));
    let mut row = state
        .store
        .library_rows(project_id, std::slice::from_ref(&citekey))?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::internal("Paper was not indexed").with_detail(citekey.clone()))?;
    row.is_new = state.library.is_fresh(project_id, &citekey);
    Ok(AddedPaper { row, pending })
}

/// Download the open-access PDF of a written paper and attach it (01C "Add" before the
/// lookup's download finished). Progress arrives as a one-item batch.
fn attach_pdf_later(env: &Env, project: ProjectId, root: PathBuf, citekey: String, meta: Meta) -> PendingImport {
    let batch_id = ulid::Ulid::new().to_string();
    let pending = PendingImport {
        id: format!("{batch_id}-0"),
        batch_id: batch_id.clone(),
        label: citekey.clone(),
        state: PendingState::Fetching,
        message: Some("Downloading PDF…".into()),
        citekey: Some(citekey.clone()),
    };
    let env = env.clone();
    let p = pending.clone();
    spawn(async move {
        let pipeline = env.pipeline(&root);
        let mut done = p.clone();
        match pipeline.fetch_pdf(&meta).await {
            Ok(Some((file, _, url))) => {
                let (r, k, f) = (root.clone(), citekey.clone(), file.clone());
                let res = blocking(move || {
                    let svc = LibraryService::new(&r);
                    let sha = svc.store_pdf(&f)?;
                    let pages = pdf::PdfEngine::global().info(&svc.pdf_path(&sha)).map(|i| i.page_count).unwrap_or(0);
                    svc.update(&k, |paper| {
                        if !paper.attachments.iter().any(|a| a.sha == sha) {
                            let primary = paper.attachments.is_empty();
                            paper.attachments.push(library::model::Attachment {
                                sha,
                                pages,
                                primary,
                                source_url: Some(url.clone()),
                                file_name: Some(library::service::file_name_of(&f)),
                                ..Default::default()
                            });
                        }
                        Ok(())
                    })
                })
                .await;
                let _ = std::fs::remove_file(&file);
                match res {
                    Ok(_) => {
                        crate::services::library::changed(
                            &env.ctx,
                            project,
                            &root,
                            Kind::Updated,
                            vec![citekey],
                            false,
                        )
                        .await;
                        spawn_fulltext(&env.ctx, project, root.clone());
                        done.state = PendingState::Done;
                        done.message = None;
                    }
                    Err(e) => {
                        done.state = PendingState::Failed;
                        done.message = Some(e.message);
                    }
                }
            }
            Ok(None) => {
                done.state = PendingState::Done;
                done.message = Some("No open-access PDF".into());
            }
            Err(_) => {
                done.state = PendingState::Failed;
                done.message = Some("Couldn't download · Retry".into());
            }
        }
        emit(
            &env,
            ImportProgress {
                project_id: project.to_string(),
                batch_id,
                done: 1,
                total: 1,
                eta_secs: None,
                items: vec![done],
                finished: true,
                summary: None,
            },
        );
    });
    pending
}

// ── Bulk sources (01F, step 7) ─────────────────────────────────────────────

fn display_path(p: &Path) -> String {
    let s = p.display().to_string();
    match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && s.starts_with(&h) => format!("~{}", &s[h.len()..]),
        _ => s,
    }
}

fn scan_blocking(source: ImportSource) -> AppResult<ImportScan> {
    match &source {
        ImportSource::Zotero { path } => {
            let dir = zotero::resolve_dir(path.as_deref()).ok_or_else(|| AppError::not_found("Zotero not found"))?;
            let lib = zotero::open(&dir)?;
            Ok(ImportScan {
                display_path: display_path(&dir.join(zotero::DB_FILE)),
                items: lib.papers().count() as u32,
                pdfs: lib.pdf_count(),
                collections: lib.scanned_collections(),
                better_bibtex: lib.better_bibtex,
                annotations: lib.annotation_count(),
                source: ImportSource::Zotero { path: Some(dir) },
            })
        }
        ImportSource::Bibtex { path } => {
            let (items, pdfs) = bibtex_file::count_bib_file(path)?;
            Ok(ImportScan {
                display_path: display_path(path),
                items,
                pdfs,
                collections: Vec::new(),
                better_bibtex: false,
                annotations: 0,
                source,
            })
        }
        ImportSource::Folder { path } => {
            if !path.is_dir() {
                return Err(AppError::not_found("Folder not found").with_detail(path.display().to_string()));
            }
            let mut pdfs = Vec::new();
            pdfs_in(path, &mut pdfs);
            let n = pdfs.len() as u32;
            Ok(ImportScan {
                display_path: display_path(path),
                items: n,
                pdfs: n,
                collections: Vec::new(),
                better_bibtex: false,
                annotations: 0,
                source,
            })
        }
    }
}

pub async fn scan(_state: &AppState, source: ImportSource) -> AppResult<ImportScan> {
    blocking(move || scan_blocking(source)).await
}

pub async fn detect_zotero(_state: &AppState) -> AppResult<Option<ImportScan>> {
    blocking(|| {
        let Some(dir) = zotero::resolve_dir(None) else { return Ok(None) };
        Ok(scan_blocking(ImportSource::Zotero { path: Some(dir) }).ok())
    })
    .await
}

pub async fn run(
    state: &AppState,
    project_id: Option<ProjectId>,
    source: ImportSource,
    options: ImportOptions,
) -> AppResult<ImportBatch> {
    let Some(project) = project_id else { return stage(state, source).await };
    let env = Env::of(state);
    let root = root_of(state, project)?;
    run_into(&env, project, root, source, options, state.now()).await
}

async fn run_into(
    env: &Env,
    project: ProjectId,
    root: PathBuf,
    source: ImportSource,
    options: ImportOptions,
    now: DateTime<Utc>,
) -> AppResult<ImportBatch> {
    let source_kind = match &source {
        ImportSource::Zotero { .. } => "zotero",
        ImportSource::Bibtex { .. } => "bibtex",
        ImportSource::Folder { .. } => "folder",
    };
    let opts = ItemOptions { import_annotations: options.import_annotations, ..env.options() };
    let inputs = match source {
        ImportSource::Bibtex { path } => blocking(move || bib_items(&path, &opts, now)).await?,
        ImportSource::Folder { path } => {
            let o = opts.clone();
            blocking(move || {
                let mut pdfs = Vec::new();
                pdfs_in(&path, &mut pdfs);
                Ok(pdfs.into_iter().map(|p| (ItemInput::Pdf(p), o.clone())).collect::<Vec<_>>())
            })
            .await?
        }
        ImportSource::Zotero { path } => {
            let r = root.clone();
            let (inputs, created) = blocking(move || {
                let dir =
                    zotero::resolve_dir(path.as_deref()).ok_or_else(|| AppError::not_found("Zotero not found"))?;
                let lib = zotero::open(&dir)?;
                let selected = lib.selected(&options.collections);
                let mut opts = opts;
                let mut created = false;
                if options.import_collections {
                    let svc = LibraryService::new(&r);
                    let existing = svc.collections()?;
                    // The collections the selected items are in (or the chosen ones).
                    let mut ids: Vec<String> =
                        selected.iter().flat_map(|i| i.collections.iter().map(|c| c.to_string())).collect();
                    ids.sort();
                    ids.dedup();
                    if !options.collections.is_empty() {
                        ids.retain(|c| options.collections.contains(c));
                    }
                    for zid in ids {
                        let Some(name) = lib.collection_name(&zid) else { continue };
                        let ours = match existing.iter().find(|c| c.name.eq_ignore_ascii_case(name)) {
                            Some(c) => c.id.clone(),
                            None => {
                                created = true;
                                svc.collection_create(name, None)?.id
                            }
                        };
                        opts.collection_map.insert(zid, ours);
                    }
                }
                let inputs: Vec<(ItemInput, ItemOptions)> = selected
                    .into_iter()
                    .map(|i| {
                        (ItemInput::Imported(Box::new(lib.to_imported(i, options.import_annotations))), opts.clone())
                    })
                    .collect();
                Ok((inputs, created))
            })
            .await?;
            if created {
                collections_changed(&env.ctx, project, &root).await?;
            }
            inputs
        }
    };
    if inputs.is_empty() {
        return Err(AppError::invalid("Nothing to import"));
    }
    // Issue 4: the batch becomes one "Imported N papers from …" history entry.
    // Register first: staged onboarding imports run before the project is watched.
    env.vcs.register(crate::services::vcs::Ctx {
        project_id: project,
        root: root.clone(),
        store: env.ctx.store.clone(),
        notifier: env.ctx.notifier.clone(),
        author: env.vcs_author.clone(),
        frozen_now: env.frozen_now,
    });
    let (count, source) = (inputs.len() as u32, source_kind.to_string());
    env.vcs.note(project, crate::services::vcs::Activity::Import { count, source, collections: Vec::new() });
    Ok(start(env, project, root, inputs))
}

/// Onboarding step 7: remember the choice until the first project exists.
async fn stage(state: &AppState, source: ImportSource) -> AppResult<ImportBatch> {
    let scan = scan(state, source).await?;
    let (kind, path) = match &scan.source {
        ImportSource::Zotero { path } => ("zotero", path.clone().unwrap_or_default()),
        ImportSource::Bibtex { path } => ("bibtex", path.clone()),
        ImportSource::Folder { path } => ("folder", path.clone()),
    };
    let mut settings = state.settings();
    settings.onboarding.library_import = Some(StagedLibraryImport { source: kind.into(), path, items: scan.items });
    fsutil::write_toml_atomic(&state.paths.settings(), &settings)?;
    *state.settings.write().expect("settings lock") = settings;
    Ok(ImportBatch { batch_id: "staged".into(), items: Vec::new() })
}

/// Run the staged onboarding import into `project` (first project created). Called from
/// `services::projects::create`; runs in the background.
pub fn run_staged(state: &AppState, project: ProjectId, root: PathBuf) {
    let mut settings = state.settings();
    let Some(staged) = settings.onboarding.library_import.take() else { return };
    if let Err(e) = fsutil::write_toml_atomic(&state.paths.settings(), &settings) {
        tracing::warn!(error = %e, "clearing the staged import failed");
    }
    *state.settings.write().expect("settings lock") = settings;
    let source = match staged.source.as_str() {
        "zotero" => ImportSource::Zotero { path: Some(staged.path) },
        "bibtex" => ImportSource::Bibtex { path: staged.path },
        _ => ImportSource::Folder { path: staged.path },
    };
    let options = ImportOptions { collections: Vec::new(), import_collections: true, import_annotations: true };
    let env = Env::of(state);
    let now = state.now();
    spawn(async move {
        if let Err(e) = run_into(&env, project, root, source, options, now).await {
            tracing::warn!(error = %e, "staged library import failed");
        }
    });
}

pub async fn retry(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    retry_offline(&Env::of(state), Some(project_id));
    Ok(())
}

pub async fn cancel(state: &AppState, batch_id: String) -> AppResult<()> {
    if let Some(b) = state.import.batches.lock().expect("batches lock").get(&batch_id) {
        b.cancelled.store(true, Ordering::SeqCst);
        // Offline items won't be retried.
        let idx: Vec<usize> = b
            .items
            .lock()
            .expect("items lock")
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i.pending.state, PendingState::Offline))
            .map(|(n, _)| n)
            .collect();
        for i in idx {
            b.set(i, PendingState::Failed, Some("Cancelled".into()), None);
        }
    }
    Ok(())
}

// ── Citations "Fetch from Crossref" ────────────────────────────────────────

/// Fill the paper's missing fields from Crossref (DOI, else arXiv, else title + first
/// author). Returns the BibTeX names of the filled fields.
pub async fn fetch_crossref(state: &AppState, project: ProjectId, citekey: String) -> AppResult<Vec<String>> {
    let env = Env::of(state);
    let root = root_of(state, project)?;
    let r = root.clone();
    let k = citekey.clone();
    let paper = blocking(move || LibraryService::new(&r).paper(&k)).await?;
    let resolver = env.resolver();
    let hints = match (&paper.doi, &paper.arxiv) {
        (Some(d), _) => Hints::doi(d),
        (None, Some(a)) => Hints::arxiv(a),
        (None, None) => {
            let ev =
                if paper.authors.is_empty() { AuthorEvidence::None } else { AuthorEvidence::Names(&paper.authors) };
            Hints::title(&paper.title, ev)
        }
    };
    let meta = match resolver.resolve(hints).await {
        Resolution::Found(m) => *m,
        Resolution::NotFound => return Err(AppError::not_found("No match on Crossref")),
        Resolution::Offline => return Err(AppError::network("You're offline")),
    };
    let r = root.clone();
    let filled = blocking(move || {
        let (_, filled) = LibraryService::new(&r).update(&citekey, |p| {
            let f: Vec<String> = meta.fill_missing(p).into_iter().map(str::to_string).collect();
            p.needs_review = false;
            Ok(f)
        })?;
        Ok(filled)
    })
    .await?;
    let key = paper.citekey.clone();
    crate::services::library::changed(&env.ctx, project, &root, Kind::Updated, vec![key], true).await;
    Ok(filled)
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
