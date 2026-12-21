//! The project's own engine: one actor task per running engine forwards edits
//! in order (`Update`, falling back to `SetFile`), schedules compiles per
//! Settings › Editor › Live preview, and turns results into `engine://compiled`.
//!
//! Compile coalescing happens here too (one compile in flight + the newest
//! pending), so this works with the serial `EngineHost::compile` as well as the
//! engine slice's pipelined one (which may answer `Ok(None)` for superseded revs).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use engine_host::{CompileResult, HostError, HostEvent, PageMeta, RenderFormat, Request, Response, TextEdit};
use tokio::sync::{mpsc, oneshot};
use tw_core::settings::LivePreview;

use super::WriteSession;
use super::engine_kind::Engine;
use crate::commands::engine::{EngineState, PackageProgressEvent};
use crate::events::WriteEvent;

/// "After 400 ms pause" (Settings › Editor › Live preview).
pub const PAUSE: Duration = Duration::from_millis(400);
/// LaTeX: one more (full) pass after the last edit, even if a draft already ran.
pub const LATEX_FULL_BUILD: Duration = Duration::from_millis(2100);
/// App-side page cache (rendered SVG/PNG by content hash).
pub const PAGE_CACHE_CAP: usize = 64;
/// SVG pages larger than 4 MB come back as PNG at this scale (px per pt).
pub const PNG_FALLBACK_SCALE: f32 = 2.0;

pub(crate) enum EngineMsg {
    Update {
        path: String,
        edits: Vec<TextEdit>,
        seq: u64,
        live: LivePreview,
    },
    SetFile {
        path: String,
        content: Option<String>,
        seq: u64,
        compile: bool,
    },
    Compile {
        seq: u64,
    },
    /// Re-send every open buffer (after a crash/restart), then compile.
    Resync,
    /// Answered once every earlier message has been sent to the engine.
    Barrier(oneshot::Sender<()>),
    Compiled {
        seq: u64,
        result: Result<Option<CompileResult>, HostError>,
    },
    Shutdown,
}

pub(crate) type EngineTx = mpsc::UnboundedSender<EngineMsg>;

/// Spawn the actor for a freshly opened engine.
pub(crate) fn spawn_worker(host: Arc<Engine>, session: Weak<WriteSession>, seq: u64, latex: bool) -> EngineTx {
    let (tx, rx) = mpsc::unbounded_channel();
    let worker = Worker {
        host: host.clone(),
        session: session.clone(),
        tx: tx.clone(),
        seq_sent: seq,
        compiling: None,
        want: None,
        deadline: None,
        full_at: None,
        full_pending: false,
        latex,
        failures: 0,
    };
    super::spawn(worker.run(rx));
    super::spawn(forward_events(host, session, tx.clone()));
    tx
}

struct Worker {
    host: Arc<Engine>,
    session: Weak<WriteSession>,
    tx: EngineTx,
    /// Newest edit generation sent to the engine.
    seq_sent: u64,
    compiling: Option<u64>,
    want: Option<u64>,
    deadline: Option<tokio::time::Instant>,
    /// LaTeX only: when to run the full pass sequence after the last edit.
    full_at: Option<tokio::time::Instant>,
    /// The full pass arrived while a draft compile was still running.
    full_pending: bool,
    latex: bool,
    /// Consecutive failed compiles (crash loop guard on top of the host's).
    failures: u32,
}

