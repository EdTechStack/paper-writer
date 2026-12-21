//! Library indexing and background sync (Issue 3 §1.1, §1.3; owner: slice `library`):
//! keeps `app.db` (`store::library`) in step with `library/papers/*.toml`, writes
//! `refs.bib` debounced 300 ms after library changes, merges manual refs.bib edits,
//! rescans citations when chapters change, and extracts PDF full text once per PDF
//! (cached in `.thesis/cache/text/<sha>.txt.zst`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use library::LibraryService;
use library::service::content_hash;
use store::Store;
use store::library::IndexEntry;
use tw_core::project::MANIFEST_FILE;
use tw_core::{AppResult, ProjectId};

use crate::events::{LibraryChangeKind, LibraryChanged, ResearchEvent};
use crate::services::library_cites::{CiteCache, CiteSnapshot};
use crate::services::write::WriteSessions;
use crate::state::Notifier;

/// Debounce of refs.bib writes after library changes (§1.3).
const BIB_DEBOUNCE: Duration = Duration::from_millis(300);

/// Per-app library state (slice `library`).
#[derive(Default)]
pub struct LibraryState {
    /// Projects whose index was reconciled with the files this session.
    indexed: Mutex<HashSet<ProjectId>>,
    /// Papers added this session ("NEW" badge, fresh inspector).
    fresh: Mutex<HashMap<ProjectId, HashSet<String>>>,
    /// Citation scan caches + the last published snapshot.
    cites: Mutex<HashMap<ProjectId, (CiteCache, CiteSnapshot)>>,
    /// refs.bib syncs waiting for their debounce.
    bib_pending: Mutex<HashSet<ProjectId>>,
    /// Serializes refs.bib syncs (debounced task, watcher, [`flush_bib`]).
    bib_sync: tokio::sync::Mutex<()>,
    /// Undo tokens of removals → project.
    pub(crate) removals: Mutex<HashMap<String, ProjectId>>,
    /// [`spawn_index_all`] ran.
    all_started: std::sync::atomic::AtomicBool,
}

/// What background work needs (cloneable into tasks and the watcher thread).
#[derive(Clone)]
pub struct Ctx {
    pub lib: Arc<LibraryState>,
    pub store: Arc<Store>,
    pub notifier: Arc<dyn Notifier>,
    pub write: Arc<WriteSessions>,
    /// `--snapshot`: no background PDF text extraction (it can outlive the capture).
    pub snapshot: bool,
}

impl Ctx {
    pub fn from_state(state: &crate::state::AppState) -> Ctx {
        Ctx {
            lib: state.library.clone(),
            store: state.store.clone(),
            notifier: state.notifier(),
            write: state.write.clone(),
            snapshot: state.cli.snapshot.is_some(),
        }
    }

    pub fn emit(&self, project: ProjectId, kind: LibraryChangeKind, citekeys: Vec<String>) {
        self.notifier.research_event(ResearchEvent::LibraryChanged(LibraryChanged {
            project_id: project.to_string(),
            kind,
            citekeys,
        }));
    }
}

impl LibraryState {
    pub fn mark_fresh(&self, project: ProjectId, keys: &[String]) {
        self.fresh.lock().expect("fresh lock").entry(project).or_default().extend(keys.iter().cloned());
    }

    pub fn is_fresh(&self, project: ProjectId, key: &str) -> bool {
        self.fresh.lock().expect("fresh lock").get(&project).is_some_and(|s| s.contains(key))
    }

    pub fn rename_fresh(&self, project: ProjectId, old: &str, new: &str) {
        if let Some(s) = self.fresh.lock().expect("fresh lock").get_mut(&project)
            && s.remove(old)
        {
            s.insert(new.to_string());
        }
    }

    pub fn fresh_keys(&self, project: ProjectId) -> HashSet<String> {
        self.fresh.lock().expect("fresh lock").get(&project).cloned().unwrap_or_default()
    }

