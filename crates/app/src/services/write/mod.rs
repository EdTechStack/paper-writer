//! Writing sessions (Issue 2 §1.3): per open project, the `DocumentStore`
//! (authoritative text of open files, UTF-16 ⇄ byte conversion, debounced
//! atomic writes, crash journal), the project's own engine, compile scheduling
//! and the events in `commands::{write, engine, outline}`.
//!
//! CONTRACT (Issue 2 lead): the public API of [`WriteSession`] used by other
//! services (front matter, export) is fixed:
//! [`WriteSessions::get`], [`WriteSession::text`], [`WriteSession::apply_edits`],
//! [`WriteSession::engine`], [`WriteSession::last_compile`],
//! [`WriteSession::flush`].
//!
//! Each session owns its **own** `EngineHost` (not `state.engines`, which the
//! thumbnail job shares across projects); at most [`MAX_ALIVE_ENGINES`] run at
//! once, the least recently used others are stopped (buffers stay).

pub mod engine;
pub mod engine_kind;
pub mod fileops;
pub mod files;
pub mod ide;
pub mod journal;
pub mod outline;
pub mod spell;
pub mod store;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::Duration;

use chrono::{DateTime, Utc};
use components::ComponentsManager;
use engine_host::{CompileResult, EngineConfig, EngineHost, Request, engine_binary_path};
use tokio::sync::mpsc;
use tw_core::project::{EngineKind, MANIFEST_FILE, Manifest};
use tw_core::settings::{EditorSettings, LatexSettings, LivePreview};
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::engine::{
    CompileEvent, DiagSeverity, DiagnosticDto, EngineState, EngineStatusEvent, PageInfo, ProjectWarningsEvent, hash_hex,
};
use crate::commands::outline::OutlineChanged;
use crate::commands::write::{ConflictChoice, DocChange, DocSnapshot, WriteSession as WriteSessionDto};
use crate::events::{DocExternal, DocExternalKind, DocPatched, DocSaved, WriteEvent};
use crate::services::diagnostics::{self, FixContext, FixTarget};
use crate::state::{AppState, Notifier};
use engine::{EngineMsg, EngineTx, PageCache};
use engine_kind::Engine;
use journal::{Journal, Recovery};
use store::{Doc, DocumentStore, check_rel_path, content_hash};

pub use store::ByteEdit;

pub use files::*;
pub use ide::*;
pub use journal::apply_demo_scenario;
pub use outline::*;
pub use spell::*;

/// Engines kept alive at once (LRU).
pub const MAX_ALIVE_ENGINES: usize = 2;
/// Debounced disk write after the last edit…
pub const SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
/// …but never later than this after the first unsaved edit.
pub const SAVE_MAX_DELAY: Duration = Duration::from_secs(5);
/// `outline://changed` after edits.
pub const OUTLINE_DEBOUNCE: Duration = Duration::from_millis(1000);
/// Project warnings (empty fields) follow typing without waiting for the engine.
pub const FIELD_WARNINGS_DEBOUNCE: Duration = Duration::from_millis(60);

/// Who made a Rust-side edit (for logging / History attribution later).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOrigin {
    FrontMatter,
    Outline,
    QuickFix,
    /// Issue 3: cite/quote insertions from the library, reader and notes (`doc_replace_text`).
    Research,
}

/// Spawn on the current runtime (commands, tests) or Tauri's (watcher thread).
pub(crate) fn spawn<F: Future<Output = ()> + Send + 'static>(f: F) {
    match tokio::runtime::Handle::try_current() {
        Ok(h) => {
            h.spawn(f);
        }
        Err(_) => {
            tauri::async_runtime::spawn(f);
        }
    }
}

type Alive = Arc<Mutex<Vec<Weak<WriteSession>>>>;

#[derive(Default)]
pub struct WriteSessions {
    sessions: Mutex<std::collections::HashMap<ProjectId, Arc<WriteSession>>>,
    /// Sessions with a running engine, least recently used first.
    alive: Alive,
    pub(crate) spell: spell::SpellCache,
}

/// `--scenario` → how a missing TeX package behaves (03M / 03M-offline).
fn scenario_install_mode(scenario: Option<&str>) -> latex_host::InstallMode {
    match scenario {
        Some(tw_demo::SCENARIO_INSTALL_PACKAGE_TEX) => latex_host::InstallMode::Pending,
        Some(tw_demo::SCENARIO_OFFLINE_PACKAGE_TEX) => latex_host::InstallMode::Offline,
        _ => latex_host::InstallMode::Auto,
    }
}

impl WriteSessions {
    /// The project's session, created on first use (does not start the engine).
    pub fn get(&self, state: &AppState, project_id: ProjectId) -> AppResult<Arc<WriteSession>> {
        let mut map = self.sessions.lock().expect("sessions lock");
        if let Some(s) = map.get(&project_id) {
            s.set_editor_settings(state.settings().editor);
            s.set_latex_settings(state.settings().latex);
            return Ok(s.clone());
        }
        let project = state.store.require_project(project_id)?;
        let read_only = tw_core::project::Project::open(&project.path).map(|p| p.read_only()).unwrap_or(false);
        let session = WriteSession::new(
            project_id,
            project.path.clone(),
            state.notifier(),
            state.components.clone(),
            state.settings().editor,
            state.settings().latex,
            state.frozen_now(),
            read_only,
            self.alive.clone(),
        );
        session.set_latex_install_mode(scenario_install_mode(state.cli.scenario.as_deref()));
        map.insert(project_id, session.clone());
        Ok(session)
    }

    /// An existing session (no creation).
    pub fn existing(&self, project_id: ProjectId) -> Option<Arc<WriteSession>> {
        self.sessions.lock().expect("sessions lock").get(&project_id).cloned()
    }

    pub fn remove(&self, project_id: ProjectId) -> Option<Arc<WriteSession>> {
        self.sessions.lock().expect("sessions lock").remove(&project_id)
    }

    pub fn all(&self) -> Vec<Arc<WriteSession>> {
        self.sessions.lock().expect("sessions lock").values().cloned().collect()
    }

    /// Quit: write every dirty buffer.
    pub async fn flush_all(&self) {
        for s in self.all() {
            if let Err(e) = s.flush().await {
                tracing::warn!(project = %s.project_id, error = %e, "flush on quit failed");
            }
        }
    }

