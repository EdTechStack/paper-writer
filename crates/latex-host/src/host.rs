//! [`LatexHost`]: same public surface as `engine_host::EngineHost` as used by the
//! app (`services/write`, `export`, `thumbnails`).
//!
//! One host per project. It mirrors the open project and every overlay (edits
//! applied here, so host and build never diverge), writes the shadow tree,
//! coalesces compiles like `EngineHost`, and kills the running TeX process group
//! when a newer edit arrives.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use engine_host::{
    CompileResult, Diagnostic, HostError, HostEvent, PageMeta, Request, Response, Severity, SourceRange, TextEdit,
};
use latex_tools::ide::ProjectIndex;
use tokio::sync::{Mutex, broadcast, oneshot};
use tokio::time::Instant;
use tw_core::process::{self, ProcessTree};
use tw_core::project::LatexSpec;

use crate::build::{self, BuildError, Mode, Runner};
use crate::dist::{self, DistKind, Distribution};
use crate::log;
use crate::{ide_bridge, shadow, view};

/// What a missing package does (Settings › LaTeX, and the 03M demo links).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InstallMode {
    /// Install with `tlmgr` when allowed, then build again.
    #[default]
    Auto,
    /// No network: report the offline diagnostic (03M-offline).
    Offline,
    /// Demo 03M: report the install progress and keep the last good build; never
    /// blocks a screenshot on a real download.
    Pending,
}

#[derive(Debug, Clone)]
pub struct LatexConfig {
    /// TeX distribution to run (`None` → every compile reports "LaTeX not installed").
    pub dist: Option<Distribution>,
    /// `[engine.latex]` of the project.
    pub spec: LatexSpec,
    /// Install missing packages with `tlmgr` (Settings › LaTeX; managed TeX only).
    pub auto_install: bool,
    /// Report Overfull/Underfull boxes as info diagnostics.
    pub layout_warnings: bool,
    /// Idle time after the last edit before the full pass sequence runs.
    pub full_build_after: Duration,
    /// Kill a pass that runs longer than this.
    pub compile_timeout: Duration,
    /// `<components>` dir (package index, caches).
    pub components_dir: PathBuf,
    /// Installed `fonts-thesis` dirs, exported as `OSFONTDIR` for fontspec.
    pub font_dirs: Vec<PathBuf>,
    /// Missing-package behaviour (demo scenarios override `Auto`).
    pub install_mode: InstallMode,
}

impl LatexConfig {
    pub fn new(dist: Option<Distribution>, spec: LatexSpec, components_dir: PathBuf) -> Self {
        Self {
            dist,
            spec,
            auto_install: true,
            layout_warnings: false,
            full_build_after: Duration::from_secs(2),
            compile_timeout: Duration::from_secs(120),
            components_dir,
            font_dirs: Vec::new(),
            install_mode: InstallMode::Auto,
        }
    }
}

#[derive(Default)]
struct State {
    root: Option<PathBuf>,
    main: String,
    overlays: BTreeMap<String, String>,
    inputs: BTreeMap<String, String>,
    viewport: Vec<u32>,
    /// Last edit instant (draft vs full build).
    last_edit: Option<Instant>,
    /// Last compile without errors; pages survive a fatal error.
    compiled: Option<CompileResult>,
    /// Editor intelligence for the current buffers; dropped on every edit.
    index: Option<ProjectIndex>,
}

/// One project's LaTeX builds. Cheap to share behind an `Arc`.
pub struct LatexHost {
    config: LatexConfig,
    state: Mutex<State>,
    compiles: StdMutex<CompileQueue>,
    events: broadcast::Sender<HostEvent>,
    /// PID (= process group) of a running pass, if any.
    running: Arc<StdMutex<Option<ProcessTree>>>,
    /// Set by a newer edit; a build in flight returns `Ok(None)`.
    cancelled: Arc<AtomicBool>,
}

/// Compile coalescing: one compile in flight plus at most one waiting.
#[derive(Default)]
struct CompileQueue {
    in_flight: bool,
    waiting: Option<oneshot::Sender<Turn>>,
}

enum Turn {
    Go,
    Superseded,
}

fn not_installed() -> HostError {
    HostError::Engine("LaTeX is not installed. Open Settings › All projects › LaTeX to install TeX Live.".into())
}

