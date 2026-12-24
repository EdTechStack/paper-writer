use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use engine_protocol::{
    CompileResult, FrameError, HELLO_ID, OpenProject, PROTOCOL_VERSION, Request, RequestFrame, Response, ResponseFrame,
    TextEdit,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{Mutex, broadcast, oneshot};
use tw_core::process::{self, ProcessTree};
use tw_core::{AppError, ErrorKind};

/// File name of the engine binary inside `<components>/typst-engine/<ver>/`.
pub const ENGINE_BIN_NAME: &str = tw_core::product::ENGINE_FILE;

/// Where a Linux package ships the engine: `/usr/lib/Paper Writer/tw-typst-engine`
/// (deb/rpm) or `$APPDIR/usr/lib/Paper Writer/tw-typst-engine` (AppImage).
/// Resolved from the executable path so it still works after
/// `scrub_appimage_env()` drops `APPDIR`.
#[cfg(target_os = "linux")]
pub fn bundled_engine_path() -> Option<PathBuf> {
    let name = tw_core::product::ENGINE_FILE;
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for lib in [tw_core::product::NAME, tw_core::product::BINARY] {
            dirs.push(dir.join("../lib").join(lib));
        }
        dirs.push(dir.to_path_buf());
    }
    if let Some(appdir) = std::env::var_os("APPDIR").filter(|v| !v.is_empty()) {
        let root = PathBuf::from(appdir).join("usr/lib");
        for lib in [tw_core::product::NAME, tw_core::product::BINARY] {
            dirs.push(root.join(lib));
        }
    }
    for lib in [tw_core::product::NAME, tw_core::product::BINARY] {
        dirs.push(Path::new("/usr/lib").join(lib));
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| is_executable(p))
}

#[cfg(not(target_os = "linux"))]
pub fn bundled_engine_path() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// `<components>/typst-engine/<version>/tw-typst-engine`, unless `TW_ENGINE_BIN`
/// points at a locally built engine (dev only), or the Linux package ships the
/// same Typst version in its resources.
pub fn engine_binary_path(components_dir: &Path, version: &str) -> PathBuf {
    if let Some(p) = std::env::var_os("TW_ENGINE_BIN").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    if version == tw_core::project::DEFAULT_TYPST_VERSION
        && let Some(bundled) = bundled_engine_path()
    {
        return bundled;
    }
    components_dir.join("typst-engine").join(version).join(ENGINE_BIN_NAME)
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub binary: PathBuf,
    pub handshake_timeout: Duration,
    /// Compile / export (first compiles may download packages).
    pub compile_timeout: Duration,
    /// Everything else.
    pub request_timeout: Duration,
    /// Restarts allowed within [`Self::restart_window`] before the sticky error.
    pub max_restarts: usize,
    pub restart_window: Duration,
    /// A running engine with no request for this long is stopped (memory + CPU).
    /// The next request starts a fresh one and replays the project (transparent).
    pub idle_timeout: Duration,
}