    /// Project watcher callback, from any thread. Returns the paths that really
    /// changed outside the app: our own saves are recognised by content hash, so
    /// they must not echo back as `fs://changed` (UI refetches, project reindex).
    /// The session itself still reconciles every path (cheap no-op for own writes).
    pub fn on_fs_changed(&self, project_id: ProjectId, paths: Vec<String>) -> Vec<String> {
        let Some(s) = self.existing(project_id) else { return paths };
        let external = s.external_paths(&paths);
        spawn(async move { s.handle_external(paths).await });
        external
    }
}

pub struct WriteSession {
    pub project_id: ProjectId,
    root: PathBuf,
    pub(crate) notifier: Arc<dyn Notifier>,
    pub(crate) components: Arc<ComponentsManager>,
    editor: RwLock<EditorSettings>,
    latex: RwLock<LatexSettings>,
    /// Demo scenarios 03M (pending install) / 03M-offline (failure).
    latex_install_mode: Mutex<latex_host::InstallMode>,
    frozen_now: Option<DateTime<Utc>>,
    /// Shared read-only project: the engine runs, edits are rejected here too.
    read_only: bool,
    pub(crate) store: tokio::sync::Mutex<DocumentStore>,
    /// Edit generation: +1 per applied batch in any file (compile `rev`).
    seq: AtomicU64,
    /// Serializes engine start/stop.
    pub(crate) engine: tokio::sync::Mutex<Option<Arc<Engine>>>,
    /// The engine actor's inbox (set together with `engine`, under the store lock).
    tx: Mutex<Option<EngineTx>>,
    pub(crate) last_compile: Mutex<Option<CompileResult>>,
    last_event: Mutex<Option<CompileEvent>>,
    /// Last project-check warnings sent for this session: (seq, warnings).
    project_warnings: Mutex<(u64, Vec<DiagnosticDto>)>,
    last_ok_at: Mutex<Option<DateTime<Utc>>>,
    last_emitted: AtomicU64,
    pub(crate) pages: Mutex<PageCache>,
    pub(crate) render_lock: tokio::sync::Mutex<()>,
    /// One prefetch run at a time; compiles that arrive meanwhile are folded into it.
    pub(crate) prefetching: AtomicBool,
    pub(crate) render_pages_supported: AtomicBool,
    pub(crate) viewport: Mutex<Vec<u32>>,
    pub(crate) fonts: Mutex<Option<Vec<String>>>,
    pub(crate) spell_ignored: Mutex<HashSet<String>>,
    timers: mpsc::UnboundedSender<TimerMsg>,
    alive: Alive,
}

enum TimerMsg {
    /// A compile finished: look for empty fields in files changed outside the editor.
    Compiled,
    Edited {
        path: String,
    },
}