impl LatexHost {
    pub fn new(config: LatexConfig) -> Self {
        let (events, _) = broadcast::channel(64);
        Self {
            config,
            state: Mutex::new(State { main: "main.tex".into(), ..Default::default() }),
            compiles: StdMutex::default(),
            events,
            running: Arc::new(StdMutex::new(None)),
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn config(&self) -> &LatexConfig {
        &self.config
    }

    /// TeX only runs while a compile is requested, so nothing can stay alive when
    /// idle. Kept for the same API surface as `EngineHost`.
    pub fn start_idle_monitor(self: &Arc<Self>) {}

    pub fn events(&self) -> broadcast::Receiver<HostEvent> {
        self.events.subscribe()
    }

    /// Coalesced compile (same contract as `EngineHost::compile`: `Ok(None)` when superseded).
    pub async fn compile(&self, rev: u64) -> Result<Option<CompileResult>, HostError> {
        if !self.acquire_turn().await {
            return Ok(None);
        }
        let _handover = Handover(self);
        let mode = self.mode().await;
        self.run_build(rev, mode, None).await
    }

    /// One pass with the helper files of the last build: new fonts and text at once,
    /// while page numbers and lists may lag behind until the next [`Self::compile`].
    pub async fn compile_draft(&self, rev: u64) -> Result<Option<CompileResult>, HostError> {
        if !self.acquire_turn().await {
            return Ok(None);
        }
        let _handover = Handover(self);
        self.run_build(rev, Mode::Draft, None).await
    }

    /// Wait for the single build slot (or become the waiting turn).
    async fn acquire_turn(&self) -> bool {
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
        match turn {
            None => true,
            Some(rx) => matches!(rx.await, Ok(Turn::Go)),
        }
    }

    /// Draft while typing, full after the idle pause.
    async fn mode(&self) -> Mode {
        let state = self.state.lock().await;
        match state.last_edit {
            Some(edit) if edit.elapsed() < self.config.full_build_after => Mode::Draft,
            _ => Mode::Full,
        }
    }

    /// "pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)".
    pub async fn version(&self) -> Option<String> {
        let dist = self.config.dist.as_ref()?;
        let program = dist.tool(self.config.spec.compiler.program());
        let mut cmd = tokio::process::Command::new(program);
        cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        process::clean_env(cmd.as_std_mut(), &[]);
        process::isolate(cmd.as_std_mut());
        cmd.env("PATH", process::search_path(&dist.bin_dir));
        let child = crate::spawn_command(cmd).ok()?;
        let out = tokio::time::timeout(Duration::from_secs(10), child.wait_with_output()).await.ok()?.ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines().next().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string)
    }

    /// PID of a running TeX pass, if any.
    pub async fn pid(&self) -> Option<u32> {
        self.running.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(ProcessTree::pid)
    }

    pub async fn overlay_text(&self, path: &str) -> Option<String> {
        self.state.lock().await.overlays.get(path).cloned()
    }

    pub async fn start(&self) -> Result<String, HostError> {
        let Some(dist) = self.config.dist.as_ref() else { return Err(not_installed()) };
        let program = dist.tool(self.config.spec.compiler.program());
        if !program.is_file() {
            return Err(HostError::Engine(format!(
                "{} is missing from {}. Reinstall LaTeX in Settings › All projects › LaTeX.",
                self.config.spec.compiler.program(),
                dist.bin_dir.display()
            )));
        }
        self.version().await.ok_or_else(|| HostError::Engine("LaTeX did not report its version.".into()))
    }

    /// Cancel any pass and clear cached state ("Restart compiler").
    pub async fn restart(&self) {
        self.cancel();
        let mut state = self.state.lock().await;
        state.compiled = None;
    }

    pub async fn is_sticky(&self) -> bool {
        false
    }

    /// Answer an engine-protocol request.
    pub async fn request(&self, request: Request) -> Result<Response, HostError> {
        match request {
            Request::Open(open) => {
                let mut state = self.state.lock().await;
                state.overlays.clear();
                state.inputs = open.inputs.clone();
                state.root = Some(open.root.clone());
                state.main = open.main.clone();
                state.viewport.clear();
                state.compiled = None;
                state.last_edit = None;
                state.index = None;
                Ok(Response::Ok)
            }
            Request::SetFile { path, content } => {
                if shadow::safe_relative(&path).is_none() {
                    return Ok(Response::Error { message: format!("unsafe path: {path}") });
                }
                self.cancel();
                let mut state = self.state.lock().await;
                match content {
                    Some(text) => state.overlays.insert(path, text),
                    None => state.overlays.remove(&path),
                };
                state.index = None;
                state.last_edit = Some(Instant::now());
                Ok(Response::Ok)
            }
            Request::Update { path, edits } => {
                self.cancel();
                let mut state = self.state.lock().await;
                let root = state.root.clone();
                let text = match state.overlays.get_mut(&path) {
                    Some(text) => text,
                    None => {
                        let Some(root) = root else {
                            return Ok(Response::Error { message: "no project open".into() });
                        };
                        let disk = match tw_core::fsutil::read_text(root.join(&path)) {
                            Ok(text) => text,
                            Err(e) => return Ok(Response::Error { message: format!("{path}: {e}") }),
                        };
                        state.overlays.entry(path.clone()).or_insert(disk)
                    }
                };
                let mut next = text.clone();
                if let Err(e) = apply_edits(&mut next, &edits) {
                    return Ok(Response::Error { message: format!("{path}: {e}") });
                }
                *text = next;
                state.index = None;
                state.last_edit = Some(Instant::now());
                Ok(Response::Ok)
            }
            Request::SetInputs { inputs } => {
                self.state.lock().await.inputs = inputs;
                Ok(Response::Ok)
            }
            Request::Viewport { pages } => {
                self.state.lock().await.viewport = pages;
                Ok(Response::Ok)
            }
            Request::Compile { rev } => match self.compile(rev).await? {
                Some(result) => Ok(Response::Compiled(result)),
                None => Ok(Response::Ok),
            },
            Request::ExportPdf(export) => self.export(export).await,
            Request::RenderPages { pages, format } => {
                Ok(view::render_pages(self.pdf().await.as_deref(), &pages, &format))
            }
            Request::RenderThumbnail { page, width_px } => {
                Ok(view::render_thumbnail(self.pdf().await.as_deref(), page, width_px))
            }
            Request::PageText { page } => Ok(view::page_text(self.pdf().await.as_deref(), page)),
            Request::JumpFromClick { page, x_pt, y_pt } => {
                Ok(view::jump_from_click(self.pdf().await.as_deref(), page, x_pt, y_pt))
            }
            Request::JumpFromCursor { path, offset } => {
                Ok(view::jump_from_cursor(self.pdf().await.as_deref(), &path, offset))
            }
            Request::DocumentInfo => Ok(view::document_info(self.pdf().await.as_deref())),
            Request::ListFonts => Ok(view::list_fonts(self.pdf().await.as_deref(), &self.config.font_dirs)),
            Request::Autocomplete { path, offset, explicit } => {
                let text = self.text(&path).await;
                let index = self.project_index().await;
                Ok(ide_bridge::autocomplete(&index, &path, &text, offset, explicit))
            }
            Request::Tooltip { path, offset } => {
                let text = self.text(&path).await;
                let index = self.project_index().await;
                Ok(ide_bridge::tooltip(&index, &path, &text, offset))
            }
            Request::Definition { path, offset } => {
                let text = self.text(&path).await;
                let index = self.project_index().await;
                Ok(ide_bridge::definition(&index, &path, &text, offset))
            }
            Request::FormatReferences(_) => Ok(Response::References(Vec::new())),
            Request::Shutdown => {
                self.cancel();
                Ok(Response::Ok)
            }
        }
    }

    pub async fn call(&self, request: Request) -> Result<Response, HostError> {
        match self.request(request).await? {
            Response::Error { message } => Err(HostError::Engine(message)),
            other => Ok(other),
        }
    }

    pub async fn shutdown(&self) {
        self.cancel();
    }

    /// Stop the current process group (a newer edit or shutdown).
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        let running = self.running.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(tree) = running {
            tree.kill();
        }
    }