impl EngineConfig {
    pub fn new(binary: PathBuf) -> Self {
        Self {
            binary,
            handshake_timeout: Duration::from_secs(10),
            compile_timeout: Duration::from_secs(120),
            request_timeout: Duration::from_secs(30),
            max_restarts: 3,
            restart_window: Duration::from_secs(60),
            idle_timeout: Duration::from_secs(10 * 60),
        }
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HostError {
    #[error("Typst compiler not installed ({0})")]
    NotInstalled(String),
    #[error("Could not start the Typst compiler: {0}")]
    Spawn(String),
    #[error("Typst compiler speaks protocol {got}, expected {expected}")]
    Protocol { got: u32, expected: u32 },
    #[error("The Typst compiler did not answer in time")]
    Timeout,
    #[error("The Typst compiler stopped unexpectedly")]
    Crashed,
    #[error("The Typst compiler keeps crashing. Restart compiler to try again.")]
    Sticky,
    #[error("{0}")]
    Engine(String),
}

impl From<HostError> for AppError {
    fn from(e: HostError) -> Self {
        let kind = match e {
            HostError::NotInstalled(_) => ErrorKind::NotFound,
            _ => ErrorKind::Engine,
        };
        AppError::new(kind, e.to_string())
    }
}

/// Lifecycle + unsolicited engine events, for the app to forward to the UI
/// (`engine://status`, `engine://package-progress`).
#[derive(Debug, Clone, PartialEq)]
pub enum HostEvent {
    /// Forwarded [`engine_protocol::Response::Event`] frame.
    Engine(engine_protocol::EngineEvent),
    /// The process died and is being restarted ("Restarting compiler…").
    Restarting,
    /// A fresh process is up again and the project/overlays were replayed.
    Restarted,
    /// Restart limit reached: sticky error until [`EngineHost::restart`].
    Sticky,
}

/// One supervised engine process. Cheap to share behind an `Arc`.
///
/// - **Pipelining**: requests are written as soon as they are issued; a reader
///   task routes responses back by id, so several requests can be in flight.
///   The engine answers in order.
/// - **Mirror**: the host keeps the open project, `sys.inputs`, the viewport
///   and the text of every overlay (applying `Update` edits itself), and
///   replays them into a restarted process.
/// - **Crash restart**: a dead process is respawned transparently on the next
///   request (max [`EngineConfig::max_restarts`] per window, then sticky).
///   State-changing requests that were cut off by a crash are covered by the
///   replay; queries are retried once.
pub struct EngineHost {
    config: EngineConfig,
    state: Mutex<State>,
    compiles: StdMutex<CompileQueue>,
    events: broadcast::Sender<HostEvent>,
    /// Last request instant (idle shutdown) and the monitor's wake signal.
    last_used: StdMutex<tokio::time::Instant>,
    touched: Arc<tokio::sync::Notify>,
    monitor: StdMutex<bool>,
}

#[derive(Default)]
struct State {
    process: Option<Process>,
    /// Instants of automatic restarts (not the first spawn).
    restarts: VecDeque<Instant>,
    spawned_once: bool,
    /// Stopped by the 10 min idle timer, not a crash: no restart events.
    idle_stopped: bool,
    sticky: bool,
    typst_version: Option<String>,
    mirror: Mirror,
    /// Result of the last compile in the current project, replayed into a fresh
    /// process so a restart (idle stop, crash) keeps a compiled document.
    compiled: Option<CompileResult>,
    next_id: u64,
}

/// What a fresh process needs to get to the current state.
#[derive(Default, Clone)]
struct Mirror {
    open: Option<OpenProject>,
    /// `SetInputs` after the `Open` (overrides `open.inputs`).
    inputs: Option<BTreeMap<String, String>>,
    overlays: BTreeMap<String, String>,
    viewport: Option<Vec<u32>>,
}

type Pending = Arc<StdMutex<HashMap<u64, oneshot::Sender<Result<Response, HostError>>>>>;

struct Process {
    child: Child,
    /// Ends the engine (and its children) with the app.
    tree: ProcessTree,
    stdin: ChildStdin,
    pending: Pending,
    alive: Arc<AtomicBool>,
}

impl Process {
    fn is_alive(&mut self) -> bool {
        self.alive.load(Ordering::SeqCst) && matches!(self.child.try_wait(), Ok(None))
    }
}

/// Compile coalescing: one compile in flight plus at most one waiting.
#[derive(Default)]
struct CompileQueue {
    in_flight: bool,
    waiting: Option<oneshot::Sender<Turn>>,
}

enum Turn {
    /// The in-flight compile finished: run yours now.
    Go,
    /// A newer compile replaced yours.
    Superseded,
}

impl EngineHost {
    pub fn new(config: EngineConfig) -> Self {
        let (events, _) = broadcast::channel(64);
        Self {
            config,
            state: Mutex::new(State { next_id: 1, ..Default::default() }),
            compiles: StdMutex::default(),
            events,
            last_used: StdMutex::new(tokio::time::Instant::now()),
            touched: Arc::new(tokio::sync::Notify::new()),
            monitor: StdMutex::new(false),
        }
    }

    /// Stop a running engine after `config.idle_timeout` without requests; the next
    /// request starts a new process and replays project + overlays, without the
    /// "Restarting compiler…" UI state. Call once per host (idempotent).
    pub fn start_idle_monitor(self: &Arc<Self>) {
        let mut started = self.monitor.lock().expect("idle monitor");
        if *started || tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        *started = true;
        let weak = Arc::downgrade(self);
        let touched = self.touched.clone();
        tokio::spawn(async move {
            loop {
                // Armed by the first request / spawn; after an idle stop, wait for the next one.
                touched.notified().await;
                loop {
                    let Some(host) = weak.upgrade() else { return };
                    let timeout = host.config.idle_timeout;
                    let deadline = *host.last_used.lock().expect("last used") + timeout;
                    tokio::select! {
                        _ = touched.notified() => {} // activity: new deadline next round
                        _ = tokio::time::sleep_until(deadline) => {
                            drop(host);
                            let Some(host) = weak.upgrade() else { return };
                            let now = tokio::time::Instant::now();
                            if !host.stop_if_idle(now, timeout).await {
                                // Activity raced the timer: recompute the deadline.
                                continue;
                            }
                            break;
                        }
                    }
                }
            }
        });
    }

    fn touch(&self) {
        if self.monitor.lock().map(|m| *m).unwrap_or(false) {
            *self.last_used.lock().expect("last used") = tokio::time::Instant::now();
            self.touched.notify_one();
        }
    }

    async fn has_process(&self) -> bool {
        self.state.lock().await.process.is_some()
    }

    /// Stop the engine when `now` is at least `idle` after the last request.
    /// Returns `true` if it stopped. The monitor passes the real clock; tests pass
    /// a fake one.
    async fn stop_if_idle(&self, now: tokio::time::Instant, idle: Duration) -> bool {
        let last = *self.last_used.lock().expect("last used");
        if now.saturating_duration_since(last) < idle || !self.has_process().await {
            return false;
        }
        // Mark the polite stop *before* shutting down: a request arriving in the
        // gap must restart transparently, not count as a crash.
        self.state.lock().await.idle_stopped = true;
        // A request may have arrived between the idle check and the mark.
        if now.saturating_duration_since(*self.last_used.lock().expect("last used")) < idle {
            self.state.lock().await.idle_stopped = false;
            return false;
        }
        tracing::info!(idle_secs = idle.as_secs(), "stopping idle engine");
        self.stop_idle().await;
        true
    }

    /// Polite stop from the idle timer. Keeps the mirror so the next request is transparent.
    async fn stop_idle(&self) {
        self.shutdown().await;
        self.state.lock().await.idle_stopped = true;
    }

    /// Subscribe to lifecycle and engine events (package progress).
    pub fn events(&self) -> broadcast::Receiver<HostEvent> {
        self.events.subscribe()
    }

    /// Coalesced compile (Issue 2 §1.2): at most one compile in flight plus one
    /// pending; when several callers wait, only the newest `rev` runs and the
    /// superseded callers get `Ok(None)`.
    pub async fn compile(&self, rev: u64) -> Result<Option<CompileResult>, HostError> {
        let turn = {
            let mut q = self.compiles.lock().expect("compile queue");
            if q.in_flight {
                let (tx, rx) = oneshot::channel();
                if let Some(previous) = q.waiting.replace(tx) {
                    let _ = previous.send(Turn::Superseded);
                }
                Some(rx)
            } else {
                q.in_flight = true;
                None
            }
        };
        if let Some(rx) = turn {
            match rx.await {
                Ok(Turn::Go) => {}
                Ok(Turn::Superseded) | Err(_) => return Ok(None),
            }
        }
        // We own the in-flight slot; hand it over when done (also on error or
        // if this future is dropped).
        let _handover = Handover(self);
        match self.call(Request::Compile { rev }).await? {
            Response::Compiled(c) => Ok(Some(c)),
            other => Err(HostError::Engine(format!("unexpected engine response: {other:?}"))),
        }
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Typst version reported by the running engine (after the first request).
    pub async fn typst_version(&self) -> Option<String> {
        self.state.lock().await.typst_version.clone()
    }

    /// Process id of the running engine (diagnostics, tests).
    pub async fn pid(&self) -> Option<u32> {
        self.state.lock().await.process.as_ref().and_then(|p| p.child.id())
    }

    /// Current text of an overlay as the host mirrors it (after `Update`s).
    pub async fn overlay_text(&self, path: &str) -> Option<String> {
        self.state.lock().await.mirror.overlays.get(path).cloned()
    }

    /// Start the engine now (handshake) instead of on the first request.
    pub async fn start(&self) -> Result<String, HostError> {
        let mut st = self.state.lock().await;
        self.ensure_running(&mut st, true).await?;
        Ok(st.typst_version.clone().unwrap_or_default())
    }

    /// Clear the sticky error and kill the current process ("Restart compiler").
    /// The next request starts a fresh engine and replays the project.
    pub async fn restart(&self) {
        let mut st = self.state.lock().await;
        st.sticky = false;
        st.restarts.clear();
        if let Some(mut p) = st.process.take() {
            p.tree.kill();
            let _ = p.child.kill().await;
        }
    }

    pub async fn is_sticky(&self) -> bool {
        self.state.lock().await.sticky
    }

    /// Send one request and wait for its response (other requests may be in
    /// flight at the same time).
    pub async fn request(&self, request: Request) -> Result<Response, HostError> {
        if !matches!(request, Request::Shutdown) {
            self.touch();
        }
        let mutating = matches!(
            request,
            Request::Open(_)
                | Request::SetFile { .. }
                | Request::Update { .. }
                | Request::SetInputs { .. }
                | Request::Viewport { .. }
        );
        let timeout = match request {
            Request::Compile { .. } | Request::ExportPdf(_) => self.config.compile_timeout,
            _ => self.config.request_timeout,
        };
        let mut attempts = 0;
        // A compile restores the compiled document itself; a shutdown must not
        // compile first. Every other request relies on the replayed compile.
        let recompile = !matches!(request, Request::Compile { .. } | Request::Shutdown | Request::Open(_));
        loop {
            attempts += 1;
            let rx = {
                let mut st = self.state.lock().await;
                self.ensure_running(&mut st, recompile).await?;
                if matches!(request, Request::Open(_)) {
                    st.compiled = None;
                }
                if mutating {
                    apply_to_mirror(&mut st.mirror, &request)?;
                }
                send(&mut st, request.clone()).await?
            };
            let result = match tokio::time::timeout(timeout, rx).await {
                Ok(Ok(result)) => result,
                Ok(Err(_)) => Err(HostError::Crashed),
                Err(_) => {
                    tracing::warn!("engine request timed out; killing process");
                    self.kill().await;
                    return Err(HostError::Timeout);
                }
            };
            match result {
                Ok(response) => {
                    self.after_response(&request, &response).await;
                    return Ok(response);
                }
                Err(HostError::Crashed) if mutating => {
                    // The mirror already holds this change: a restart replays it.
                    let mut st = self.state.lock().await;
                    self.ensure_running(&mut st, true).await?;
                    return Ok(Response::Ok);
                }
                Err(HostError::Crashed) if attempts < 2 && !matches!(request, Request::Shutdown) => {
                    tracing::warn!("engine crashed during a request; retrying once");
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Convenience: request and map `Response::Error` to `HostError::Engine`.
    pub async fn call(&self, request: Request) -> Result<Response, HostError> {
        match self.request(request).await? {
            Response::Error { message } => Err(HostError::Engine(message)),
            other => Ok(other),
        }
    }

    pub async fn shutdown(&self) {
        let _ = self.request(Request::Shutdown).await;
        let mut st = self.state.lock().await;
        if let Some(mut p) = st.process.take() {
            let _ = tokio::time::timeout(Duration::from_secs(2), p.child.wait()).await;
            p.tree.kill();
            let _ = p.child.kill().await;
        }
    }

    async fn kill(&self) {
        let mut st = self.state.lock().await;
        if let Some(mut p) = st.process.take() {
            p.tree.kill();
            let _ = p.child.kill().await;
        }
    }

    async fn after_response(&self, request: &Request, response: &Response) {
        match (request, response) {
            (Request::Open(_), Response::Error { .. }) => {
                // Don't replay a project the engine can't open.
                let mut st = self.state.lock().await;
                st.mirror = Mirror::default();
                st.compiled = None;
            }
            (Request::Compile { .. }, Response::Compiled(c)) => {
                self.state.lock().await.compiled = Some(c.clone());
            }
            _ => {}
        }
    }

    async fn ensure_running(&self, st: &mut State, recompile: bool) -> Result<(), HostError> {
        if let Some(p) = st.process.as_mut() {
            if p.is_alive() {
                return Ok(());
            }
            tracing::warn!("engine process exited");
            p.tree.kill();
            let _ = p.child.kill().await;
            st.process = None;
        }
        if st.sticky {
            return Err(HostError::Sticky);
        }
        let restarting = st.spawned_once && !st.idle_stopped;
        st.idle_stopped = false;
        if restarting {
            let now = Instant::now();
            while st.restarts.front().is_some_and(|t| now.duration_since(*t) > self.config.restart_window) {
                st.restarts.pop_front();
            }
            if st.restarts.len() >= self.config.max_restarts {
                st.sticky = true;
                let _ = self.events.send(HostEvent::Sticky);
                return Err(HostError::Sticky);
            }
            st.restarts.push_back(now);
            let _ = self.events.send(HostEvent::Restarting);
        }
        st.spawned_once = true;

        let (process, version) = self.spawn().await?;
        st.process = Some(process);
        st.typst_version = Some(version);
        self.touch();

        // Replay the open project, inputs, overlays and viewport (pipelined).
        let mirror = st.mirror.clone();
        if let Some(open) = mirror.open {
            let mut replies = vec![send(st, Request::Open(open)).await?];
            if let Some(inputs) = mirror.inputs {
                replies.push(send(st, Request::SetInputs { inputs }).await?);
            }
            for (path, content) in mirror.overlays {
                replies.push(send(st, Request::SetFile { path, content: Some(content) }).await?);
            }
            if let Some(pages) = mirror.viewport {
                replies.push(send(st, Request::Viewport { pages }).await?);
            }
            for rx in replies {
                let reply = tokio::time::timeout(self.config.request_timeout, rx)
                    .await
                    .map_err(|_| HostError::Timeout)?
                    .map_err(|_| HostError::Crashed)?;
                match reply? {
                    Response::Ok => {}
                    Response::Error { message } => return Err(HostError::Engine(message)),
                    other => return Err(HostError::Engine(format!("unexpected response {other:?}"))),
                }
            }
            // Restore the compiled document too: page requests after an idle stop
            // or crash must not see "nothing compiled yet". Skipped when the
            // request that woke us is itself a compile.
            if recompile && let Some(previous) = st.compiled.clone() {
                let rx = send(st, Request::Compile { rev: previous.rev }).await?;
                let reply = tokio::time::timeout(self.config.compile_timeout, rx)
                    .await
                    .map_err(|_| HostError::Timeout)?
                    .map_err(|_| HostError::Crashed)?;
                match reply? {
                    Response::Compiled(c) => st.compiled = Some(c),
                    other => return Err(HostError::Engine(format!("unexpected response {other:?}"))),
                }
            }
        }
        if restarting {
            let _ = self.events.send(HostEvent::Restarted);
        }
        Ok(())
    }

    async fn spawn(&self) -> Result<(Process, String), HostError> {
        let bin = &self.config.binary;
        if !bin.is_file() {
            return Err(HostError::NotInstalled(bin.display().to_string()));
        }
        let mut cmd = Command::new(bin);
        process::clean_env(cmd.as_std_mut(), process::PROXY_ENV);
        process::isolate(cmd.as_std_mut());
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        let handle = tokio::runtime::Handle::current();
        let mut child = process::spawn_anchored(move || {
            let _entered = handle.enter();
            cmd.spawn()
        })
        .map_err(|e| HostError::Spawn(e.to_string()))?;
        let tree = ProcessTree::adopt(child.id().unwrap_or(0));
        let stdin = child.stdin.take().ok_or_else(|| HostError::Spawn("no stdin".into()))?;
        let mut stdout = child.stdout.take().ok_or_else(|| HostError::Spawn("no stdout".into()))?;
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    tracing::warn!(target: "engine", "{line}");
                }
            });
        }

        let hello = match tokio::time::timeout(self.config.handshake_timeout, read_response(&mut stdout)).await {
            Ok(Ok(frame)) => frame,
            Ok(Err(_)) => {
                tree.kill();
                let _ = child.kill().await;
                return Err(HostError::Crashed);
            }
            Err(_) => {
                tree.kill();
                let _ = child.kill().await;
                return Err(HostError::Timeout);
            }
        };
        let version = match hello {
            ResponseFrame { id: HELLO_ID, response: Response::Hello { protocol, typst_version } } => {
                if protocol != PROTOCOL_VERSION {
                    tree.kill();
                    let _ = child.kill().await;
                    return Err(HostError::Protocol { got: protocol, expected: PROTOCOL_VERSION });
                }
                tracing::info!(%typst_version, binary = %bin.display(), "engine started");
                typst_version
            }
            other => {
                tree.kill();
                let _ = child.kill().await;
                return Err(HostError::Spawn(format!("unexpected handshake {other:?}")));
            }
        };

        let pending: Pending = Arc::default();
        let alive = Arc::new(AtomicBool::new(true));
        tokio::spawn(read_loop(stdout, pending.clone(), alive.clone(), self.events.clone()));
        Ok((Process { child, tree, stdin, pending, alive }, version))
    }
}

/// Hands the compile slot to the waiting compile (or frees it).
struct Handover<'a>(&'a EngineHost);

impl Drop for Handover<'_> {
    fn drop(&mut self) {
        let mut q = self.0.compiles.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(next) = q.waiting.take() {
            if next.send(Turn::Go).is_ok() {
                return;
            }
        }
        q.in_flight = false;
    }
}

/// Register a pending reply and write the frame (keeps send order = mirror order).
async fn send(st: &mut State, request: Request) -> Result<oneshot::Receiver<Result<Response, HostError>>, HostError> {
    let id = st.next_id;
    st.next_id += 1;
    let process = st.process.as_mut().ok_or(HostError::Crashed)?;
    let frame = engine_protocol::encode(&RequestFrame { id, request }).map_err(|e| HostError::Engine(e.to_string()))?;
    let (tx, rx) = oneshot::channel();
    process.pending.lock().expect("pending").insert(id, tx);
    if !process.alive.load(Ordering::SeqCst) {
        process.pending.lock().expect("pending").remove(&id);
        return Err(HostError::Crashed);
    }
    // Written while holding the state lock: send order = mirror order. The
    // engine's reader thread drains stdin continuously, so this is quick.
    let write = async {
        process.stdin.write_all(&frame).await?;
        process.stdin.flush().await
    };
    if write.await.is_err() {
        process.alive.store(false, Ordering::SeqCst);
        process.pending.lock().expect("pending").remove(&id);
        return Err(HostError::Crashed);
    }
    Ok(rx)
}

/// Apply a state-changing request to the host's mirror (validating edits
/// against the mirrored text, so host and engine never diverge).
fn apply_to_mirror(m: &mut Mirror, request: &Request) -> Result<(), HostError> {
    match request {
        Request::Open(open) => {
            *m = Mirror { open: Some(open.clone()), ..Default::default() };
        }
        Request::SetInputs { inputs } => m.inputs = Some(inputs.clone()),
        Request::Viewport { pages } => m.viewport = Some(pages.clone()),
        Request::SetFile { path, content } => {
            match content {
                Some(c) => m.overlays.insert(path.clone(), c.clone()),
                None => m.overlays.remove(path),
            };
        }
        Request::Update { path, edits } => {
            let text = match m.overlays.get_mut(path) {
                Some(t) => t,
                None => {
                    let root = m
                        .open
                        .as_ref()
                        .map(|o| o.root.clone())
                        .ok_or_else(|| HostError::Engine("no project open".into()))?;
                    let disk = tw_core::fsutil::read_text(root.join(path))
                        .map_err(|e| HostError::Engine(format!("{path}: {e}")))?;
                    m.overlays.entry(path.clone()).or_insert(disk)
                }
            };
            let mut next = text.clone();
            apply_edits(&mut next, edits).map_err(|e| HostError::Engine(format!("{path}: {e}")))?;
            *text = next;
        }
        _ => {}
    }
    Ok(())
}

/// Apply byte edits in order (each relative to the text after the previous one).
pub(crate) fn apply_edits(text: &mut String, edits: &[TextEdit]) -> Result<(), String> {
    for (i, e) in edits.iter().enumerate() {
        let (start, end) = (e.start as usize, e.end as usize);
        if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(format!("edit {i} ({start}..{end}) is out of bounds or splits a character"));
        }
        text.replace_range(start..end, &e.text);
    }
    Ok(())
}