impl WriteSession {
    #[allow(clippy::too_many_arguments)]
    fn new(
        project_id: ProjectId,
        root: PathBuf,
        notifier: Arc<dyn Notifier>,
        components: Arc<ComponentsManager>,
        editor: EditorSettings,
        latex: LatexSettings,
        frozen_now: Option<DateTime<Utc>>,
        read_only: bool,
        alive: Alive,
    ) -> Arc<Self> {
        let (timers, timer_rx) = mpsc::unbounded_channel();
        let session = Arc::new(WriteSession {
            project_id,
            root,
            notifier,
            components,
            editor: RwLock::new(editor),
            latex: RwLock::new(latex),
            latex_install_mode: Mutex::new(latex_host::InstallMode::Auto),
            frozen_now,
            read_only,
            store: tokio::sync::Mutex::default(),
            seq: AtomicU64::new(0),
            engine: tokio::sync::Mutex::new(None),
            tx: Mutex::new(None),
            last_compile: Mutex::new(None),
            last_event: Mutex::new(None),
            project_warnings: Mutex::new((0, Vec::new())),
            last_ok_at: Mutex::new(None),
            last_emitted: AtomicU64::new(0),
            pages: Mutex::default(),
            render_lock: tokio::sync::Mutex::new(()),
            prefetching: AtomicBool::new(false),
            render_pages_supported: AtomicBool::new(true),
            viewport: Mutex::new(Vec::new()),
            fonts: Mutex::new(None),
            spell_ignored: Mutex::default(),
            timers,
            alive,
        });
        spawn(run_timers(Arc::downgrade(&session), timer_rx));
        session
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn now(&self) -> DateTime<Utc> {
        self.frozen_now.unwrap_or_else(Utc::now)
    }

    pub(crate) fn set_editor_settings(&self, s: EditorSettings) {
        *self.editor.write().expect("editor settings lock") = s;
    }

    pub(crate) fn set_latex_settings(&self, s: LatexSettings) {
        *self.latex.write().expect("latex settings lock") = s;
    }

    fn set_latex_install_mode(&self, mode: latex_host::InstallMode) {
        *self.latex_install_mode.lock().expect("latex install mode lock") = mode;
    }

    fn live_preview(&self) -> LivePreview {
        self.editor.read().expect("editor settings lock").live_preview
    }

    pub(crate) fn current_seq(&self) -> u64 {
        self.seq.load(Ordering::SeqCst)
    }

    pub(crate) fn engine_tx(&self) -> Option<EngineTx> {
        self.tx.lock().expect("tx lock").clone()
    }

    fn send(&self, msg: EngineMsg) {
        if let Some(tx) = self.engine_tx() {
            let _ = tx.send(msg);
        }
    }

    pub(crate) fn manifest(&self) -> AppResult<Manifest> {
        Manifest::parse(&std::fs::read_to_string(self.root.join(MANIFEST_FILE))?)
    }

    pub(crate) fn abs(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub(crate) fn status(&self, state: EngineState, message: Option<String>) {
        self.notifier.write_event(WriteEvent::EngineStatus(EngineStatusEvent {
            project_id: self.project_id.to_string(),
            state,
            message,
        }));
    }

    // ── Text access ────────────────────────────────────────────────────────

    /// Current text + rev of a project file (open buffer, else disk with rev 0).
    pub async fn text(&self, path: &str) -> AppResult<(String, u64)> {
        check_rel_path(path)?;
        if let Some(d) = self.store.lock().await.get(path) {
            return Ok((d.text(), d.rev));
        }
        Ok((tw_core::fsutil::read_text(self.abs(path))?, 0))
    }

    /// Text of a file without failing (open buffer, else disk, else `None`).
    pub(crate) async fn text_opt(&self, path: &str) -> Option<String> {
        self.text_opt_with_rev(path).await.map(|(t, _)| t)
    }

    /// Like [`text_opt`](Self::text_opt) with the revision the edits must
    /// still match (disk-only files start at revision 0).
    pub(crate) async fn text_opt_with_rev(&self, path: &str) -> Option<(String, u64)> {
        if let Some(d) = self.store.lock().await.get(path) {
            return Some((d.text(), d.rev));
        }
        tw_core::fsutil::read_text(self.abs(path)).ok().map(|t| (t, 0))
    }

    /// (path, text) of every open buffer.
    pub(crate) async fn open_texts(&self) -> Vec<(String, String)> {
        self.store.lock().await.docs.iter().map(|(p, d)| (p.clone(), d.text())).collect()
    }

    /// Load `path` into the store if needed. Recovers a crash journal.
    fn ensure_open<'a>(&self, store: &'a mut DocumentStore, path: &str) -> AppResult<&'a mut Doc> {
        if !store.docs.contains_key(path) {
            check_rel_path(path)?;
            let disk = tw_core::fsutil::read_text(self.abs(path)).map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    AppError::not_found("File not found").with_detail(path.to_string())
                } else {
                    e.into()
                }
            })?;
            let mut doc = Doc::new(&disk);
            if let Recovery::Replayed(text) = journal::recover(&self.root, path, &disk) {
                doc.replace_all(&text);
                doc.dirty = true;
                // Continue the journal: base = disk, one batch = the recovered text.
                match Journal::create(&self.root, path, &disk) {
                    Ok(mut j) => {
                        let _ = j.append(&[ByteEdit { range: 0..disk.len(), text: text.clone() }]);
                        doc.journal = Some(j);
                    }
                    Err(e) => tracing::warn!(error = %e, "could not continue the journal"),
                }
                self.schedule_save(path);
            }
            let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
            // Every open buffer is an engine overlay (incremental `Update`s apply to it).
            self.send(EngineMsg::SetFile {
                path: path.to_string(),
                content: Some(doc.text()),
                seq,
                compile: doc.dirty,
            });
            store.docs.insert(path.to_string(), doc);
        }
        Ok(store.docs.get_mut(path).expect("just inserted"))
    }

    // ── Edits ──────────────────────────────────────────────────────────────

    /// The editor's change batch (`doc_edit`). Stale `base_rev` → `Conflict`.
    pub async fn edit(&self, path: &str, base_rev: u64, changes: Vec<DocChange>) -> AppResult<u64> {
        if self.read_only {
            return Err(AppError::invalid("This project is read-only"));
        }
        let mut store = self.store.lock().await;
        let doc = store
            .get_mut(path)
            .ok_or_else(|| AppError::conflict("Document is not open").with_detail(path.to_string()))?;
        if doc.rev != base_rev {
            return Err(
                AppError::conflict("Document changed").with_detail(format!("rev {} ≠ base {base_rev}", doc.rev))
            );
        }
        let edits = doc.changes_to_byte_edits(&changes)?;
        self.apply_locked(&mut store, path, &edits)
    }

    /// Apply byte edits to an open doc (store lock held): journal, engine, timers.
    fn apply_locked(&self, store: &mut DocumentStore, path: &str, edits: &[ByteEdit]) -> AppResult<u64> {
        let doc = store.get_mut(path).ok_or_else(|| AppError::not_found("Document is not open"))?;
        let base = (!doc.dirty && doc.journal.is_none()).then(|| doc.text());
        let engine_edits = doc.apply_byte_edits(edits)?;
        if let Some(base) = base {
            match Journal::create(&self.root, path, &base) {
                Ok(j) => doc.journal = Some(j),
                Err(e) => tracing::warn!(error = %e, "could not start the crash journal"),
            }
        }
        if let Some(j) = doc.journal.as_mut()
            && let Err(e) = j.append(edits)
        {
            tracing::warn!(error = %e, "journal append failed");
        }
        let rev = doc.rev;
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.send(EngineMsg::Update { path: path.to_string(), edits: engine_edits, seq, live: self.live_preview() });
        self.schedule_save(path);
        Ok(rev)
    }

    fn schedule_save(&self, path: &str) {
        let _ = self.timers.send(TimerMsg::Edited { path: path.to_string() });
    }

    /// Apply a Rust-originated edit through the store: same path as typing
    /// (journal, debounced save, compile), plus `doc://patched` so open editors
    /// apply it as one undoable transaction. Returns the new rev.
    pub async fn apply_edits(&self, path: &str, edits: Vec<ByteEdit>, origin: EditOrigin) -> AppResult<u64> {
        self.apply_edits_checked(path, None, edits, origin).await
    }

    /// Like [`apply_edits`](Self::apply_edits), but only when the open text is
    /// still at `expected_rev` (the revision its edits were computed from).
    /// A mismatch is a `Conflict` and changes nothing.
    pub async fn apply_edits_at(
        &self,
        path: &str,
        expected_rev: u64,
        edits: Vec<ByteEdit>,
        origin: EditOrigin,
    ) -> AppResult<u64> {
        self.apply_edits_checked(path, Some(expected_rev), edits, origin).await
    }

    async fn apply_edits_checked(
        &self,
        path: &str,
        expected_rev: Option<u64>,
        edits: Vec<ByteEdit>,
        origin: EditOrigin,
    ) -> AppResult<u64> {
        if self.read_only {
            return Err(AppError::invalid("This project is read-only"));
        }
        let mut store = self.store.lock().await;
        let doc = self.ensure_open(&mut store, path)?;
        if let Some(expected) = expected_rev
            && doc.rev != expected
        {
            return Err(
                AppError::conflict("Document changed").with_detail(format!("rev {} ≠ expected {expected}", doc.rev))
            );
        }
        let base_rev = doc.rev;
        let changes = store::byte_edits_to_changes(&doc.text(), &edits);
        let rev = self.apply_locked(&mut store, path, &edits)?;
        drop(store);
        tracing::debug!(?origin, path, rev, "rust-side edit");
        self.notifier.write_event(WriteEvent::DocPatched(DocPatched {
            project_id: self.project_id.to_string(),
            path: path.to_string(),
            base_rev,
            rev,
            changes,
        }));
        Ok(rev)
    }

    // ── Documents ──────────────────────────────────────────────────────────

    pub async fn open_doc(&self, path: &str) -> AppResult<DocSnapshot> {
        let mut store = self.store.lock().await;
        Ok(self.ensure_open(&mut store, path)?.snapshot(path))
    }

    /// Write dirty buffers (`None` = all). Conflicted buffers wait for the user.
    pub async fn save(&self, path: Option<&str>) -> AppResult<()> {
        let mut store = self.store.lock().await;
        let paths = match path {
            Some(p) => vec![p.to_string()],
            None => store.dirty_paths(),
        };
        let mut saved = Vec::new();
        for p in paths {
            let Some(doc) = store.get_mut(&p) else { continue };
            if !doc.dirty || doc.conflict {
                continue;
            }
            let text = doc.text();
            tw_core::fsutil::write_text(&self.abs(&p), &text)?;
            doc.disk_hash = content_hash(&text);
            doc.dirty = false;
            if let Some(j) = doc.journal.take() {
                j.remove();
            }
            saved.push((p, doc.rev));
        }
        drop(store);
        for (path, rev) in saved {
            self.notifier.write_event(WriteEvent::DocSaved(DocSaved {
                project_id: self.project_id.to_string(),
                path,
                rev,
            }));
        }
        Ok(())
    }

    /// Write all dirty buffers now (before export / version save).
    pub async fn flush(&self) -> AppResult<()> {
        self.save(None).await
    }

    pub async fn close_doc(&self, path: &str) -> AppResult<()> {
        self.save(Some(path)).await?;
        let mut store = self.store.lock().await;
        if let Some(doc) = store.docs.remove(path) {
            if doc.dirty {
                // Conflicted and unresolved: keep the journal so nothing is lost.
                tracing::warn!(path, "closing a document with unsaved changes (conflict); journal kept");
            }
            let seq = self.current_seq();
            self.send(EngineMsg::SetFile { path: path.to_string(), content: None, seq, compile: doc.dirty });
        }
        Ok(())
    }

    pub async fn resolve_conflict(&self, path: &str, choice: ConflictChoice) -> AppResult<DocSnapshot> {
        let snapshot = {
            let mut store = self.store.lock().await;
            let doc = store.get_mut(path).ok_or_else(|| AppError::not_found("Document is not open"))?;
            match choice {
                ConflictChoice::Disk => {
                    let disk = tw_core::fsutil::read_text(self.abs(path))?;
                    doc.replace_all(&disk);
                    doc.dirty = false;
                    doc.conflict = false;
                    doc.disk_hash = content_hash(&disk);
                    if let Some(j) = doc.journal.take() {
                        j.remove();
                    }
                    let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
                    self.send(EngineMsg::SetFile { path: path.to_string(), content: Some(disk), seq, compile: true });
                }
                ConflictChoice::Mine => {
                    doc.conflict = false;
                    doc.dirty = true;
                }
            }
            doc.snapshot(path)
        };
        if choice == ConflictChoice::Mine {
            self.save(Some(path)).await?;
            return self.open_doc(path).await;
        }
        Ok(snapshot)
    }

    /// Paths among `paths` whose disk content differs from the open buffer (or
    /// that are not open at all). Our own saves match `disk_hash` and are left
    /// out. If the store lock is busy (typing, a flush), every path counts as
    /// external: a false refetch is better than a missed external edit.
    fn external_paths(&self, paths: &[String]) -> Vec<String> {
        let Ok(store) = self.store.try_lock() else { return paths.to_vec() };
        paths
            .iter()
            .filter(|p| {
                let Some(doc) = store.get(p) else { return true };
                match tw_core::fsutil::read_text(self.abs(p)) {
                    Ok(text) => content_hash(&text) != doc.disk_hash,
                    Err(_) => true,
                }
            })
            .cloned()
            .collect()
    }

    /// External changes (`fs://changed`): reload clean buffers, flag dirty ones,
    /// recompile for files the engine reads from disk. Our own writes are
    /// recognised by content hash and ignored.
    pub async fn handle_external(&self, paths: Vec<String>) {
        let mut recompile = false;
        let mut outline = false;
        let mut events = Vec::new();
        {
            let mut store = self.store.lock().await;
            for p in &paths {
                let touched_outline = p == MANIFEST_FILE || doc_tools::Lang::is_prose_path(p);
                let disk = match tw_core::fsutil::read_text(self.abs(p)) {
                    Ok(t) => Some(t),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(_) => continue,
                };
                let Some(doc) = store.get_mut(p) else {
                    recompile |= relevant_for_engine(p);
                    outline |= touched_outline;
                    continue;
                };
                let Some(disk) = disk else {
                    outline |= touched_outline;
                    if doc.dirty {
                        // Keep the buffer: the next save recreates the file.
                        events.push(DocExternal {
                            project_id: self.project_id.to_string(),
                            path: p.clone(),
                            kind: DocExternalKind::Deleted,
                            snapshot: Some(doc.snapshot(p)),
                        });
                    } else {
                        store.docs.remove(p);
                        self.send(EngineMsg::SetFile {
                            path: p.clone(),
                            content: None,
                            seq: self.current_seq(),
                            compile: true,
                        });
                        events.push(DocExternal {
                            project_id: self.project_id.to_string(),
                            path: p.clone(),
                            kind: DocExternalKind::Deleted,
                            snapshot: None,
                        });
                    }
                    continue;
                };
                let h = content_hash(&disk);
                if h == doc.disk_hash {
                    continue; // our own write, or no real change
                }
                outline |= touched_outline;
                doc.disk_hash = h;
                if doc.dirty {
                    doc.conflict = true;
                    events.push(DocExternal {
                        project_id: self.project_id.to_string(),
                        path: p.clone(),
                        kind: DocExternalKind::Conflict,
                        snapshot: Some(doc.snapshot(p)),
                    });
                } else {
                    if doc.text() == disk {
                        continue;
                    }
                    doc.replace_all(&disk);
                    let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
                    self.send(EngineMsg::SetFile { path: p.clone(), content: Some(disk), seq, compile: true });
                    events.push(DocExternal {
                        project_id: self.project_id.to_string(),
                        path: p.clone(),
                        kind: DocExternalKind::Reloaded,
                        snapshot: Some(doc.snapshot(p)),
                    });
                }
            }
        }
        for e in events {
            self.notifier.write_event(WriteEvent::DocExternal(e));
        }
        if recompile {
            self.send(EngineMsg::Compile { seq: self.current_seq() });
        }
        if outline {
            self.outline_changed();
        }
    }

    pub(crate) fn outline_changed(&self) {
        self.notifier
            .write_event(WriteEvent::OutlineChanged(OutlineChanged { project_id: self.project_id.to_string() }));
    }

    // ── Engine ─────────────────────────────────────────────────────────────

    /// The project's engine (started and opened on first use).
    pub async fn engine(self: &Arc<Self>) -> AppResult<Arc<Engine>> {
        self.touch();
        let mut slot = self.engine.lock().await;
        if let Some(h) = slot.as_ref() {
            return Ok(h.clone());
        }
        let manifest = self.manifest()?;
        let host: Arc<Engine> = match manifest.engine.kind {
            EngineKind::Typst => {
                let bin = engine_binary_path(self.components.components_dir(), &manifest.engine.version);
                if !bin.is_file() {
                    self.status(
                        EngineState::NotInstalled,
                        Some(format!("Typst {} is not installed", manifest.engine.version)),
                    );
                    return Err(AppError::not_found(format!("Typst {} is not installed", manifest.engine.version)));
                }
                self.status(EngineState::Starting, None);
                let host = Arc::new(EngineHost::new(EngineConfig::new(bin)));
                host.start_idle_monitor();
                let system_fonts = self.editor.read().expect("editor settings lock").use_system_fonts;
                let open = engine_host::open_for_project(
                    &self.root,
                    self.components.components_dir(),
                    crate::services::fonts::project_font_dirs(&self.components, &self.root),
                    system_fonts,
                    engine_host::default_inputs(),
                )?;
                if let Err(e) = host.call(Request::Open(open)).await {
                    self.status(EngineState::Crashed, Some(e.to_string()));
                    return Err(e.into());
                }
                Arc::new(Engine::Typst(host))
            }
            EngineKind::Latex => {
                let Some(spec) = manifest.engine.latex else {
                    return Err(AppError::invalid("This LaTeX project is read-only (no [engine.latex])"));
                };
                let settings = self.latex.read().expect("latex settings lock").clone();
                let dist = crate::services::latex::resolve_distribution(
                    self.components.components_dir(),
                    &manifest.engine.version,
                    settings.use_system.as_deref(),
                );
                if dist.is_none() {
                    self.status(EngineState::NotInstalled, Some("LaTeX is not installed".into()));
                    return Err(AppError::not_found(
                        "LaTeX is not installed. Open Settings › All projects › LaTeX to install TeX Live.",
                    ));
                }
                self.status(EngineState::Starting, None);
                let mut config =
                    latex_host::LatexConfig::new(dist, spec, self.components.components_dir().to_path_buf());
                config.auto_install = settings.auto_install;
                config.font_dirs = crate::services::fonts::project_font_dirs(&self.components, &self.root);
                config.install_mode = *self.latex_install_mode.lock().expect("latex install mode lock");
                let host = Arc::new(latex_host::LatexHost::new(config));
                host.start_idle_monitor();
                let open = engine_host::OpenProject {
                    root: self.root.clone(),
                    main: manifest.engine.main.clone(),
                    inputs: engine_host::default_inputs(),
                    font_dirs: Vec::new(),
                    system_fonts: false,
                    package_cache: None,
                    allow_package_downloads: false,
                    local_packages: Vec::new(),
                    package_namespaces: Vec::new(),
                };
                if let Err(e) = host.start().await {
                    self.status(EngineState::NotInstalled, Some(e.to_string()));
                    return Err(e.into());
                }
                if let Err(e) = host.call(Request::Open(open)).await {
                    self.status(EngineState::Crashed, Some(e.to_string()));
                    return Err(e.into());
                }
                Arc::new(Engine::Latex(host))
            }
        };
        // Baseline build from disk first: when recovered/unsaved buffers don't
        // compile, the preview still has the last good pages (03E).
        let baseline_seq = self.current_seq();
        // Taken now: a buffer saved while this build runs is clean afterwards, yet not in it.
        let mut any_dirty = self.store.lock().await.docs.values().any(|d| d.dirty);
        self.status(EngineState::Compiling, None);
        match host.compile(baseline_seq).await {
            Ok(Some(r)) => self.on_compiled(r, baseline_seq).await,
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "baseline compile failed"),
        }
        let tx = engine::spawn_worker(host.clone(), Arc::downgrade(self), baseline_seq, host.is_latex());
        {
            // Install the inbox atomically with a snapshot of the buffers, so no
            // edit falls between the snapshot and the first forwarded batch.
            let store = self.store.lock().await;
            for (path, doc) in &store.docs {
                any_dirty |= doc.dirty;
                let _ = tx.send(EngineMsg::SetFile {
                    path: path.clone(),
                    content: Some(doc.text()),
                    seq: self.current_seq(),
                    compile: false,
                });
            }
            if any_dirty || self.current_seq() != baseline_seq {
                let _ = tx.send(EngineMsg::Compile { seq: self.current_seq() });
            } else {
                self.status(EngineState::Idle, None);
            }
            *self.tx.lock().expect("tx lock") = Some(tx);
        }
        *slot = Some(host.clone());
        drop(slot);
        self.enforce_alive_limit();
        Ok(host)
    }

    /// The engine if it is running (never starts one).
    pub(crate) async fn running_engine(&self) -> Option<Arc<Engine>> {
        self.engine.lock().await.clone()
    }

    /// Stop the engine (LRU eviction, close, version change). Buffers stay.
    pub async fn stop_engine(&self) {
        let host = self.engine.lock().await.take();
        if let Some(tx) = self.tx.lock().expect("tx lock").take() {
            let _ = tx.send(EngineMsg::Shutdown);
        }
        if let Some(h) = host {
            h.shutdown().await;
        }
        *self.fonts.lock().expect("fonts lock") = None;
        let me = self as *const _;
        self.alive
            .lock()
            .expect("alive lock")
            .retain(|w| w.upgrade().is_some_and(|s| !std::ptr::eq(Arc::as_ptr(&s), me)));
    }

    fn touch(self: &Arc<Self>) {
        let mut alive = self.alive.lock().expect("alive lock");
        alive.retain(|w| w.upgrade().is_some_and(|s| !Arc::ptr_eq(&s, self)));
        alive.push(Arc::downgrade(self));
    }

    fn enforce_alive_limit(self: &Arc<Self>) {
        let evict: Vec<Arc<WriteSession>> = {
            let mut alive = self.alive.lock().expect("alive lock");
            alive.retain(|w| w.strong_count() > 0);
            let live: Vec<Arc<WriteSession>> = alive.iter().filter_map(Weak::upgrade).collect();
            let running: Vec<Arc<WriteSession>> =
                live.into_iter().filter(|s| s.tx.lock().expect("tx lock").is_some()).collect();
            let excess = running.len().saturating_sub(MAX_ALIVE_ENGINES);
            running.into_iter().filter(|s| !Arc::ptr_eq(s, self)).take(excess).collect()
        };
        for s in evict {
            tracing::info!(project = %s.project_id, "stopping least recently used engine");
            spawn(async move {
                let _ = s.flush().await;
                s.stop_engine().await;
            });
        }
    }

    /// Compile now (starting the engine if needed).
    pub async fn compile_now(self: &Arc<Self>) -> AppResult<()> {
        self.engine().await?;
        self.send(EngineMsg::Compile { seq: self.current_seq() });
        Ok(())
    }

    /// Last compile result (pages of the last successful build when the newest failed).
    pub async fn last_compile(&self) -> Option<CompileResult> {
        self.last_compile.lock().expect("compile lock").clone()
    }

    /// The last `engine://compiled` payload (for `write_open`).
    pub fn last_compile_event(&self) -> Option<CompileEvent> {
        self.last_event.lock().expect("event lock").clone()
    }

    /// A compile finished: remember it and emit `engine://compiled`.
    pub(crate) async fn on_compiled(self: &Arc<Self>, r: CompileResult, seq: u64) {
        if seq < self.last_emitted.load(Ordering::SeqCst) {
            return; // a newer result was already shown
        }
        self.last_emitted.store(seq, Ordering::SeqCst);
        if r.ok {
            *self.last_ok_at.lock().expect("ok lock") = Some(self.now());
        }
        let built_at = self.last_ok_at.lock().expect("ok lock").map(|t| t.to_rfc3339());
        let diagnostics = self.convert_diagnostics(&r, seq).await;
        let errors = diagnostics.iter().filter(|d| d.severity == DiagSeverity::Error).count() as u32;
        let engine_label = self.manifest().ok().map(|m| engine_label(&m));
        let event = CompileEvent {
            project_id: self.project_id.to_string(),
            rev: seq,
            ok: r.ok,
            duration_ms: r.duration_ms,
            pages: r
                .pages
                .iter()
                .map(|p| PageInfo { hash: hash_hex(p.hash), width_pt: p.width_pt, height_pt: p.height_pt })
                .collect(),
            errors,
            warnings: diagnostics.len() as u32 - errors,
            diagnostics,
            stale: !r.ok && !r.pages.is_empty(),
            built_at: if r.pages.is_empty() { None } else { built_at },
            engine_label,
        };
        *self.last_compile.lock().expect("compile lock") = Some(r);
        *self.last_event.lock().expect("event lock") = Some(event.clone());
        tracing::debug!(rev = seq, ok = event.ok, duration_ms = event.duration_ms, "compile finished");
        let ok = event.ok;
        self.notifier.write_event(WriteEvent::Compiled(event));
        // Files may have changed on disk (History restore, external edit). The timer
        // task scans them: this runs in the engine loop, where edits wait behind it.
        let _ = self.timers.send(TimerMsg::Compiled);
        if ok
            && self.manifest().map(|m| m.engine.kind == EngineKind::Latex).unwrap_or(false)
            && !templates::thumbnail_path(&self.root).is_file()
        {
            let root = self.root.clone();
            let notifier = self.notifier.clone();
            spawn(async move {
                match crate::services::thumbnails::refresh_from_pdf(&root).await {
                    Ok(true) => notifier.projects_changed(),
                    Ok(false) => {}
                    Err(e) => tracing::warn!(error = %e, "LaTeX thumbnail refresh failed"),
                }
            });
        }
        spawn(self.clone().prefetch_pages());
    }

    async fn convert_diagnostics(self: &Arc<Self>, r: &CompileResult, seq: u64) -> Vec<DiagnosticDto> {
        if r.diagnostics.is_empty() {
            return Vec::new();
        }
        let ctx = self.fix_context(r).await;
        let latex = self.manifest().map(|m| m.engine.kind == EngineKind::Latex).unwrap_or(false);
        let mut texts: std::collections::HashMap<String, Option<String>> = Default::default();
        let mut out = Vec::with_capacity(r.diagnostics.len());
        for (i, d) in r.diagnostics.iter().enumerate() {
            // Errors inside packages (the template) point at the project call site.
            let span = d
                .span
                .as_ref()
                .filter(|s| s.package.is_none())
                .or_else(|| d.trace.iter().filter_map(|t| t.span.as_ref()).find(|s| s.package.is_none()));
            let (path, range) = match span {
                Some(s) => (Some(s.path.clone()), s.start as usize..s.end as usize),
                None => (None, 0..0),
            };
            let text = match &path {
                Some(p) => {
                    if !texts.contains_key(p) {
                        texts.insert(p.clone(), self.text_opt(p).await);
                    }
                    texts.get(p).cloned().flatten()
                }
                None => None,
            };
            let hz = if latex {
                diagnostics::humanize_latex(&d.message, &d.hints, Some(&self.root))
            } else {
                diagnostics::humanize(&d.message, &d.hints, Some(&self.root), &|l| {
                    diagnostics::looks_like_cite(l, &ctx)
                })
            };
            let fix = diagnostics::quick_fixes(
                &FixTarget { kind: &hz.kind, path: path.as_deref(), text: text.as_deref(), range: range.clone() },
                &ctx,
            );
            let (from, to, line, col) = match &text {
                Some(t) => {
                    let (line, col) = store::str_line_col(t, range.start);
                    (store::str_byte_to_utf16(t, range.start), store::str_byte_to_utf16(t, range.end), line, col)
                }
                None => (0, 0, span.map(|s| s.line).unwrap_or(0), span.map(|s| s.col).unwrap_or(0)),
            };
            out.push(DiagnosticDto {
                id: format!("{seq}-{i}"),
                severity: match d.severity {
                    engine_host::Severity::Error => DiagSeverity::Error,
                    engine_host::Severity::Warning => DiagSeverity::Warning,
                },
                title: hz.title,
                body: fix.body.or(hz.body),
                suggestion: fix.suggestion,
                message: d.message.clone(),
                hints: d.hints.clone(),
                path,
                from,
                to,
                line,
                col,
                fixes: fix.fixes,
                meta: fix.meta,
                note: fix.note,
            });
        }
        // Compile events carry compiler diagnostics only. Project warnings
        // (empty fields) travel on their own event (`refresh_project_warnings`).
        out
    }

    /// Recompute project warnings (after typing, after a compile, or on
    /// `write_open`) and send `engine://project-warnings` when they changed or
    /// when `force` is true. Never touches compiler diagnostics or compile revs.
    pub(crate) async fn refresh_project_warnings(&self, force: bool) -> Vec<DiagnosticDto> {
        let seq = self.current_seq();
        let ctx = self.project_warning_context().await;
        if self.current_seq() != seq {
            return self.project_warnings.lock().expect("warnings lock").1.clone();
        }
        let mut warnings = Vec::new();
        diagnostics::append_project_warnings(&ctx, seq, &mut warnings);
        let changed = {
            let mut last = self.project_warnings.lock().expect("warnings lock");
            let changed = !same_project_warnings(&last.1, &warnings);
            if changed || force {
                *last = (seq, warnings.clone());
            }
            changed || force
        };
        if changed {
            self.notifier.write_event(WriteEvent::ProjectWarnings(ProjectWarningsEvent {
                project_id: self.project_id.to_string(),
                seq,
                warnings: warnings.clone(),
            }));
        }
        warnings
    }

    /// Files and current text for project warning providers (slice `unfilled`).
    /// Only files that belong to the document (main + includes, in document
    /// order) are read; text is kept only where a field marker can be.
    pub(crate) async fn project_warning_context(&self) -> diagnostics::ProjectWarningContext {
        let files = files::walk_files(&self.root);
        let main = self.manifest().map(|m| m.engine.main).unwrap_or_default();
        let default_lang = doc_tools::Lang::of_path(&main).unwrap_or(doc_tools::Lang::Typst);
        let mut document_files = Vec::new();
        let mut texts = BTreeMap::new();
        let mut seen = HashSet::new();
        let mut stack = vec![main.clone()];
        while let Some(path) = stack.pop() {
            if path.is_empty() || !seen.insert(path.clone()) || !files.contains(&path) {
                continue;
            }
            let Some(text) = self.text_opt(&path).await else { continue };
            document_files.push(path.clone());
            if text.contains('⟦') {
                texts.insert(path.clone(), text.clone());
            }
            let lang = doc_tools::Lang::of_path(&path).unwrap_or(default_lang);
            let mut includes = doc_tools::includes(lang, &text);
            includes.reverse();
            for include in includes {
                if let Some(resolved) = resolve_include(&main, &path, &include.path, lang, &files) {
                    stack.push(resolved);
                }
            }
        }
        let latex = self.manifest().map(|m| m.engine.kind == EngineKind::Latex).unwrap_or(false);
        diagnostics::ProjectWarningContext { root: self.root.clone(), files, document_files, texts, latex }
    }

    /// Bibliography keys, labels and fonts for quick fixes (only built when needed).
    async fn fix_context(self: &Arc<Self>, r: &CompileResult) -> FixContext {
        let mut ctx = FixContext { root: Some(self.root.clone()), ..FixContext::default() };
        let files = files::walk_files(&self.root);
        let mut bibs: Vec<&String> = files.iter().filter(|f| f.ends_with(".bib")).collect();
        bibs.sort_by_key(|f| (f.as_str() != "refs.bib", f.contains('/'), f.to_string()));
        for b in &bibs {
            if let Some(t) = self.text_opt(b).await {
                ctx.bib_keys.extend(diagnostics::bib_keys(&t));
                if ctx.bib_file.is_none() {
                    ctx.bib_file = Some(((*b).clone(), t));
                }
            }
        }
        let needs_labels = r.diagnostics.iter().any(|d| d.message.contains("does not exist in the document"));
        if needs_labels {
            for f in files.iter().filter(|f| doc_tools::Lang::is_prose_path(f)) {
                if let Some(t) = self.text_opt(f).await {
                    let lang = doc_tools::Lang::of_path(f).unwrap_or(doc_tools::Lang::Typst);
                    ctx.labels.extend(doc_tools::labels(lang, &t).into_iter().map(|l| l.name));
                }
            }
            ctx.labels.sort();
            ctx.labels.dedup();
        }
        if r.diagnostics.iter().any(|d| d.message.starts_with("unknown font family")) {
            ctx.fonts = self.cached_fonts().await;
        }
        ctx
    }
}