    async fn pdf(&self) -> Option<PathBuf> {
        let state = self.state.lock().await;
        let root = state.root.as_ref()?;
        let stem = Path::new(&state.main).file_stem().and_then(|s| s.to_str()).unwrap_or("main");
        let build = root.join(".thesis").join("build");
        let pdf = build.join(format!("{stem}.pdf"));
        // A running pass truncates the output PDF. Serve the last good copy so a
        // preview request during the build never reads a half-written file.
        let running = self.running.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        if running {
            let good = build.join(format!("{stem}.good.pdf"));
            return good.is_file().then_some(good);
        }
        pdf.is_file().then_some(pdf)
    }

    async fn text(&self, path: &str) -> String {
        let state = self.state.lock().await;
        if let Some(text) = state.overlays.get(path) {
            return text.clone();
        }
        state.root.as_ref().and_then(|r| tw_core::fsutil::read_text(r.join(path)).ok()).unwrap_or_default()
    }

    /// Project index for completion/hover/definition; rebuilt after an edit.
    async fn project_index(&self) -> ProjectIndex {
        let mut state = self.state.lock().await;
        if let Some(index) = &state.index {
            return index.clone();
        }
        let Some(root) = state.root.clone() else { return ProjectIndex::default() };
        let index = crate::index::build(&root, &state.overlays, self.config.dist.as_ref());
        state.index = Some(index.clone());
        index
    }