async fn read_loop(
    mut stdout: ChildStdout,
    pending: Pending,
    alive: Arc<AtomicBool>,
    events: broadcast::Sender<HostEvent>,
) {
    loop {
        match read_response(&mut stdout).await {
            Ok(ResponseFrame { id: HELLO_ID, response: Response::Event(event) }) => {
                let _ = events.send(HostEvent::Engine(event));
            }
            Ok(ResponseFrame { id, response }) => {
                let waiter = pending.lock().expect("pending").remove(&id);
                match waiter {
                    Some(tx) => {
                        let _ = tx.send(Ok(response));
                    }
                    None => tracing::debug!(id, "dropping engine response nobody waits for"),
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "engine output closed");
                break;
            }
        }
    }
    alive.store(false, Ordering::SeqCst);
    for (_, tx) in pending.lock().expect("pending").drain() {
        let _ = tx.send(Err(HostError::Crashed));
    }
}

async fn read_response(stdout: &mut ChildStdout) -> Result<ResponseFrame, FrameError> {
    let mut prefix = [0u8; 4];
    stdout.read_exact(&mut prefix).await?;
    let len = engine_protocol::frame_len(prefix)?;
    let mut payload = vec![0u8; len];
    stdout.read_exact(&mut payload).await?;
    engine_protocol::decode_payload(&payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_binary_is_not_installed() {
        let host = EngineHost::new(EngineConfig::new("/nonexistent/tw-typst-engine".into()));
        let err = host.request(Request::Compile { rev: 1 }).await.unwrap_err();
        assert!(matches!(err, HostError::NotInstalled(_)));
        let app: AppError = err.into();
        assert_eq!(app.kind, ErrorKind::NotFound);
    }

    /// A fake "engine" that crashes immediately → restarts are capped, then sticky.
    #[cfg(unix)]
    #[tokio::test]
    async fn crash_loop_becomes_sticky() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("tw-typst-engine");
        std::fs::write(&bin, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let host = EngineHost::new(EngineConfig::new(bin));
        let mut events = host.events();
        // First spawn + 3 restarts fail with Crashed, the 5th attempt is sticky.
        for _ in 0..4 {
            assert_eq!(host.request(Request::Compile { rev: 1 }).await.unwrap_err(), HostError::Crashed);
        }
        assert_eq!(host.request(Request::Compile { rev: 1 }).await.unwrap_err(), HostError::Sticky);
        assert!(host.is_sticky().await);
        let mut seen = Vec::new();
        while let Ok(e) = events.try_recv() {
            seen.push(e);
        }
        assert_eq!(seen.iter().filter(|e| **e == HostEvent::Restarting).count(), 3);
        assert_eq!(seen.last(), Some(&HostEvent::Sticky));
        host.restart().await;
        assert_eq!(host.request(Request::Compile { rev: 1 }).await.unwrap_err(), HostError::Crashed);
    }

    #[test]
    fn mirror_applies_edits_in_order() {
        let mut m = Mirror::default();
        apply_to_mirror(&mut m, &Request::SetFile { path: "a.typ".into(), content: Some("héllo world".into()) })
            .unwrap();
        let edits =
            vec![TextEdit { start: 0, end: 0, text: "Oh, ".into() }, TextEdit { start: 4, end: 10, text: "hi".into() }];
        apply_to_mirror(&mut m, &Request::Update { path: "a.typ".into(), edits }).unwrap();
        assert_eq!(m.overlays["a.typ"], "Oh, hi world");
        // Splitting `é` is rejected and leaves the text alone.
        apply_to_mirror(&mut m, &Request::SetFile { path: "b.typ".into(), content: Some("é".into()) }).unwrap();
        assert!(
            apply_to_mirror(
                &mut m,
                &Request::Update { path: "b.typ".into(), edits: vec![TextEdit { start: 1, end: 1, text: "x".into() }] }
            )
            .is_err()
        );
        assert_eq!(m.overlays["b.typ"], "é");
        // Open resets everything.
        apply_to_mirror(&mut m, &Request::Open(OpenProject::default())).unwrap();
        assert!(m.overlays.is_empty());
    }

    #[test]
    fn binary_path_layout() {
        if std::env::var_os("TW_ENGINE_BIN").is_none() && bundled_engine_path().is_none() {
            let name = if cfg!(windows) { "tw-typst-engine.exe" } else { "tw-typst-engine" };
            assert_eq!(engine_binary_path(Path::new("/c"), "0.15.1"), Path::new("/c/typst-engine/0.15.1").join(name));
            // Another pinned version never uses the bundled engine.
            assert_eq!(engine_binary_path(Path::new("/c"), "0.14.2"), Path::new("/c/typst-engine/0.14.2").join(name));
        }
    }

    /// Fake engine: answers the handshake and request id 1 with `Ok`, then sleeps.
    #[cfg(unix)]
    fn fake_engine(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let frames = dir.join("frames.bin");
        let mut bytes = engine_protocol::encode(&ResponseFrame {
            id: HELLO_ID,
            response: Response::Hello { protocol: PROTOCOL_VERSION, typst_version: "0.15.1".into() },
        })
        .unwrap();
        bytes.extend(engine_protocol::encode(&ResponseFrame { id: 1, response: Response::Ok }).unwrap());
        std::fs::write(&frames, bytes).unwrap();
        let bin = dir.join("tw-typst-engine");
        std::fs::write(&bin, format!("#!/bin/sh\ncat '{}'\nsleep 3600\n", frames.display())).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        bin
    }

    /// The 10 min idle timer stops the process; the next request starts a new one
    /// without the crash-restart UI events (transparent). Fake clock: no waiting.
    #[cfg(unix)]
    #[tokio::test]
    async fn idle_engine_stops_and_restarts_transparently() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = EngineConfig::new(fake_engine(dir.path()));
        config.idle_timeout = Duration::from_secs(10 * 60);
        let host = Arc::new(EngineHost::new(config));
        let mut events = host.events();
        assert_eq!(host.start().await.unwrap(), "0.15.1");
        assert!(host.pid().await.is_some());

        let last = *host.last_used.lock().expect("last used");
        let idle = Duration::from_secs(10 * 60);
        assert!(!host.stop_if_idle(last + Duration::from_secs(9 * 60), idle).await, "not idle yet");
        assert!(host.pid().await.is_some());
        assert!(host.stop_if_idle(last + Duration::from_secs(10 * 60), idle).await, "idle engine stopped");
        assert!(host.pid().await.is_none());

        assert_eq!(host.start().await.unwrap(), "0.15.1");
        assert!(host.pid().await.is_some(), "restarted on the next request");
        let mut seen = Vec::new();
        while let Ok(e) = events.try_recv() {
            seen.push(e);
        }
        assert!(
            !seen.iter().any(|e| matches!(e, HostEvent::Restarting | HostEvent::Restarted | HostEvent::Sticky)),
            "transparent: no restart events, got {seen:?}"
        );
    }
}