    /// Forget the reconciled state (Rebuild search index, project moved).
    pub fn invalidate(&self, project: ProjectId) {
        self.indexed.lock().expect("indexed lock").remove(&project);
        self.cites.lock().expect("cites lock").remove(&project);
    }
}

// ── Index reconciliation ───────────────────────────────────────────────────

/// Bring the index of a project in line with its paper files (only changed files are
/// re-read into SQLite). Returns the keys that changed. Blocking.
pub fn reconcile(store: &Store, project: ProjectId, root: &Path) -> AppResult<Vec<String>> {
    let svc = LibraryService::new(root);
    let files = svc.paper_files()?;
    let indexed = store.library_hashes(project)?;
    let on_disk: HashSet<&str> = files.iter().map(|(p, _)| p.citekey.as_str()).collect();
    let mut changed = Vec::new();
    let mut upserts = Vec::new();
    for (paper, hash) in files.iter() {
        if indexed.get(&paper.citekey) != Some(hash) {
            changed.push(paper.citekey.clone());
            upserts.push(IndexEntry { paper: paper.clone(), file_hash: hash.clone() });
        }
    }
    let removed: Vec<String> = indexed.keys().filter(|k| !on_disk.contains(k.as_str())).cloned().collect();
    changed.extend(removed.iter().cloned());
    store.library_upsert(project, upserts)?;
    store.library_delete(project, removed)?;
    store.library_set_collections(project, svc.collections().unwrap_or_default())?;
    Ok(changed)
}

/// Re-index specific papers after a mutation (missing files are removed). Blocking.
pub fn reindex_keys(store: &Store, project: ProjectId, root: &Path, keys: &[String]) -> AppResult<()> {
    let svc = LibraryService::new(root);
    let mut upserts = Vec::new();
    let mut removed = Vec::new();
    for key in keys {
        let path = svc.paper_path(key);
        match std::fs::read_to_string(&path) {
            Ok(text) => match library::PaperFile::parse(&text) {
                Ok(paper) if paper.citekey == *key => {
                    upserts.push(IndexEntry { paper, file_hash: content_hash(text.as_bytes()) })
                }
                Ok(_) | Err(_) => removed.push(key.clone()),
            },
            Err(_) => removed.push(key.clone()),
        }
    }
    store.library_upsert(project, upserts)?;
    store.library_delete(project, removed)
}

/// Reconcile once per session (first library access), then scan citations, adopt
/// refs.bib and start full-text extraction in the background.
pub async fn ensure_indexed(ctx: &Ctx, project: ProjectId, root: &Path) -> AppResult<()> {
    if ctx.lib.indexed.lock().expect("indexed lock").contains(&project) {
        return Ok(());
    }
    let store = ctx.store.clone();
    let r = root.to_path_buf();
    crate::services::blocking(move || reconcile(&store, project, &r).map(|_| ())).await?;
    ctx.lib.indexed.lock().expect("indexed lock").insert(project);
    reapply_cites(ctx, project, root).await;
    schedule_bib_sync(ctx, project, root.to_path_buf());
    spawn_fulltext(ctx, project, root.to_path_buf());
    Ok(())
}

/// Once per session: reconcile the library index of every registered project in the
/// background (All Papers count/list on 00B), then refresh the project list.
pub fn spawn_index_all(state: &crate::state::AppState) {
    if state.library.all_started.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let store = state.store.clone();
    let notifier = state.notifier();
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(projects) = store.all_projects() else { return };
        let mut any = false;
        for p in projects.into_iter().filter(|p| !p.missing) {
            match reconcile(&store, p.id, &p.path) {
                Ok(changed) => any |= !changed.is_empty(),
                Err(e) => tracing::debug!(project = %p.id, error = %e, "library index skipped"),
            }
        }
        if any {
            notifier.projects_changed();
        }
    });
}

// ── Citations ──────────────────────────────────────────────────────────────