    async fn export(&self, export: engine_host::protocol::ExportPdf) -> Result<Response, HostError> {
        let rev = 0;
        if !self.acquire_turn().await {
            return Err(HostError::Engine("A newer edit replaced the export build.".into()));
        }
        let (main, inputs) = {
            let state = self.state.lock().await;
            (state.main.clone(), export.inputs.clone().unwrap_or_default())
        };
        let main_text = self.text(&main).await;
        let export_entry = crate::export::entry(&main_text, &main, &inputs, export.standard);
        let _handover = Handover(self);
        let Some(result) = self.run_build(rev, Mode::Full, Some(export_entry)).await? else {
            return Err(HostError::Engine("A newer edit replaced the export build.".into()));
        };
        if !result.ok {
            return Ok(Response::Error { message: "The document has errors; fix them before exporting.".into() });
        }
        let Some(pdf) = self.pdf().await else {
            return Ok(Response::Error { message: "The build produced no PDF.".into() });
        };
        if let Some(parent) = export.out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| HostError::Engine(e.to_string()))?;
        }
        let body = match &export.pages {
            None => {
                std::fs::copy(&pdf, &export.out).map_err(|e| HostError::Engine(e.to_string()))?;
                (result.page_count, export.out.clone())
            }
            Some(ranges) => {
                let selected = selected_pages(ranges, result.page_count);
                if selected.is_empty() {
                    return Ok(Response::Error { message: "The page range selects no pages.".into() });
                }
                let count = selected.len() as u32;
                let out = export.out.clone();
                tokio::task::spawn_blocking(move || pdf::PdfEngine::global().extract_pages(&pdf, &out, &selected))
                    .await
                    .map_err(|e| HostError::Engine(e.to_string()))?
                    .map_err(|e| HostError::Engine(e.to_string()))?;
                (count, export.out.clone())
            }
        };
        Ok(Response::Exported { out: export.out, bytes: file_len(&body.1), pages: body.0 })
    }

    async fn run_build(&self, rev: u64, mode: Mode, entry: Option<String>) -> Result<Option<CompileResult>, HostError> {
        let Some(dist) = self.config.dist.clone() else { return Err(not_installed()) };
        let (root, main, overlays) = {
            let state = self.state.lock().await;
            let Some(root) = state.root.clone() else {
                return Err(HostError::Engine("No project is open.".into()));
            };
            (root, state.main.clone(), state.overlays.clone())
        };
        self.cancelled.store(false, Ordering::SeqCst);
        let runner = Runner::new(
            dist.clone(),
            root.clone(),
            main,
            self.config.spec,
            self.running.clone(),
            self.cancelled.clone(),
            self.config.compile_timeout,
            self.config.font_dirs.clone(),
        );
        let runner = Runner { entry, ..runner };
        build::prepare_shadow(&runner, &overlays).map_err(HostError::Engine)?;

        let started = std::time::Instant::now();
        let mut outcome = match runner.run(mode).await {
            Ok(outcome) => outcome,
            Err(e) => return Err(map_build_error(e)),
        };
        if outcome.cancelled || self.cancelled.load(Ordering::SeqCst) {
            return Ok(None);
        }

        // Missing `.sty`/`.cls`: install when allowed, then build again once.
        if let Some(file) = outcome.parsed.missing_files.first().cloned() {
            let package = dist::package_for_file(&dist, &file);
            let name = package.clone().unwrap_or_else(|| file.trim_end_matches(".sty").trim_end_matches(".cls").into());
            let can_install = self.config.auto_install && dist.kind != DistKind::System;
            if can_install {
                match self.config.install_mode {
                    InstallMode::Offline => {
                        package_needed(&mut outcome.parsed, &file, format!("Package {name} {OFFLINE}"));
                    }
                    InstallMode::Pending => {
                        // Demo 03M: show the install line and keep the last good build.
                        let spec = package.clone().unwrap_or_else(|| name.clone());
                        let _ = self.events.send(HostEvent::Engine(engine_protocol_event(&spec, 0, None, false)));
                        outcome.parsed.fatal = true;
                    }
                    InstallMode::Auto => {
                        if let Some(package) = package.clone() {
                            #[cfg(target_os = "linux")]
                            let missing_perl = dist::perl_path().is_none();
                            #[cfg(not(target_os = "linux"))]
                            let missing_perl = false;
                            if missing_perl {
                                package_needed(&mut outcome.parsed, &file, perl_needed(&name));
                            } else {
                                let _ = self
                                    .events
                                    .send(HostEvent::Engine(engine_protocol_event(&package, 0, None, false)));
                                let installed = build::install_package(
                                    &dist,
                                    &package,
                                    self.running.clone(),
                                    build::INSTALL_TIMEOUT,
                                )
                                .await;
                                let _ = self.events.send(HostEvent::Engine(engine_protocol_event(
                                    &package,
                                    1,
                                    Some(1),
                                    true,
                                )));
                                if installed.is_ok() {
                                    self.cancelled.store(false, Ordering::SeqCst);
                                    outcome = match runner.run(mode).await {
                                        Ok(outcome) => outcome,
                                        Err(e) => return Err(map_build_error(e)),
                                    };
                                    if outcome.cancelled || self.cancelled.load(Ordering::SeqCst) {
                                        return Ok(None);
                                    }
                                } else {
                                    package_needed(&mut outcome.parsed, &file, format!("Package {name} {OFFLINE}"));
                                }
                            }
                        } else {
                            package_needed(&mut outcome.parsed, &file, own_tex(&name));
                        }
                    }
                }
            } else if dist.is_distro() {
                package_needed(&mut outcome.parsed, &file, distro_tex(&name));
            } else {
                package_needed(&mut outcome.parsed, &file, own_tex(&name));
            }
        }
        // Missing biblatex style package: install when allowed, then build again once.
        else if let Some(style) = outcome.parsed.missing_styles.first().cloned() {
            let package = tw_core::citation::biblatex_package_for_style(&style);
            let name = package.clone().unwrap_or_else(|| format!("biblatex-{style}"));
            let can_install = self.config.auto_install && dist.kind != DistKind::System;
            let message = format!("Package biblatex Error: Style '{style}' not found.");
            if can_install {
                match self.config.install_mode {
                    InstallMode::Offline => {
                        style_needed(
                            &mut outcome.parsed,
                            &style,
                            format!("{message} Connect to the internet to install {name}."),
                        );
                    }
                    InstallMode::Pending => {
                        let spec = package.clone().unwrap_or_else(|| name.clone());
                        let _ = self.events.send(HostEvent::Engine(engine_protocol_event(&spec, 0, None, false)));
                        style_needed(&mut outcome.parsed, &style, message);
                        outcome.parsed.fatal = true;
                    }
                    InstallMode::Auto => {
                        if let Some(package) = package.clone() {
                            #[cfg(target_os = "linux")]
                            let missing_perl = dist::perl_path().is_none();
                            #[cfg(not(target_os = "linux"))]
                            let missing_perl = false;
                            if missing_perl {
                                style_needed(&mut outcome.parsed, &style, format!("{message} {}", dist::PERL_MISSING));
                            } else {
                                let _ = self
                                    .events
                                    .send(HostEvent::Engine(engine_protocol_event(&package, 0, None, false)));
                                let installed = build::install_package(
                                    &dist,
                                    &package,
                                    self.running.clone(),
                                    build::INSTALL_TIMEOUT,
                                )
                                .await;
                                let _ = self.events.send(HostEvent::Engine(engine_protocol_event(
                                    &package,
                                    1,
                                    Some(1),
                                    true,
                                )));
                                if installed.is_ok() {
                                    self.cancelled.store(false, Ordering::SeqCst);
                                    outcome = match runner.run(mode).await {
                                        Ok(outcome) => outcome,
                                        Err(e) => return Err(map_build_error(e)),
                                    };
                                    if outcome.cancelled || self.cancelled.load(Ordering::SeqCst) {
                                        return Ok(None);
                                    }
                                } else {
                                    style_needed(
                                        &mut outcome.parsed,
                                        &style,
                                        format!("{message} Connect to the internet to install {name}."),
                                    );
                                }
                            }
                        } else {
                            style_needed(&mut outcome.parsed, &style, message);
                        }
                    }
                }
            } else if dist.is_distro() {
                style_needed(&mut outcome.parsed, &style, format!("{message} {}", dist::distro_hint(&name)));
            } else {
                style_needed(
                    &mut outcome.parsed,
                    &style,
                    format!(
                        "{message} Install the package {name} in your own TeX installation (tlmgr install {name})."
                    ),
                );
            }
        }

        // Always keep the newest log for Settings › LaTeX › "Show build log".
        let _ = std::fs::write(root.join(".thesis").join("build").join("last.log"), &outcome.final_log);

        let ok = !outcome.parsed.fatal && outcome.pdf.is_some();
        let mut diagnostics: Vec<Diagnostic> = outcome
            .parsed
            .diagnostics
            .iter()
            .filter(|d| build::keep(d, self.config.layout_warnings))
            .map(|d| to_diagnostic(&root, &overlays, &runner.main, d))
            .collect();
        if !outcome.parsed.fatal && outcome.pdf.is_none() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "TeX finished but produced no PDF.".into(),
                hints: Vec::new(),
                span: None,
                trace: Vec::new(),
            });
        }

        let (pages, page_count) = if ok {
            let pdf = outcome.pdf.clone().expect("ok build has a PDF");
            let _ = std::fs::copy(&pdf, runner.good_pdf_path());
            let path = pdf.clone();
            let pages = tokio::task::spawn_blocking(move || build::page_meta(&path)).await.unwrap_or_default();
            (pages.clone(), pages.len() as u32)
        } else {
            // Keep showing the last successful build.
            let good = runner.good_pdf_path();
            if good.is_file() {
                let _ = std::fs::copy(&good, runner.pdf_path());
            }
            let previous = self.state.lock().await.compiled.clone();
            match previous {
                Some(previous) => (previous.pages.clone(), previous.page_count),
                None => {
                    // A session can open a project whose last good build predates
                    // this host (demo seed, app restart); keep its real pages.
                    let good = runner.good_pdf_path();
                    if good.is_file() {
                        let pages =
                            tokio::task::spawn_blocking(move || build::page_meta(&good)).await.unwrap_or_default();
                        (pages.clone(), pages.len() as u32)
                    } else {
                        (Vec::<PageMeta>::new(), 0)
                    }
                }
            }
        };

        let result = CompileResult {
            rev,
            ok,
            duration_ms: started.elapsed().as_millis().min(u32::MAX as u128) as u32,
            diagnostics,
            page_count,
            pages,
        };
        if ok {
            self.state.lock().await.compiled = Some(result.clone());
        }
        Ok(Some(result))
    }
}

const OFFLINE: &str = "is needed. Connect to the internet to install it.";

fn own_tex(name: &str) -> String {
    format!("Package {name} is needed. Install it in your own TeX installation (tlmgr install {name}).")
}

/// A Linux distribution's TeX Live has tlmgr disabled: say how its package manager gets the package.
fn distro_tex(name: &str) -> String {
    format!("Package {name} is needed. {}", dist::distro_hint(name))
}