/// How a chapter file is written in `\include{…}` / `\input{…}`: LaTeX leaves
/// the `.tex` extension off, Typst always writes it.
pub(crate) fn include_path(lang: doc_tools::Lang, file: &str) -> &str {
    match lang {
        doc_tools::Lang::Latex => file.strip_suffix(".tex").unwrap_or(file),
        doc_tools::Lang::Typst => file,
    }
}

/// "pdfLaTeX", "XeLaTeX", "LuaLaTeX", "Typst 0.15.1" (status bar / `engine://compiled`).
pub(crate) fn engine_label(manifest: &Manifest) -> String {
    match manifest.engine.kind {
        EngineKind::Typst => format!("Typst {}", manifest.engine.version),
        EngineKind::Latex => {
            manifest.engine.latex.map(|s| s.compiler.label().to_string()).unwrap_or_else(|| "LaTeX".to_string())
        }
    }
}

fn relevant_for_engine(path: &str) -> bool {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "typ"
            | "tex"
            | "sty"
            | "cls"
            | "bib"
            | "yml"
            | "yaml"
            | "csl"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "svg"
            | "webp"
            | "pdf"
            | "csv"
            | "json"
            | "toml"
            | "txt"
    )
}

/// Project file an include in `from` points to. Typst paths are relative to the
/// including file, or to the project with a leading `/`. LaTeX paths are relative
/// to the main file (`subfiles` and `import` also allow the including file), and
/// may leave the `.tex` extension off.
fn resolve_include(main: &str, from: &str, raw: &str, lang: doc_tools::Lang, files: &[String]) -> Option<String> {
    let raw = raw.trim();
    let find = |base: &str, target: &str| {
        let path = join_relative(base, target)?;
        let with_ext = format!("{path}.tex");
        files.iter().find(|f| **f == path || (lang == doc_tools::Lang::Latex && **f == with_ext)).cloned()
    };
    match lang {
        doc_tools::Lang::Typst => match raw.strip_prefix('/') {
            Some(target) => find("", target),
            None => find(from, raw),
        },
        doc_tools::Lang::Latex if raw.starts_with('/') => None,
        doc_tools::Lang::Latex => find(main, raw).or_else(|| find(from, raw)),
    }
}