/// Current citation snapshot (rescans changed files; open buffers win over disk).
pub async fn cites(ctx: &Ctx, project: ProjectId, root: &Path) -> CiteSnapshot {
    refresh_cites(ctx, project, root, false).await
}

/// Rescan; when the "Cited in" chips changed, update the index and (if `notify`) emit
/// `library://changed { kind: citations }`.
pub async fn refresh_cites(ctx: &Ctx, project: ProjectId, root: &Path, notify: bool) -> CiteSnapshot {
    let texts: HashMap<String, String> = match ctx.write.existing(project) {
        Some(s) => s.open_texts().await.into_iter().collect(),
        None => HashMap::new(),
    };
    let (snap, changed) = {
        let mut map = ctx.lib.cites.lock().expect("cites lock");
        let (cache, last) = map.entry(project).or_default();
        let snap = cache.scan(root, &texts);
        let changed = *last != snap;
        if changed {
            *last = snap.clone();
        }
        (snap, changed)
    };
    if changed {
        if let Err(e) = ctx.store.library_set_cited(project, snap.chips()) {
            tracing::warn!(error = %e, "updating cited-in failed");
        }
        if notify {
            ctx.emit(project, LibraryChangeKind::Citations, Vec::new());
        }
    }
    snap
}

/// Write the current "Cited in" chips to the index unconditionally (after papers were
/// (re)inserted: new rows start without chips).
pub async fn reapply_cites(ctx: &Ctx, project: ProjectId, root: &Path) {
    let snap = refresh_cites(ctx, project, root, false).await;
    if let Err(e) = ctx.store.library_set_cited(project, snap.chips()) {
        tracing::warn!(error = %e, "updating cited-in failed");
    }
}

// ── refs.bib ───────────────────────────────────────────────────────────────

/// Write refs.bib 300 ms after the last library change (coalesced per project).
pub fn schedule_bib_sync(ctx: &Ctx, project: ProjectId, root: PathBuf) {
    if !ctx.lib.bib_pending.lock().expect("bib lock").insert(project) {
        return;
    }
    let ctx = ctx.clone();
    crate::services::write::spawn(async move {
        tokio::time::sleep(BIB_DEBOUNCE).await;
        // Take the sync lock before leaving `pending`, so [`flush_bib`] can't slip in between.
        let _sync = ctx.lib.bib_sync.lock().await;
        ctx.lib.bib_pending.lock().expect("bib lock").remove(&project);
        if let Err(e) = sync_bib_locked(&ctx, project, root).await {
            tracing::warn!(error = %e, "refs.bib sync failed");
        }
    });
}

/// Wait for a scheduled refs.bib write of `project` (if any), then sync now. After this
/// returns no debounced sync of the project is pending or running.
pub async fn flush_bib(ctx: &Ctx, project: ProjectId, root: PathBuf) -> AppResult<library::service::BibSync> {
    while ctx.lib.bib_pending.lock().expect("bib lock").contains(&project) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    sync_bib_now(ctx, project, root).await
}

/// Merge manual refs.bib edits into the library and write the normalized refs.bib now.
pub async fn sync_bib_now(ctx: &Ctx, project: ProjectId, root: PathBuf) -> AppResult<library::service::BibSync> {
    let _sync = ctx.lib.bib_sync.lock().await;
    sync_bib_locked(ctx, project, root).await
}

async fn sync_bib_locked(ctx: &Ctx, project: ProjectId, root: PathBuf) -> AppResult<library::service::BibSync> {
    let store = ctx.store.clone();
    let r = root.clone();
    let out = crate::services::blocking(move || {
        let out = LibraryService::new(&r).sync_bib()?;
        if !out.changed.is_empty() {
            reindex_keys(&store, project, &r, &out.changed)?;
        }
        Ok(out)
    })
    .await?;
    if !out.unparsable.is_empty() {
        tracing::info!(keys = ?out.unparsable, "refs.bib has entries that don't parse; left as written");
    }
    if !out.changed.is_empty() {
        ctx.emit(project, LibraryChangeKind::Reindexed, out.changed.clone());
    } else if out.wrote {
        // Foreign entries / health may have changed.
        ctx.emit(project, LibraryChangeKind::Citations, Vec::new());
    }
    Ok(out)
}