impl Worker {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<EngineMsg>) {
        loop {
            let next = [self.deadline, self.full_at].into_iter().flatten().min();
            let first = match next {
                Some(d) => tokio::select! {
                    m = rx.recv() => m,
                    _ = tokio::time::sleep_until(d) => {
                        if self.deadline.is_some_and(|t| t <= d) {
                            self.deadline = None;
                        }
                        if self.full_at.is_some_and(|t| t <= d) {
                            self.full_at = None;
                            if self.compiling.is_some() {
                                self.full_pending = true;
                            }
                        }
                        self.request_compile();
                        continue;
                    }
                },
                None => rx.recv().await,
            };
            let Some(first) = first else { break };
            // Drain what queued up meanwhile; consecutive updates of one file merge
            // into one `Update` (edits are sequential, so concatenation is exact).
            let mut batch = vec![first];
            while let Ok(m) = rx.try_recv() {
                batch.push(m);
            }
            let mut merged: Vec<EngineMsg> = Vec::with_capacity(batch.len());
            for m in batch {
                if let (
                    Some(EngineMsg::Update { path: p0, edits: e0, seq: g0, live: l0 }),
                    EngineMsg::Update { path, edits, seq, live },
                ) = (merged.last_mut(), &m)
                    && *p0 == *path
                {
                    e0.extend(edits.iter().cloned());
                    *g0 = *seq;
                    *l0 = *live;
                    continue;
                }
                merged.push(m);
            }
            for m in merged {
                if !self.handle(m).await {
                    return;
                }
            }
        }
    }

    async fn handle(&mut self, msg: EngineMsg) -> bool {
        match msg {
            EngineMsg::Update { path, edits, seq, live } => {
                match self.host.call(Request::Update { path: path.clone(), edits }).await {
                    Ok(_) => {}
                    Err(HostError::Engine(e)) => {
                        // Engine without incremental updates (or not an overlay yet): send the full text.
                        tracing::debug!(error = %e, %path, "Update failed; falling back to SetFile");
                        self.set_file(&path).await;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "engine update failed; resyncing");
                        let _ = self.tx.send(EngineMsg::Resync);
                    }
                }
                self.seq_sent = self.seq_sent.max(seq);
                self.note_edit();
                match live {
                    LivePreview::Keystroke => self.request_compile(),
                    LivePreview::Pause => self.deadline = Some(tokio::time::Instant::now() + PAUSE),
                }
            }
            EngineMsg::SetFile { path, content, seq, compile } => {
                if let Err(e) = self.host.call(Request::SetFile { path, content }).await {
                    tracing::warn!(error = %e, "engine SetFile failed");
                }
                self.seq_sent = self.seq_sent.max(seq);
                if compile {
                    self.note_edit();
                    self.request_compile();
                }
            }
            EngineMsg::Compile { seq } => {
                self.seq_sent = self.seq_sent.max(seq);
                self.deadline = None;
                self.request_compile();
            }
            EngineMsg::Resync => {
                if let Some(s) = self.session.upgrade() {
                    let docs = s.open_texts().await;
                    for (path, text) in docs {
                        let _ = self.host.call(Request::SetFile { path, content: Some(text) }).await;
                    }
                    self.seq_sent = self.seq_sent.max(s.current_seq());
                }
                self.request_compile();
            }
            EngineMsg::Barrier(done) => {
                let _ = done.send(());
            }
            EngineMsg::Compiled { seq, result } => {
                self.compiling = None;
                let Some(session) = self.session.upgrade() else { return false };
                match result {
                    Ok(Some(r)) => {
                        self.failures = 0;
                        session.on_compiled(r, seq).await;
                    }
                    Ok(None) => {}
                    Err(HostError::Sticky) => {
                        session.status(EngineState::Crashed, Some(HostError::Sticky.to_string()));
                        self.want = None;
                        self.full_pending = false;
                    }
                    Err(HostError::NotInstalled(m)) => {
                        session.status(EngineState::NotInstalled, Some(m));
                        self.want = None;
                        self.full_pending = false;
                    }
                    Err(e @ (HostError::Crashed | HostError::Timeout | HostError::Spawn(_))) => {
                        self.failures += 1;
                        tracing::warn!(error = %e, failures = self.failures, "compile failed; restarting the engine");
                        if self.failures <= 3 {
                            session.status(EngineState::Restarting, Some("Restarting compiler…".into()));
                            // The next request respawns the process; re-send buffers, then compile.
                            let _ = self.tx.send(EngineMsg::Resync);
                        } else {
                            session.status(EngineState::Crashed, Some(e.to_string()));
                        }
                        return true;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "compile request failed");
                        session.status(EngineState::Idle, Some(e.to_string()));
                    }
                }
                if self.full_pending {
                    // The idle full pass was queued while the draft was still running.
                    self.full_pending = false;
                    let _ = self.want.take();
                    self.request_compile();
                    return true;
                }
                match self.want.take() {
                    Some(w) if w > seq => {
                        self.seq_sent = self.seq_sent.max(w);
                        self.request_compile();
                    }
                    _ => session.status(EngineState::Idle, None),
                }
            }
            EngineMsg::Shutdown => return false,
        }
        true
    }

    /// Send the full current text of `path` (or drop the overlay if it's closed).
    async fn set_file(&self, path: &str) {
        let Some(s) = self.session.upgrade() else { return };
        let content = s.store.lock().await.get(path).map(|d| d.text());
        if let Err(e) = self.host.call(Request::SetFile { path: path.to_string(), content }).await {
            tracing::warn!(error = %e, path, "engine SetFile failed");
        }
    }

    /// A LaTeX draft pass needs one more (full) pass after the idle pause.
    fn note_edit(&mut self) {
        if self.latex {
            self.full_at = Some(tokio::time::Instant::now() + LATEX_FULL_BUILD);
        }
    }

    fn request_compile(&mut self) {
        let seq = self.seq_sent;
        if self.compiling.is_some() {
            self.want = Some(self.want.map_or(seq, |w| w.max(seq)));
            return;
        }
        self.compiling = Some(seq);
        if let Some(s) = self.session.upgrade() {
            s.status(EngineState::Compiling, None);
        }
        let host = self.host.clone();
        let tx = self.tx.clone();
        super::spawn(async move {
            let result = host.compile(seq).await;
            let _ = tx.send(EngineMsg::Compiled { seq, result });
        });
    }
}