/// `target` relative to the folder of `base`; `None` when it leaves the project.
fn join_relative(base: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Same project warnings, ignoring diagnostic ids (which carry the edit seq).
fn same_project_warnings(a: &[DiagnosticDto], b: &[DiagnosticDto]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.severity == y.severity
                && x.title == y.title
                && x.body == y.body
                && x.suggestion == y.suggestion
                && x.message == y.message
                && x.hints == y.hints
                && x.path == y.path
                && x.from == y.from
                && x.to == y.to
                && x.line == y.line
                && x.col == y.col
                && x.fixes == y.fixes
                && x.meta == y.meta
                && x.note == y.note
        })
}

/// Debounced saves (500 ms, max 5 s) and `outline://changed` (1 s).
async fn run_timers(session: Weak<WriteSession>, mut rx: mpsc::UnboundedReceiver<TimerMsg>) {
    use tokio::time::Instant;
    let mut save_at: Option<Instant> = None;
    let mut first_unsaved: Option<Instant> = None;
    let mut outline_at: Option<Instant> = None;
    let mut warnings_at: Option<Instant> = None;
    loop {
        let next = [save_at, outline_at, warnings_at].into_iter().flatten().min();
        let msg = match next {
            Some(t) => tokio::select! {
                m = rx.recv() => m.map(Some),
                _ = tokio::time::sleep_until(t) => Some(None),
            },
            None => rx.recv().await.map(Some),
        };
        let Some(msg) = msg else { break };
        let now = Instant::now();
        match msg {
            Some(TimerMsg::Edited { path }) => {
                let first = *first_unsaved.get_or_insert(now);
                save_at = Some((now + SAVE_DEBOUNCE).min(first + SAVE_MAX_DELAY));
                if doc_tools::Lang::is_prose_path(&path) {
                    outline_at = Some(now + OUTLINE_DEBOUNCE);
                    if diagnostics::has_project_warning_providers() {
                        warnings_at = Some(now + FIELD_WARNINGS_DEBOUNCE);
                    }
                }
            }
            Some(TimerMsg::Compiled) => {
                if diagnostics::has_project_warning_providers() {
                    warnings_at.get_or_insert(now + FIELD_WARNINGS_DEBOUNCE);
                }
            }
            None => {
                let Some(s) = session.upgrade() else { break };
                if save_at.is_some_and(|t| t <= now) {
                    save_at = None;
                    first_unsaved = None;
                    if let Err(e) = s.save(None).await {
                        tracing::warn!(error = %e, "debounced save failed");
                    }
                }
                if outline_at.is_some_and(|t| t <= now) {
                    outline_at = None;
                    s.outline_changed();
                }
                if warnings_at.is_some_and(|t| t <= now) {
                    warnings_at = None;
                    s.refresh_project_warnings(false).await;
                }
            }
        }
    }
}