/// Managed TeX Live cannot install packages without system Perl on Linux.
fn perl_needed(name: &str) -> String {
    format!("Missing TeX package {name}. {}", dist::PERL_MISSING)
}

/// A missing `.sty`/`.cls` stops TeX and leaves a cascade of follow-on errors
/// ("File not found", "Emergency stop", …). Replace them with one plain
/// diagnostic at the line that loads the file, so the editor shows one card.
fn package_needed(parsed: &mut log::ParsedLog, file: &str, message: String) {
    let at = parsed
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error && d.file.is_some() && d.message.contains(file))
        .or_else(|| parsed.diagnostics.iter().find(|d| d.severity == Severity::Error && d.file.is_some()))
        .map(|d| (d.file.clone(), d.line));
    let (at_file, at_line) = at.unwrap_or((None, None));
    parsed.diagnostics.retain(|d| d.severity != Severity::Error);
    parsed.diagnostics.insert(
        0,
        log::LogDiagnostic {
            severity: Severity::Error,
            file: at_file,
            line: at_line,
            message,
            detail: Vec::new(),
            layout: false,
        },
    );
    parsed.fatal = true;
}

/// Replace the duplicate biblatex-style errors with one located diagnostic.
fn style_needed(parsed: &mut log::ParsedLog, style: &str, message: String) {
    let needle = format!("Style '{style}' not found");
    let at = parsed
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error && d.file.is_some() && d.message.contains(&needle))
        .or_else(|| parsed.diagnostics.iter().find(|d| d.severity == Severity::Error && d.file.is_some()))
        .map(|d| (d.file.clone(), d.line));
    let (at_file, at_line) = at.unwrap_or((None, None));
    parsed.diagnostics.retain(|d| d.severity != Severity::Error);
    parsed.diagnostics.insert(
        0,
        log::LogDiagnostic {
            severity: Severity::Error,
            file: at_file,
            line: at_line,
            message,
            detail: Vec::new(),
            layout: false,
        },
    );
    parsed.fatal = true;
}

/// 1-based inclusive ranges → 0-based page indices (clamped, input order).
fn selected_pages(ranges: &[engine_host::PageRange], total: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for range in ranges {
        let start = range.start.max(1);
        let end = range.end.unwrap_or(total).min(total);
        if start > end {
            continue;
        }
        for page in start..=end {
            let index = page - 1;
            if !out.contains(&index) {
                out.push(index);
            }
        }
    }
    out
}

fn file_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn map_build_error(error: BuildError) -> HostError {
    match error {
        BuildError::Spawn(program) => {
            if Path::new(&program).is_file() {
                HostError::Engine(format!("Could not start TeX: {program}"))
            } else {
                HostError::Engine(format!("{program} is missing. Reinstall LaTeX in Settings › All projects › LaTeX."))
            }
        }
        BuildError::Timeout => HostError::Engine("TeX took too long and was stopped.".into()),
        BuildError::Cancelled => HostError::Engine("The build was replaced by a newer edit.".into()),
    }
}

fn engine_protocol_event(spec: &str, done: u64, total: Option<u64>, complete: bool) -> engine_host::EngineEvent {
    engine_host::EngineEvent::PackageProgress { spec: spec.to_string(), downloaded: done, total, done: complete }
}

/// Project-relative path for a file named by the TeX log (TeX often writes an
/// absolute path for `\include`d files or the shadow main; diagnostics and
/// overlays use project-relative paths).
fn project_relative(root: &Path, file: &str) -> String {
    crate::shadow::project_relative(file, root).unwrap_or_else(|| file.trim_start_matches("./").replace('\\', "/"))
}

fn project_text(root: &Path, overlays: &BTreeMap<String, String>, rel: &str) -> Option<String> {
    overlays.get(rel).cloned().or_else(|| tw_core::fsutil::read_text(root.join(rel)).ok())
}

/// Where `letters` first appear in `main` or a file it includes (in document
/// order), as `(relative path, text, from, to)`. Used when TeX named a file
/// that does not contain the letters (LuaLaTeX names no file at all).
fn find_letters_in_includes(
    root: &Path,
    overlays: &BTreeMap<String, String>,
    main: &str,
    letters: &str,
) -> Option<(String, String, usize, usize)> {
    let main_rel = project_relative(root, main);
    let main_text = project_text(root, overlays, &main_rel)?;
    let mut visited = std::collections::HashSet::from([main_rel.clone()]);
    find_letters_in_file(root, overlays, &main_rel, &main_text, letters, &mut visited, 0)
}

fn find_letters_in_file(
    root: &Path,
    overlays: &BTreeMap<String, String>,
    path: &str,
    text: &str,
    letters: &str,
    visited: &mut std::collections::HashSet<String>,
    depth: u32,
) -> Option<(String, String, usize, usize)> {
    if let Some((from, to)) = first_run(text, 0, letters) {
        return Some((path.to_string(), text.to_string(), from, to));
    }
    if depth >= 8 {
        return None;
    }
    for input in build::fmt::inputs(text) {
        for candidate in [input.clone(), format!("{input}.tex")] {
            let Some(rel) = crate::shadow::safe_relative(&candidate) else { continue };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !visited.insert(rel.clone()) {
                continue;
            }
            let Some(child) = project_text(root, overlays, &rel) else { continue };
            if let Some(hit) = find_letters_in_file(root, overlays, &rel, &child, letters, visited, depth + 1) {
                return Some(hit);
            }
        }
    }
    None
}

/// The first run of `letters` in `text` at or after byte `from`.
fn first_run(text: &str, from: usize, letters: &str) -> Option<(usize, usize)> {
    let rest = text.get(from..)?;
    let start = rest.find(|c| letters.contains(c))?;
    let len = rest[start..].find(|c| !letters.contains(c)).unwrap_or(rest.len() - start);
    Some((from + start, from + start + len))
}