/// `HostEvent`s → `engine://status` / `engine://package-progress`.
async fn forward_events(host: Arc<Engine>, session: Weak<WriteSession>, tx: EngineTx) {
    let mut rx = host.events();
    drop(host);
    loop {
        let ev = match rx.recv().await {
            Ok(ev) => ev,
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
            Err(_) => break,
        };
        let Some(s) = session.upgrade() else { break };
        if tx.is_closed() {
            break;
        }
        match ev {
            HostEvent::Engine(engine_host::EngineEvent::PackageProgress { spec, downloaded, total, done }) => {
                s.notifier.write_event(WriteEvent::PackageProgress(PackageProgressEvent {
                    project_id: s.project_id.to_string(),
                    spec,
                    downloaded,
                    total,
                    done,
                }));
            }
            HostEvent::Restarting => s.status(EngineState::Restarting, Some("Restarting compiler…".into())),
            HostEvent::Restarted => {
                let _ = tx.send(EngineMsg::Resync);
            }
            HostEvent::Sticky => s.status(EngineState::Crashed, Some(HostError::Sticky.to_string())),
        }
    }
}

// ── Page cache (twpreview://) ───────────────────────────────────────────────

#[derive(Clone)]
pub struct RenderedPage {
    pub png: bool,
    pub bytes: Arc<Vec<u8>>,
}

#[derive(Default)]
pub struct PageCache {
    map: HashMap<u128, RenderedPage>,
    order: VecDeque<u128>,
}

/// One content hash, two renderings: SVG (crisp at any zoom) and PNG (decoded
/// off the main thread; used by the pane while typing).
fn page_key(hash: u128, png: bool) -> u128 {
    if png { hash ^ (1u128 << 127) } else { hash }
}

impl PageCache {
    pub fn get(&mut self, hash: u128, png: bool) -> Option<RenderedPage> {
        let key = page_key(hash, png);
        let hit = self.map.get(&key).cloned()?;
        if let Some(i) = self.order.iter().position(|h| *h == key) {
            self.order.remove(i);
        }
        self.order.push_back(key);
        Some(hit)
    }

    pub fn contains(&self, hash: u128, png: bool) -> bool {
        self.map.contains_key(&page_key(hash, png))
    }