// ── Command implementations ─────────────────────────────────────────────────

pub async fn open_session(state: &AppState, project_id: ProjectId) -> AppResult<WriteSessionDto> {
    let session = state.write.get(state, project_id)?;
    // Always send project warnings on write_open (the DTO also carries them).
    let warnings = session.refresh_project_warnings(true).await;
    let project = tw_core::project::Project::open(session.root())?;
    let manifest = &project.manifest;
    let read_only = project.read_only();
    let engine_installed = match manifest.engine.kind {
        EngineKind::Typst => state.engines.is_installed(&manifest.engine.version),
        EngineKind::Latex => {
            manifest.engine.latex.is_some()
                && crate::services::latex::resolve_distribution(
                    state.components.components_dir(),
                    &manifest.engine.version,
                    state.settings().latex.use_system.as_deref(),
                )
                .is_some()
        }
    };
    crate::services::projects::watch(state, project_id, session.root());
    let files = files::project_files(&session, manifest);
    let ui_state = files::read_ui_file(session.root()).ui_state;
    // Read-only projects (LaTeX) still compile and show the live preview; only edits are blocked.
    if engine_installed {
        let s = session.clone();
        spawn(async move {
            if let Err(e) = s.engine().await {
                tracing::warn!(error = %e, "engine start failed");
            }
        });
    } else {
        session.status(EngineState::NotInstalled, None);
    }
    Ok(WriteSessionDto {
        project_id: project_id.to_string(),
        root: session.root().display().to_string(),
        main: manifest.engine.main.clone(),
        files,
        typst_version: manifest.engine.version.clone(),
        engine_installed,
        read_only,
        last_compile: session.last_compile_event(),
        project_warnings: Some(warnings),
        project_warnings_seq: Some(session.current_seq()),
        ui_state,
    })
}