fn to_diagnostic(root: &Path, overlays: &BTreeMap<String, String>, main: &str, d: &log::LogDiagnostic) -> Diagnostic {
    let mut span = None;
    if let Some(raw_file) = &d.file {
        let named = project_relative(root, raw_file);
        if let Some(text) = project_text(root, overlays, &named) {
            let (mut start, mut end) = build::line_span(&text, d.line.unwrap_or(0));
            let mut line = d.line.unwrap_or(0).max(1);
            let mut path = named.clone();
            // TeX names a line at best (LuaLaTeX not even that): find the letters.
            if let Some(letters) = log::missing_letters(&d.message) {
                if let Some((from, to)) = first_run(&text, start as usize, letters) {
                    line += text[start as usize..from].matches('\n').count() as u32;
                    (start, end) = (from as u32, to as u32);
                } else if let Some((hit, hit_text, from, to)) = find_letters_in_includes(root, overlays, main, letters)
                {
                    path = hit;
                    line = hit_text[..from].matches('\n').count() as u32 + 1;
                    (start, end) = (from as u32, to as u32);
                }
            }
            span = Some(SourceRange { path, package: None, start, end, line, col: 0 });
        }
    }
    Diagnostic { severity: d.severity, message: d.message.clone(), hints: d.detail.clone(), span, trace: Vec::new() }
}

/// Apply byte edits in order (each relative to the text after the previous one).
fn apply_edits(text: &mut String, edits: &[TextEdit]) -> Result<(), String> {
    for (i, e) in edits.iter().enumerate() {
        let (start, end) = (e.start as usize, e.end as usize);
        if start > end || end > text.len() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return Err(format!("edit {i} ({start}..{end}) is out of bounds or splits a character"));
        }
        text.replace_range(start..end, &e.text);
    }
    Ok(())
}