    pub fn insert(&mut self, hash: u128, page: RenderedPage) {
        let hash = page_key(hash, page.png);
        if self.map.insert(hash, page).is_none() {
            self.order.push_back(hash);
        }
        while self.order.len() > PAGE_CACHE_CAP {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
    }
}

/// Pages around the viewport pre-rendered after a compile (± the radius).
pub const PREFETCH_RADIUS: u32 = 2;

/// Pages worth pre-rendering now: viewport ± [`PREFETCH_RADIUS`] whose page image
/// is not cached yet, nearest to the viewport first. Pure, so it is tested without
/// an engine.
pub(crate) fn prefetch_plan(pages: &[PageMeta], viewport: &[u32], cached: impl Fn(u128) -> bool) -> Vec<(u32, u128)> {
    let (lo, hi) = match (viewport.iter().min(), viewport.iter().max()) {
        (Some(lo), Some(hi)) => (lo.saturating_sub(PREFETCH_RADIUS), hi + PREFETCH_RADIUS),
        _ => (0, PREFETCH_RADIUS),
    };
    let mut out: Vec<(u32, u128)> =
        (lo..=hi).filter_map(|i| pages.get(i as usize).map(|m| (i, m.hash))).filter(|(_, h)| !cached(*h)).collect();
    out.sort_by_key(|(p, _)| viewport.iter().map(|v| v.abs_diff(*p)).min().unwrap_or(0));
    out
}

/// Clears [`WriteSession::prefetching`] on every exit of a prefetch run.
struct PrefetchGuard<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for PrefetchGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

impl WriteSession {
    /// A rendered page by content hash: app cache, else `RenderPages` on the
    /// project's engine (PNG thumbnail render on engines without it). Never
    /// returns a different page than `hash` (the UI must not show stale pages).
    ///
    /// `png`: raster (decoded off the main thread) instead of SVG. The pane asks
    /// for PNG while typing: WebKit decodes SVG synchronously on the main thread,
    /// which froze the editor for ~0.5 s on complex pages.
    pub async fn rendered_page(&self, page: u32, hash: u128, png: bool) -> Option<RenderedPage> {
        if let Some(hit) = self.pages.lock().expect("pages lock").get(hash, png) {
            return Some(hit);
        }
        let host = self.running_engine().await?;
        let _render = self.render_lock.lock().await;
        if let Some(hit) = self.pages.lock().expect("pages lock").get(hash, png) {
            return Some(hit);
        }
        if self.render_pages_supported.load(std::sync::atomic::Ordering::Relaxed) {
            let format = if png {
                RenderFormat::Png { scale: PNG_FALLBACK_SCALE }
            } else {
                RenderFormat::Svg { fallback_scale: PNG_FALLBACK_SCALE }
            };
            match host.call(Request::RenderPages { pages: vec![page], format }).await {
                Ok(Response::Rendered(pages)) => {
                    self.cache_rendered(pages);
                    return self.pages.lock().expect("pages lock").get(hash, png);
                }
                Ok(other) => tracing::warn!(?other, "unexpected RenderPages response"),
                Err(HostError::Engine(e)) => {
                    tracing::info!(error = %e, "engine cannot RenderPages; using PNG renders");
                    self.render_pages_supported.store(false, std::sync::atomic::Ordering::Relaxed);
                }
                Err(e) => {
                    tracing::warn!(error = %e, "RenderPages failed");
                    return None;
                }
            }
        }
        // Fallback: PNG of the last successful build, only if it is the requested page.
        let meta = self
            .last_compile
            .lock()
            .expect("compile lock")
            .as_ref()
            .and_then(|c| c.pages.get(page as usize).copied())?;
        if meta.hash != hash {
            return None;
        }
        let width_px = (meta.width_pt * f64::from(PNG_FALLBACK_SCALE)).round().max(1.0) as u32;
        match host.call(Request::RenderThumbnail { page, width_px }).await {
            Ok(Response::Thumbnail { png, .. }) => {
                let r = RenderedPage { png: true, bytes: Arc::new(png) };
                self.pages.lock().expect("pages lock").insert(hash, r.clone());
                Some(r)
            }
            _ => None,
        }
    }

    fn cache_rendered(&self, pages: Vec<engine_host::protocol::RenderedPage>) {
        let mut cache = self.pages.lock().expect("pages lock");
        for p in pages {
            let png = matches!(p.format, engine_host::protocol::RenderedFormat::Png);
            cache.insert(p.hash, RenderedPage { png, bytes: Arc::new(p.bytes) });
        }
    }

    /// After a compile: render changed pages near the viewport into the app cache
    /// so the `<img>` swaps without another engine round trip.
    ///
    /// One run at a time (typing produces compiles faster than pages render): a
    /// compile that arrives while a run is going is picked up by that run's next
    /// iteration instead of queueing another task. The cache is checked again
    /// under the render lock, so a page the UI already asked for is not rendered
    /// twice.
    pub(crate) async fn prefetch_pages(self: Arc<Self>) {
        if !self.render_pages_supported.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        if self.prefetching.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let _guard = PrefetchGuard(&self.prefetching);
        loop {
            let Some(host) = self.running_engine().await else { return };
            let metas = {
                let compile = self.last_compile.lock().expect("compile lock");
                let Some(c) = compile.as_ref() else { return };
                let viewport = self.viewport.lock().expect("viewport lock").clone();
                let cache = self.pages.lock().expect("pages lock");
                prefetch_plan(&c.pages, &viewport, |h| cache.contains(h, true))
            };
            if metas.is_empty() {
                return;
            }
            let _render = self.render_lock.lock().await;
            // A UI request (`twpreview://`) or an earlier run may have cached these meanwhile.
            let pages: Vec<u32> = {
                let cache = self.pages.lock().expect("pages lock");
                metas.iter().filter(|(_, h)| !cache.contains(*h, true)).map(|(p, _)| *p).collect()
            };
            if pages.is_empty() {
                continue; // re-read `last_compile`: pages of a newer compile may be waiting
            }
            // The pane shows PNG (main-thread-safe decode); zoomable views render SVG on demand.
            let format = RenderFormat::Png { scale: PNG_FALLBACK_SCALE };
            match host.call(Request::RenderPages { pages, format }).await {
                Ok(Response::Rendered(rendered)) => {
                    self.cache_rendered(rendered);
                }
                Err(HostError::Engine(_)) => {
                    self.render_pages_supported.store(false, std::sync::atomic::Ordering::Relaxed);
                    return;
                }
                _ => {}
            }
        }
    }