/// Missing letters (Issue 12 §4): turn Settings › Editor › `use_system_fonts`
/// on, persist it, restart the project's engine so it loads the system fonts,
/// and compile again.
pub async fn use_system_fonts(state: &AppState, project_id: ProjectId) -> AppResult<tw_core::settings::Settings> {
    let mut settings = state.settings();
    if enable_system_fonts(&mut settings) {
        tw_core::fsutil::write_toml_atomic(&state.paths.settings(), &settings)?;
        *state.settings.write().expect("settings lock") = settings.clone();
    }
    let session = state.write.get(state, project_id)?;
    session.stop_engine().await;
    if let Err(e) = session.compile_now().await {
        tracing::warn!(error = %e, "compile after enabling system fonts failed");
    }
    Ok(settings)
}

/// Turn `use_system_fonts` on; `true` when it changed (needs saving).
pub fn enable_system_fonts(settings: &mut tw_core::settings::Settings) -> bool {
    if settings.editor.use_system_fonts {
        return false;
    }
    settings.editor.use_system_fonts = true;
    true
}

pub async fn close_session(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    if let Some(s) = state.write.remove(project_id) {
        s.flush().await?;
        s.stop_engine().await;
    }
    // Issue 4: leaving the project → autosave (buffers are on disk now).
    crate::services::vcs::leave(state, project_id);
    Ok(())
}

pub async fn doc_open(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<DocSnapshot> {
    state.write.get(state, project_id)?.open_doc(path).await
}

pub async fn doc_edit(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    base_rev: u64,
    changes: Vec<DocChange>,
) -> AppResult<u64> {
    state.write.get(state, project_id)?.edit(path, base_rev, changes).await
}

pub async fn doc_save(state: &AppState, project_id: ProjectId, path: Option<&str>) -> AppResult<()> {
    state.write.get(state, project_id)?.save(path).await
}

pub async fn doc_close(state: &AppState, project_id: ProjectId, path: &str) -> AppResult<()> {
    state.write.get(state, project_id)?.close_doc(path).await
}

pub async fn doc_resolve_conflict(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    choice: ConflictChoice,
) -> AppResult<DocSnapshot> {
    state.write.get(state, project_id)?.resolve_conflict(path, choice).await
}

pub async fn compile_now(state: &AppState, project_id: ProjectId) -> AppResult<()> {
    state.write.get(state, project_id)?.compile_now().await
}