struct Handover<'a>(&'a LatexHost);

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

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::{BibTool, LatexCompiler};

    fn spec(compiler: LatexCompiler, bibliography: BibTool, shell_escape: bool) -> LatexSpec {
        LatexSpec { compiler, bibliography, shell_escape }
    }

    #[test]
    fn missing_letters_are_marked_where_they_stand() {
        let text = "\\section{Name}\nFirst.\nThis is 王小明 here.\n";
        let overlays = BTreeMap::from([("a.tex".to_string(), text.to_string())]);
        // pdfLaTeX names the line, LuaLaTeX names none.
        for line in [Some(3), None] {
            let d = log::LogDiagnostic {
                severity: engine_host::protocol::Severity::Warning,
                file: Some("a.tex".into()),
                line,
                message: "Missing letters: 3 letters (王小明)".into(),
                detail: Vec::new(),
                layout: false,
            };
            let span = to_diagnostic(Path::new("/nowhere"), &overlays, "a.tex", &d).span.unwrap();
            assert_eq!(&text[span.start as usize..span.end as usize], "王小明");
            assert_eq!(span.line, 3, "{line:?}");
        }
    }

    #[test]
    fn shadow_paths_map_back_to_project_files() {
        // A full path as the system writes it: `/project` is not one on Windows.
        let root = if cfg!(windows) { "C:/project" } else { "/project" };
        let text = "\\documentclass{article}\n\\begin{document}\nHello.\n\\end{document}\n";
        let overlays = BTreeMap::from([("main.tex".to_string(), text.to_string())]);
        let d = log::LogDiagnostic {
            severity: engine_host::protocol::Severity::Error,
            file: Some(format!("{root}/.thesis/build/src/main.tex")),
            line: Some(3),
            message: "Undefined control sequence".into(),
            detail: Vec::new(),
            layout: false,
        };
        let span = to_diagnostic(Path::new(root), &overlays, "main.tex", &d).span.expect("span");
        assert_eq!(span.path, "main.tex", "a shadow main maps to the project file");
    }

    #[test]
    fn missing_letters_search_included_files_when_they_are_not_in_the_named_file() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("chapters")).unwrap();
        std::fs::write(
            tmp.path().join("main.tex"),
            "\\documentclass{article}\n\\begin{document}\n\\include{chapters/one}\n\\end{document}\n",
        )
        .unwrap();
        let chapter = "\\section{One}\n\nThis is 王小明 here.\n";
        std::fs::write(tmp.path().join("chapters/one.tex"), chapter).unwrap();
        let overlays = BTreeMap::new();
        let d = log::LogDiagnostic {
            severity: engine_host::protocol::Severity::Warning,
            file: Some("main.tex".into()),
            line: None,
            message: "Missing letters: 3 letters (王小明)".into(),
            detail: Vec::new(),
            layout: false,
        };
        let span = to_diagnostic(tmp.path(), &overlays, "main.tex", &d).span.expect("span in the included chapter");
        assert_eq!(span.path, "chapters/one.tex");
        assert_eq!(span.line, 3);
        assert_eq!(&chapter[span.start as usize..span.end as usize], "王小明");
    }

    #[cfg(unix)]
    fn fake_tex_bin(root: &Path) -> PathBuf {
        let arch = if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") {
            "aarch64-linux"
        } else if cfg!(target_os = "linux") {
            "x86_64-linux"
        } else {
            "universal-darwin"
        };
        root.join("tex/bin").join(arch)
    }

    #[test]
    fn linux_distro_hint_names_package_apt_and_dnf() {
        let msg = distro_tex("algorithm2e");
        assert!(msg.contains("texlive-science"), "{msg}");
        assert!(msg.contains("apt install texlive-science"), "{msg}");
        assert!(msg.contains("dnf install texlive-algorithm2e"), "{msg}");
        assert!(perl_needed("siunitx").contains("perl"), "{}", perl_needed("siunitx"));
        assert!(perl_needed("siunitx").contains("apt install perl"));
        assert!(perl_needed("siunitx").contains("dnf install perl"));
    }

    #[test]
    fn edits_apply_in_order() {
        let mut text = "héllo world".to_string();
        apply_edits(
            &mut text,
            &[TextEdit { start: 0, end: 0, text: "Oh, ".into() }, TextEdit { start: 4, end: 10, text: "hi".into() }],
        )
        .unwrap();
        assert_eq!(text, "Oh, hi world");
    }

    #[test]
    fn edits_reject_splitting_a_character() {
        let mut text = "é".to_string();
        assert!(apply_edits(&mut text, &[TextEdit { start: 1, end: 1, text: "x".into() }]).is_err());
        assert_eq!(text, "é");
    }

    #[tokio::test]
    async fn export_wrapper_makes_preset_inputs_reach_the_document() {
        let Some(dist) = crate::dist::find(std::path::Path::new("/nonexistent-components"), "tex-2026") else {
            eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex)");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::write(
            root.join("main.tex"),
            "\\documentclass{article}\n\\begin{document}mode=\\twmode\\ link=\\twlinkcolor\\end{document}\n",
        )
        .unwrap();
        let host = LatexHost::new(LatexConfig::new(
            Some(dist),
            spec(LatexCompiler::Pdflatex, BibTool::None, false),
            "/c".into(),
        ));
        host.request(Request::Open(engine_host::OpenProject {
            root: root.to_path_buf(),
            main: "main.tex".into(),
            ..Default::default()
        }))
        .await
        .unwrap();
        let out = root.join("export.pdf");
        let inputs = BTreeMap::from([
            ("tw-mode".to_string(), "review".to_string()),
            ("tw-link-color".to_string(), "black".to_string()),
        ]);
        let response = host
            .call(Request::ExportPdf(engine_host::ExportPdf {
                out: out.clone(),
                standard: None,
                pages: None,
                inputs: Some(inputs),
                ident: None,
            }))
            .await;
        if let Err(e) = &response {
            let log = std::fs::read_to_string(root.join(".thesis/build/main.log")).unwrap_or_default();
            panic!("{e}\n{log}");
        }
        let response = response.unwrap();
        assert!(matches!(response, Response::Exported { .. }), "{response:?}");
        let layer = pdf::PdfEngine::global().text_layer(&out, 0).unwrap();
        let text: String =
            layer.lines.iter().flat_map(|l| l.words.iter().map(|w| w.text.as_str())).collect::<Vec<_>>().join(" ");
        assert!(text.contains("mode=review") && text.contains("link=black"), "{text}");
    }

    #[tokio::test]
    async fn export_wrapper_writes_pdfa_metadata_for_pdf_and_luatex() {
        let Some(dist) = crate::dist::find(std::path::Path::new("/nonexistent-components"), "tex-2026") else {
            eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex/lualatex)");
            return;
        };
        for compiler in [LatexCompiler::Pdflatex, LatexCompiler::Lualatex] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            std::fs::write(
                root.join("main.tex"),
                "\\documentclass{article}\n\\begin{document}Archival.\\end{document}\n",
            )
            .unwrap();
            let host =
                LatexHost::new(LatexConfig::new(Some(dist.clone()), spec(compiler, BibTool::None, false), "/c".into()));
            host.request(Request::Open(engine_host::OpenProject {
                root: root.to_path_buf(),
                main: "main.tex".into(),
                ..Default::default()
            }))
            .await
            .unwrap();
            let out = root.join("export.pdf");
            let response = host
                .call(Request::ExportPdf(engine_host::ExportPdf {
                    out: out.clone(),
                    standard: Some(engine_host::PdfStandard::A2b),
                    pages: None,
                    inputs: None,
                    ident: None,
                }))
                .await
                .unwrap_or_else(|e| panic!("{compiler:?}: {e}"));
            assert!(matches!(response, Response::Exported { .. }), "{compiler:?}: {response:?}");
            let bytes = std::fs::read(&out).unwrap();
            assert!(bytes.starts_with(b"%PDF-"));
            assert!(String::from_utf8_lossy(&bytes).contains("pdfaid:part"), "{compiler:?} is not PDF/A");
        }
    }

    #[tokio::test]
    async fn no_distribution_reports_install_needed() {
        let host =
            LatexHost::new(LatexConfig::new(None, spec(LatexCompiler::Pdflatex, BibTool::Biber, false), "/c".into()));
        let err = host.compile(1).await.unwrap_err();
        assert!(err.to_string().contains("LaTeX is not installed"), "{err}");
    }

    #[tokio::test]
    async fn ide_index_completes_refs_cites_and_assets() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        std::fs::create_dir_all(root.join("figures")).unwrap();
        std::fs::write(root.join("main.tex"), "\\documentclass{article}\n").unwrap();
        std::fs::write(root.join("chapters/intro.tex"), "\\section{Intro}\\label{ch:intro}\n").unwrap();
        std::fs::write(
            root.join("refs.bib"),
            "@article{abernathy2020selecting,\n  author = {Abernathy, Dario},\n  title = {RAG},\n  year = {2020}\n}\n",
        )
        .unwrap();
        std::fs::write(root.join("figures/plot.png"), b"png").unwrap();
        let host =
            LatexHost::new(LatexConfig::new(None, spec(LatexCompiler::Pdflatex, BibTool::Biber, false), "/c".into()));
        host.request(Request::Open(engine_host::OpenProject {
            root: root.to_path_buf(),
            main: "main.tex".into(),
            ..Default::default()
        }))
        .await
        .unwrap();

        let labels = |response: Response| match response {
            Response::Completions(Some(c)) => c.items.into_iter().map(|i| i.label).collect::<Vec<_>>(),
            other => panic!("expected completions, got {other:?}"),
        };
        async fn set_main(host: &LatexHost, text: &str) {
            host.request(Request::SetFile { path: "main.tex".into(), content: Some(text.into()) }).await.unwrap();
        }
        let text = "\\ref{ch:";
        set_main(&host, text).await;
        let got = labels(
            host.request(Request::Autocomplete { path: "main.tex".into(), offset: text.len() as u32, explicit: true })
                .await
                .unwrap(),
        );
        assert!(got.iter().any(|l| l == "ch:intro"), "{got:?}");

        let text = "\\autocite{aber";
        set_main(&host, text).await;
        let got = labels(
            host.request(Request::Autocomplete { path: "main.tex".into(), offset: text.len() as u32, explicit: true })
                .await
                .unwrap(),
        );
        assert!(got.iter().any(|l| l == "abernathy2020selecting"), "{got:?}");

        let text = "\\includegraphics{figures/pl";
        set_main(&host, text).await;
        let got = labels(
            host.request(Request::Autocomplete { path: "main.tex".into(), offset: text.len() as u32, explicit: true })
                .await
                .unwrap(),
        );
        assert!(got.iter().any(|l| l == "plot.png"), "{got:?}");

        // A new unsaved chapter refreshes the cached index.
        host.request(Request::SetFile {
            path: "chapters/fresh.tex".into(),
            content: Some("\\section{Fresh}\\label{sec:fresh}\n".into()),
        })
        .await
        .unwrap();
        let text = "\\ref{sec:fr";
        set_main(&host, text).await;
        let got = labels(
            host.request(Request::Autocomplete { path: "main.tex".into(), offset: text.len() as u32, explicit: true })
                .await
                .unwrap(),
        );
        assert!(got.iter().any(|l| l == "sec:fresh"), "{got:?}");
    }

    #[cfg(unix)] // The stand-in for TeX is a shell script.
    #[tokio::test]
    async fn offline_install_reports_the_plain_diagnostic() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        std::fs::write(root.join("main.tex"), "\\documentclass{article}\n\\usepackage{algorithm2e}\n").unwrap();
        let bin = fake_tex_bin(&root);
        std::fs::create_dir_all(&bin).unwrap();
        let script = bin.join("pdflatex");
        std::fs::write(
            &script,
            "#!/bin/sh\nmkdir -p .thesis/build\ncat > .thesis/build/main.log <<'EOF'\n\
This is pdfTeX, Version 3.141592653-2.6-1.40.29 (TeX Live 2026)\n\
**main.tex\n\
! LaTeX Error: File `algorithm2e.sty' not found.\n\
\n\
Type X to quit or <RETURN> to proceed,\n\
or enter new name. (Default extension: sty)\n\
\n\
Enter file name: \n\
./main.tex:3: Emergency stop.\n\
EOF\nexit 1\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(root.join("tex/tlpdb-files.json"), r#"{"files":{"algorithm2e.sty":"algorithm2e"}}"#).unwrap();
        let dist = Distribution { kind: DistKind::Env, bin_dir: bin.clone(), label: "fake".into() };
        let mut config = LatexConfig::new(Some(dist), spec(LatexCompiler::Pdflatex, BibTool::None, false), "/c".into());
        config.install_mode = InstallMode::Offline;
        let host = LatexHost::new(config);
        host.request(Request::Open(engine_host::OpenProject {
            root: root.clone(),
            main: "main.tex".into(),
            ..Default::default()
        }))
        .await
        .unwrap();
        let result = host.compile(1).await.unwrap().expect("compile result");
        assert!(!result.ok);
        let errors: Vec<_> = result.diagnostics.iter().filter(|d| d.severity == Severity::Error).collect();
        assert_eq!(errors.len(), 1, "{:?}", result.diagnostics);
        assert_eq!(errors[0].message, "Package algorithm2e is needed. Connect to the internet to install it.");
        assert!(errors[0].span.is_some(), "card needs a line: {:?}", errors[0]);
    }

    #[test]
    fn page_ranges_map_to_clamped_unique_pages() {
        use engine_host::PageRange;
        let got = selected_pages(&[PageRange { start: 1, end: Some(2) }, PageRange { start: 2, end: None }], 4);
        assert_eq!(got, [0, 1, 2, 3]);
        let got = selected_pages(&[PageRange { start: 9, end: Some(12) }], 4);
        assert!(got.is_empty());
    }

    #[tokio::test]
    async fn preview_reads_the_last_good_pdf_while_a_pass_is_running() {
        let tmp = tempfile::tempdir().unwrap();
        let build = tmp.path().join(".thesis/build");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::write(build.join("main.pdf"), b"partial").unwrap();
        std::fs::write(build.join("main.good.pdf"), b"good").unwrap();
        let host =
            LatexHost::new(LatexConfig::new(None, spec(LatexCompiler::Pdflatex, BibTool::Biber, false), "/c".into()));
        {
            let mut state = host.state.lock().await;
            state.root = Some(tmp.path().to_path_buf());
            state.main = "main.tex".into();
        }
        *host.running.lock().unwrap() = Some(ProcessTree::adopt(12345));
        assert_eq!(host.pdf().await.unwrap().file_name().unwrap(), "main.good.pdf");
        *host.running.lock().unwrap() = None;
        assert_eq!(host.pdf().await.unwrap().file_name().unwrap(), "main.pdf");
    }

    #[cfg(unix)] // The stand-in for TeX is a shell script.
    #[tokio::test]
    async fn export_waits_for_the_running_compile() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        std::fs::write(root.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n")
            .unwrap();
        let bin = fake_tex_bin(&root);
        std::fs::create_dir_all(&bin).unwrap();
        let script = bin.join("pdflatex");
        std::fs::write(
            &script,
            "#!/bin/sh\n\
if ! mkdir .thesis/build/.lock 2>/dev/null; then echo overlap >> .concurrent; fi\n\
sleep 0.25\n\
rmdir .thesis/build/.lock 2>/dev/null\n\
printf '%%PDF-1.4\\n' > .thesis/build/main.pdf\n\
printf 'This is pdfTeX, Version 3.141592653-2.6-1.40.29 (TeX Live 2026)\\n' > .thesis/build/main.log\n\
exit 0\n",
        )
        .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let dist = Distribution { kind: DistKind::Env, bin_dir: bin, label: "fake".into() };
        let host = LatexHost::new(LatexConfig::new(
            Some(dist),
            spec(LatexCompiler::Pdflatex, BibTool::None, false),
            "/c".into(),
        ));
        host.request(Request::Open(engine_host::OpenProject {
            root: root.clone(),
            main: "main.tex".into(),
            ..Default::default()
        }))
        .await
        .unwrap();

        let host = Arc::new(host);
        let compile = tokio::spawn({
            let h = host.clone();
            async move { h.compile(1).await }
        });
        tokio::time::sleep(Duration::from_millis(80)).await;
        let export = engine_host::protocol::ExportPdf {
            out: root.join("out.pdf"),
            standard: None,
            pages: None,
            inputs: None,
            ident: None,
        };
        let response = host.export(export).await.unwrap();
        assert!(matches!(response, Response::Exported { .. }), "{response:?}");
        let _ = compile.await.unwrap();
        assert!(!root.join(".concurrent").exists(), "export ran beside the compile in one build dir");
    }

    #[tokio::test]
    async fn unsafe_overlay_path_is_rejected() {
        let host =
            LatexHost::new(LatexConfig::new(None, spec(LatexCompiler::Pdflatex, BibTool::Biber, false), "/c".into()));
        let response =
            host.request(Request::SetFile { path: "../evil.tex".into(), content: Some("x".into()) }).await.unwrap();
        assert!(matches!(response, Response::Error { .. }));
        assert!(host.overlay_text("../evil.tex").await.is_none());
    }
}