    /// Wait until every edit sent so far reached the engine (IDE requests).
    pub(crate) async fn engine_barrier(&self) {
        let Some(tx) = self.engine_tx() else { return };
        let (done, wait) = oneshot::channel();
        if tx.send(EngineMsg::Barrier(done)).is_ok() {
            let _ = tokio::time::timeout(Duration::from_secs(5), wait).await;
        }
    }
}

/// Measure helper for tests/smoke: time since `t`, in ms.
pub fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metas(n: u32) -> Vec<PageMeta> {
        (0..n).map(|i| PageMeta { hash: 100 + u128::from(i), width_pt: 595.0, height_pt: 842.0 }).collect()
    }

    struct Null;

    impl crate::state::Notifier for Null {
        fn projects_changed(&self) {}
        fn fs_changed(&self, _: crate::events::FsChanged) {}
        fn vcs_status(&self, _: crate::events::VcsStatus) {}
        fn write_event(&self, _: crate::events::WriteEvent) {}
    }

    #[tokio::test]
    async fn not_installed_engine_clears_a_pending_full_build() {
        use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

        let tmp = tempfile::tempdir().unwrap();
        let components = Arc::new(components::ComponentsManager::new(components::ManagerConfig::from_env(
            tmp.path().join("components"),
        )));
        let session = WriteSession::new(
            tw_core::ProjectId::new(),
            tmp.path().to_path_buf(),
            Arc::new(Null),
            components,
            tw_core::settings::EditorSettings::default(),
            tw_core::settings::LatexSettings::default(),
            None,
            false,
            Default::default(),
        );
        let host = Arc::new(Engine::Latex(Arc::new(latex_host::LatexHost::new(latex_host::LatexConfig::new(
            None,
            LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::None, shell_escape: false },
            tmp.path().join("components"),
        )))));
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut worker = Worker {
            host,
            session: Arc::downgrade(&session),
            tx,
            seq_sent: 0,
            compiling: Some(0),
            want: Some(1),
            deadline: None,
            full_at: None,
            full_pending: true,
            latex: true,
            failures: 0,
        };

        let alive = worker
            .handle(EngineMsg::Compiled {
                seq: 0,
                result: Err(HostError::NotInstalled("TeX Live is not installed".into())),
            })
            .await;
        assert!(alive);
        assert!(!worker.full_pending, "no extra full pass after NotInstalled");
        assert!(worker.want.is_none());
    }

    #[test]
    fn prefetch_plan_is_the_visible_window_without_cached_pages_nearest_first() {
        let pages = metas(10);
        // Viewport = pages 4 and 5; 5 is already rendered (a UI request won).
        let plan = prefetch_plan(&pages, &[4, 5], |h| h == 105);
        let got: Vec<u32> = plan.iter().map(|(p, _)| *p).collect();
        assert_eq!(got, vec![4, 3, 6, 2, 7], "±2 around the viewport, nearest first, no cached page");
        assert_eq!(plan[0].1, 104, "hash comes with the page index");
    }

    #[test]
    fn prefetch_plan_is_empty_when_the_visible_window_is_cached() {
        let pages = metas(10);
        assert!(prefetch_plan(&pages, &[2, 3], |_| true).is_empty());
    }

    #[test]
    fn page_cache_keeps_svg_and_png_apart() {
        let mut c = PageCache::default();
        c.insert(7, RenderedPage { png: false, bytes: Arc::new(vec![1]) });
        c.insert(7, RenderedPage { png: true, bytes: Arc::new(vec![2]) });
        assert_eq!(c.get(7, false).unwrap().bytes.as_slice(), &[1]);
        assert_eq!(c.get(7, true).unwrap().bytes.as_slice(), &[2]);
    }

    #[test]
    fn page_cache_is_lru() {
        let mut c = PageCache::default();
        for h in 0..(PAGE_CACHE_CAP as u128 + 5) {
            c.insert(h, RenderedPage { png: false, bytes: Arc::new(vec![]) });
            if h == PAGE_CACHE_CAP as u128 - 1 {
                assert!(c.get(0, false).is_some());
            }
        }
        assert!(c.contains(0, false), "recently used survives");
        assert!(!c.contains(1, false));
        assert_eq!(c.map.len(), PAGE_CACHE_CAP);
    }
}