// ── Watcher ────────────────────────────────────────────────────────────────

/// Project watcher callback (`fs://changed`), any thread. Our own writes are no-ops
/// here: indexed hashes match and refs.bib is already normalized.
pub fn on_fs_changed(ctx: &Ctx, project: ProjectId, root: &Path, paths: &[String]) {
    let papers = paths.iter().any(|p| p.starts_with("library/papers/") && p.ends_with(".toml"));
    let bib = paths.iter().any(|p| p == library::bib::REFS_BIB);
    let manifest = paths.iter().any(|p| p == MANIFEST_FILE);
    let docs = paths.iter().any(|p| doc_tools::Lang::is_prose_path(p));
    if !(papers || bib || manifest || docs) || !ctx.lib.indexed.lock().expect("indexed lock").contains(&project) {
        return;
    }
    let ctx = ctx.clone();
    let root = root.to_path_buf();
    crate::services::write::spawn(async move {
        if papers || manifest {
            let store = ctx.store.clone();
            let r = root.clone();
            match crate::services::blocking(move || reconcile(&store, project, &r)).await {
                Ok(changed) if !changed.is_empty() => {
                    reapply_cites(&ctx, project, &root).await;
                    ctx.emit(project, LibraryChangeKind::Reindexed, changed);
                    schedule_bib_sync(&ctx, project, root.clone());
                }
                Ok(_) if manifest => ctx.emit(project, LibraryChangeKind::Collections, Vec::new()),
                Ok(_) => {}
                Err(e) => tracing::warn!(error = %e, "library reindex failed"),
            }
        }
        if bib {
            schedule_bib_sync(&ctx, project, root.clone());
        }
        if docs {
            refresh_cites(&ctx, project, &root, true).await;
        }
    });
}

// ── Full text ──────────────────────────────────────────────────────────────

fn text_cache_path(root: &Path, sha: &str) -> PathBuf {
    root.join(".thesis/cache/text").join(format!("{sha}.txt.zst"))
}

/// Text of a stored PDF: the zstd cache, else PDFium (`pdf` crate), cached afterwards.
pub fn pdf_full_text(root: &Path, sha: &str) -> AppResult<String> {
    let cache = text_cache_path(root, sha);
    if let Ok(bytes) = std::fs::read(&cache)
        && let Ok(text) = zstd::decode_all(&bytes[..])
    {
        return Ok(String::from_utf8_lossy(&text).into_owned());
    }
    let pages = pdf::PdfEngine::global().full_text(&root.join(library::model::pdf_rel_path(sha)))?;
    let text = pages.join("\n\n");
    if let Ok(z) = zstd::encode_all(text.as_bytes(), 3) {
        let _ = tw_core::fsutil::write_atomic(&cache, &z);
    }
    Ok(text)
}

/// Index the full text of PDFs that don't have it yet (one background pass).
pub fn spawn_fulltext(ctx: &Ctx, project: ProjectId, root: PathBuf) {
    if ctx.snapshot {
        return;
    }
    let store = ctx.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Ok(missing) = store.library_missing_fulltext(project) else { return };
        for (key, sha) in missing {
            match pdf_full_text(&root, &sha) {
                Ok(text) if !text.trim().is_empty() => {
                    if let Err(e) = store.library_set_fulltext(project, key, text) {
                        tracing::warn!(error = %e, "storing full text failed");
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    // PDF engine unavailable (or a broken PDF): try again next session.
                    tracing::debug!(error = %e, sha, "no full text");
                    if e.message.contains("not available") {
                        return;
                    }
                }
            }
        }
    });
}
