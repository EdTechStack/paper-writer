//! Pass orchestration: draft pass → bibliography tool → reruns → index/glossaries (Issue 6 §3.2).
//!
//! TeX is run directly (no latexmk): `-interaction=nonstopmode
//! -file-line-error -synctex=1`, output in `.thesis/build/`, a minimal
//! environment, and its own process group so a newer edit can kill the whole
//! pass (TeX helpers included) without leaving a process behind.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use engine_host::PageMeta;
use sha2::{Digest, Sha256};
use tw_core::process::{self, ProcessTree};
use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

use crate::dist::Distribution;
use crate::log::{self, ParsedLog};
use crate::shadow;

pub(crate) mod fmt;

/// Extra passes after the first one (`Rerun to get cross-references right`).
pub const MAX_RERUNS: u32 = 5;
/// `tlmgr install` may download; generous but bounded.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// While typing: one pass with the previous `.aux`, no bibliography.
    Draft,
    /// After the idle pause and before export: bibliography, reruns, index.
    Full,
}

#[derive(Debug)]
pub enum BuildError {
    /// TeX (or a helper) could not start; the string is the program path.
    Spawn(String),
    Timeout,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct Pass {
    pub program: String,
    pub ok: bool,
    pub cancelled: bool,
    pub timed_out: bool,
    pub log: String,
    /// TeX's terminal output (errors before the log file opens, e.g. a bad `-fmt`).
    pub output: String,
}

#[derive(Debug)]
pub struct Outcome {
    pub parsed: ParsedLog,
    pub final_log: String,
    /// Number of TeX passes (helpers excluded).
    pub passes: u32,
    pub cancelled: bool,
    pub pdf: Option<PathBuf>,
}

/// Everything one project's passes need. Cheap to rebuild per compile.
pub struct Runner {
    pub dist: Distribution,
    pub root: PathBuf,
    pub main: String,
    pub spec: LatexSpec,
    pub output_dir: PathBuf,
    pub shadow_dir: PathBuf,
    pub timeout: Duration,
    /// Installed `fonts-thesis` dirs, exposed to fontspec via `OSFONTDIR`.
    pub font_dirs: Vec<PathBuf>,
    /// The current pass; `None` between passes.
    pub running: Arc<StdMutex<Option<ProcessTree>>>,
    /// Set by a newer edit; checked between passes.
    pub cancelled: Arc<AtomicBool>,
    /// Issue 6b: TeX source compiled instead of the main file (export wrapper:
    /// `\def\twmode{final}…\input{main}`, PDF/A `\DocumentMetadata`). Written to
    /// `<output_dir>/<stem>.entry.tex` and run with `-jobname=<stem>`, so outputs keep their names.
    pub entry: Option<String>,
}

impl Runner {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        dist: Distribution,
        root: PathBuf,
        main: String,
        spec: LatexSpec,
        running: Arc<StdMutex<Option<ProcessTree>>>,
        cancelled: Arc<AtomicBool>,
        timeout: Duration,
        font_dirs: Vec<PathBuf>,
    ) -> Self {
        let output_dir = root.join(".thesis").join("build");
        let shadow_dir = output_dir.join("src");
        Self { dist, root, main, spec, output_dir, shadow_dir, timeout, font_dirs, running, cancelled, entry: None }
    }

    pub fn log_path(&self) -> PathBuf {
        self.output_dir.join(format!("{}.log", self.stem()))
    }

    pub fn pdf_path(&self) -> PathBuf {
        self.output_dir.join(format!("{}.pdf", self.stem()))
    }

    /// Copy of the last PDF that compiled without errors.
    pub fn good_pdf_path(&self) -> PathBuf {
        self.output_dir.join(format!("{}.good.pdf", self.stem()))
    }

    fn stem(&self) -> &str {
        Path::new(&self.main).file_stem().and_then(|s| s.to_str()).unwrap_or("main")
    }

    /// Run the whole sequence for `mode`.
    pub async fn run(&self, mode: Mode) -> Result<Outcome, BuildError> {
        std::fs::create_dir_all(&self.output_dir)
            .map_err(|e| BuildError::Spawn(format!("{}: {e}", self.output_dir.display())))?;
        let main_text = self.main_text();
        shadow::prepare_output_dirs(&self.output_dir, &main_text).map_err(BuildError::Spawn)?;

        let mut passes = 0;
        // Draft passes reuse the dumped preamble format; full passes run normally.
        let fmt = if mode == Mode::Draft { self.fast_preview_format().await? } else { None };
        let mut first = self.tex_pass(fmt.as_deref()).await?;
        passes += 1;
        if let Some(path) = fmt.as_deref()
            && !first.cancelled
            && !first.ok
            && fmt::is_format_error(&first.output)
        {
            // An unusable format (other TeX build, corrupt file): drop it and run normally.
            let _ = std::fs::remove_file(path);
            first = self.tex_pass(None).await?;
            passes += 1;
        }
        if first.cancelled {
            return Ok(self.outcome(first.log, passes, true));
        }
        let parsed_first = log::parse(&first.log);
        if mode == Mode::Draft || parsed_first.fatal {
            return Ok(self.outcome(first.log, passes, false));
        }

        let helper_ran = self.run_helpers().await;
        if !helper_ran && !parsed_first.rerun {
            return Ok(self.outcome(first.log, passes, false));
        }

        // A pass that saw the files as they were before the helpers write their output.
        let before = snapshot(&self.output_dir, self.stem());
        let mut last = self.tex_pass(None).await?;
        passes += 1;
        let mut parsed = log::parse(&last.log);
        let mut reruns = 0;
        let mut prev = before;
        while !last.cancelled && !parsed.fatal {
            let now = snapshot(&self.output_dir, self.stem());
            if reruns >= MAX_RERUNS || (now == prev && !parsed.rerun) {
                break;
            }
            prev = now;
            reruns += 1;
            last = self.tex_pass(None).await?;
            passes += 1;
            parsed = log::parse(&last.log);
        }
        let cancelled = last.cancelled;
        let mut out = self.outcome(last.log, passes, cancelled);
        out.parsed = parsed;
        Ok(out)
    }

    fn main_text(&self) -> String {
        let overlay = self.shadow_dir.join(&self.main);
        std::fs::read_to_string(&overlay)
            .or_else(|_| std::fs::read_to_string(self.root.join(&self.main)))
            .unwrap_or_default()
    }

    fn outcome(&self, log: String, passes: u32, cancelled: bool) -> Outcome {
        let parsed = log::parse(&log);
        let pdf = self.pdf_path();
        Outcome { parsed, final_log: log, passes, cancelled, pdf: pdf.is_file().then_some(pdf) }
    }

    /// The TeX source for a normal pass: shadow main when it exists, else the file on disk.
    fn main_file(&self) -> PathBuf {
        let shadow = self.shadow_dir.join(&self.main);
        if shadow.is_file() { shadow } else { self.root.join(&self.main) }
    }

    /// `file` for TeX's command line, relative to the project folder (the passes run there).
    /// TeX reads this argument as source text, so a `~`, `%` or `#` in the name of a folder
    /// above the project would break it (`C:\Users\RUNNER~1\…`).
    fn source_arg(&self, file: &Path) -> String {
        match file.strip_prefix(&self.root) {
            Ok(relative) => format!("./{}", tex_path(relative)),
            Err(_) => tex_path(file),
        }
    }

    /// Append the text of `\input`/`\include` files pulled into the preamble, so
    /// editing a settings file (our LaTeX thesis uses `\input{settings.tex}`)
    /// rebuilds the format instead of keeping stale definitions.
    fn append_preamble_inputs(
        &self,
        text: &str,
        out: &mut String,
        seen: &mut std::collections::HashSet<String>,
        depth: u32,
    ) {
        if depth >= 8 {
            return;
        }
        for input in fmt::inputs(text) {
            let Some(rel) = shadow::safe_relative(&input) else { continue };
            let mut resolved = None;
            for candidate in [rel.clone(), rel.with_extension("tex")] {
                let key = candidate.to_string_lossy().to_string();
                if !seen.insert(key.clone()) {
                    continue;
                }
                let read = std::fs::read_to_string(self.shadow_dir.join(&candidate))
                    .or_else(|_| std::fs::read_to_string(self.root.join(&candidate)));
                if let Ok(body) = read {
                    out.push_str("\n%% preamble input: ");
                    out.push_str(&key);
                    out.push('\n');
                    out.push_str(&body);
                    resolved = Some(body);
                    break;
                }
            }
            if let Some(body) = resolved {
                self.append_preamble_inputs(&body, out, seen, depth + 1);
            }
        }
    }

    /// Everything a dumped format depends on: the preamble, the files it pulls in, the
    /// project's own classes/styles, and the TeX binary that dumps it. `None` = no preamble.
    fn format_source(&self) -> Option<String> {
        let text = self.main_text();
        let preamble = fmt::preamble(&text)?;
        let mut source = preamble.to_string();
        self.append_preamble_inputs(preamble, &mut source, &mut std::collections::HashSet::new(), 0);
        for rel in fmt::local_class_files(&self.root) {
            let body = std::fs::read_to_string(self.shadow_dir.join(&rel))
                .or_else(|_| std::fs::read_to_string(self.root.join(&rel)))
                .unwrap_or_default();
            source.push_str(&format!("\n%% local class/style: {}\n{body}", rel.display()));
        }
        // A format only loads in the TeX build that dumped it (switching to an own
        // installation or a TeX Live update must dump again).
        let program = self.dist.tool(self.spec.compiler.program());
        let stamp = std::fs::metadata(&program)
            .ok()
            .map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())));
        source.push_str(&format!("\n%% tex: {} {stamp:?}\n", program.display()));
        Some(source)
    }

    /// Format to compile a draft pass with, dumping it once when needed. `None`
    /// means a normal run (LuaLaTeX, a broken or missing preamble, or a format
    /// whose dump already failed).
    async fn fast_preview_format(&self) -> Result<Option<PathBuf>, BuildError> {
        if self.entry.is_some() || !fmt::supports(self.spec.compiler) {
            return Ok(None);
        }
        let Some(source) = self.format_source() else { return Ok(None) };
        let hash = fmt::hash(self.spec.compiler, &source);
        let path = fmt::format_path(&self.output_dir, &hash);
        if path.is_file() {
            return Ok(Some(path));
        }
        if fmt::failed_path(&self.output_dir, &hash).is_file() {
            return Ok(None);
        }
        let dir = path.parent().expect("format path has a parent");
        std::fs::create_dir_all(dir).map_err(|e| BuildError::Spawn(format!("{}: {e}", dir.display())))?;
        let run = match self.dump_format(&hash, dir).await {
            Ok(run) => run,
            // A dump that timed out is a fast-preview failure, not a build failure.
            Err(BuildError::Timeout) => {
                let _ = std::fs::write(fmt::failed_path(&self.output_dir, &hash), b"dump timed out\n");
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if run.cancelled {
            return Ok(None);
        }
        if run.ok && path.is_file() {
            // One live format per project: older preambles' dumps (several MB each) go.
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if !entry.file_name().to_string_lossy().starts_with(hash.as_str()) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            Ok(Some(path))
        } else {
            // Remember the failure for this preamble so typing never retries it.
            let _ = std::fs::write(fmt::failed_path(&self.output_dir, &hash), b"dump failed\n");
            Ok(None)
        }
    }

    /// Dump the main file's preamble into `fmt/<hash>.fmt` with `mylatexformat`.
    async fn dump_format(&self, hash: &str, dir: &Path) -> Result<RunResult, BuildError> {
        let program = self.dist.tool(self.spec.compiler.program());
        let base = match self.spec.compiler {
            tw_core::project::LatexCompiler::Xelatex => "&xelatex",
            _ => "&pdflatex",
        };
        let args: Vec<String> = vec![
            "-ini".into(),
            "-interaction=nonstopmode".into(),
            "-halt-on-error".into(),
            format!("-jobname={hash}"),
            format!("-output-directory={}", tex_path(dir)),
            base.into(),
            "mylatexformat.ltx".into(),
            self.source_arg(&self.main_file()),
        ];
        self.run_program(&program, &args, &self.root, self.timeout).await
    }

    /// One `pdflatex`/`lualatex`/`xelatex` pass.
    async fn tex_pass(&self, fmt: Option<&Path>) -> Result<Pass, BuildError> {
        let program = self.dist.tool(self.spec.compiler.program());
        let mut args: Vec<String> = vec![
            "-interaction=nonstopmode".into(),
            "-file-line-error".into(),
            "-synctex=1".into(),
            format!("-output-directory={}", tex_path(&self.output_dir)),
        ];
        args.push(if self.spec.shell_escape { "-shell-escape".into() } else { "-no-shell-escape".into() });
        if let Some(fmt) = fmt {
            args.push(format!("-fmt={}", tex_path(fmt)));
        }
        // The shadow main wins over the file on disk (unsaved editor buffer).
        let main = if let Some(entry) = &self.entry {
            let path = self.output_dir.join(format!("{}.entry.tex", self.stem()));
            std::fs::write(&path, entry).map_err(|e| BuildError::Spawn(format!("{}: {e}", path.display())))?;
            args.push(format!("-jobname={}", self.stem()));
            path
        } else {
            self.main_file()
        };
        args.push(self.source_arg(&main));
        let run = self.run_program(&program, &args, &self.root, self.timeout).await?;
        let log = std::fs::read_to_string(self.log_path()).unwrap_or_default();
        Ok(Pass {
            program: program.display().to_string(),
            ok: run.ok,
            cancelled: run.cancelled,
            timed_out: run.timed_out,
            log,
            output: run.output,
        })
    }

    /// Bibliography and index tools, when their inputs exist. Returns whether one ran.
    async fn run_helpers(&self) -> bool {
        let stem = self.stem().to_string();
        let aux = std::fs::read_to_string(self.output_dir.join(format!("{stem}.aux"))).unwrap_or_default();
        let bcf = self.output_dir.join(format!("{stem}.bcf"));
        let bib_program = match self.spec.bibliography {
            BibTool::Biber if bcf.exists() => Some("biber"),
            // No citations → no .bbl: an empty thebibliography errors in IEEEtran.
            BibTool::Bibtex if aux.contains("\\bibdata") && cites_something(&self.output_dir, &aux) => Some("bibtex"),
            _ => None,
        };
        let mut ran = false;
        if let Some(tool) = bib_program {
            // Biber unpacks itself into the temp folder on its first run. Two at once collide there
            // on Windows, where a file in use cannot be replaced, and one ends without a result.
            let _one = BIBER.lock().await;
            self.run_helper(tool, stem.clone()).await;
            ran = true;
        }
        if matches!(self.spec.bibliography, BibTool::Bibtex)
            && aux.contains("\\bibdata")
            && !cites_something(&self.output_dir, &aux)
        {
            let bbl = self.output_dir.join(format!("{stem}.bbl"));
            if std::fs::remove_file(&bbl).is_ok() {
                // The old bibliography would still print in the next pass; run it once more.
                ran = true;
            }
        }
        let makeindex = self.output_dir.join(format!("{stem}.idx"));
        if makeindex.exists() {
            self.run_helper("makeindex", format!("{stem}.idx")).await;
            ran = true;
        }
        let glossary = self.output_dir.join(format!("{stem}.glo"));
        if glossary.exists() {
            self.run_helper("makeglossaries", stem).await;
            ran = true;
        }
        ran
    }

    /// The next TeX pass reports what is missing; the reason is only in the tool's own output.
    async fn run_helper(&self, tool: &str, arg: String) {
        match self.run_program(&self.dist.tool(tool), &[arg], &self.output_dir, self.timeout).await {
            Ok(r) if !r.ok && !r.cancelled => tracing::warn!(tool, output = %r.output, "TeX helper failed"),
            Err(e) => tracing::warn!(tool, error = ?e, "TeX helper did not run"),
            Ok(_) => {}
        }
    }

    async fn run_program(
        &self,
        program: &Path,
        args: &[String],
        cwd: &Path,
        timeout: Duration,
    ) -> Result<RunResult, BuildError> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Ok(RunResult { ok: false, cancelled: true, timed_out: false, output: String::new() });
        }
        if !program.is_file() {
            return Err(BuildError::Spawn(program.display().to_string()));
        }
        let text_path = self.dist.bin_dir.parent().map(|r| r.join("texmf-home")).unwrap_or_default();
        let mut cmd = tokio::process::Command::new(program);
        cmd.args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        process::clean_env(cmd.as_std_mut(), &[]);
        process::isolate(cmd.as_std_mut());
        cmd.env("PATH", process::search_path(&self.dist.bin_dir));
        let (shadow, root) = (tex_path(&self.shadow_dir), tex_path(&self.root));
        cmd.env("TEXINPUTS", format!("{shadow}//{LIST}{root}//{LIST}"));
        // biber/bibtex resolve `\addbibresource{refs.bib}` from their cwd (the build dir).
        cmd.env("BIBINPUTS", format!("{root}{LIST}"));
        cmd.env("BSTINPUTS", format!("{root}{LIST}"));
        cmd.env("TEXMFHOME", text_path);
        if !self.font_dirs.is_empty() {
            let dirs =
                std::env::join_paths(&self.font_dirs).unwrap_or_else(|_| self.font_dirs[0].clone().into_os_string());
            cmd.env("OSFONTDIR", dirs);
        }
        cmd.env("openout_any", "p");

        let child = crate::spawn_command(cmd).map_err(|_| BuildError::Spawn(program.display().to_string()))?;
        let tree = ProcessTree::adopt(child.id().unwrap_or(0));
        *self.running.lock().unwrap_or_else(|e| e.into_inner()) = Some(tree.clone());
        let waited = tokio::time::timeout(timeout, child.wait_with_output()).await;
        self.running.lock().unwrap_or_else(|e| e.into_inner()).take_if(|t| t.pid() == tree.pid());
        match waited {
            Ok(Ok(output)) => {
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                let cancelled = self.cancelled.load(Ordering::SeqCst);
                Ok(RunResult { ok: output.status.success() && !cancelled, cancelled, timed_out: false, output: text })
            }
            Ok(Err(e)) => Err(BuildError::Spawn(format!("{}: {e}", program.display()))),
            Err(_) => {
                tree.kill();
                Err(BuildError::Timeout)
            }
        }
    }
}

static BIBER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct RunResult {
    ok: bool,
    cancelled: bool,
    timed_out: bool,
    output: String,
}

/// Separator of search path lists (`TEXINPUTS`, …).
const LIST: char = if cfg!(windows) { ';' } else { ':' };

/// `path` as TeX reads it: always `/`, because `\` starts a command.
fn tex_path(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { text.replace('\\', "/") } else { text }
}

/// Write unsaved buffers into `.thesis/build/src/`.
pub fn prepare_shadow(runner: &Runner, overlays: &BTreeMap<String, String>) -> Result<(), String> {
    let mut patched = overlays.clone();
    // pdfLaTeX has no glyphs for ⟦ ⟧ (U+27E6/U+27E7). Print them as [ ] in a
    // shadow copy of the main file, never in the user's file, and only when a
    // text file of the project contains a marker. The definitions go on the
    // same line as \begin{document} (so every source line keeps its number) and
    // never override a definition the writer already made.
    if runner.spec.compiler == LatexCompiler::Pdflatex && project_has_field_marker(&runner.root, &patched) {
        let main =
            patched.get(&runner.main).cloned().or_else(|| std::fs::read_to_string(runner.root.join(&runner.main)).ok());
        if let Some(text) = main
            && let Some(text) = unicode_fields_shadow(&text)
        {
            patched.insert(runner.main.clone(), text);
        }
    }
    shadow::write_overlays(&runner.shadow_dir, &patched)?;
    shadow::prepare_output_dirs(&runner.output_dir, &runner.main_text())
}

/// Does any LaTeX text file of the project (open overlay or disk) contain `⟦`?
fn project_has_field_marker(root: &Path, overlays: &BTreeMap<String, String>) -> bool {
    if overlays.values().any(|text| text.contains('⟦')) {
        return true;
    }
    fn walk(dir: &Path, depth: u32) -> bool {
        if depth > 8 {
            return false;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return false };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == "exports" || name == "node_modules" {
                continue;
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if walk(&entry.path(), depth + 1) {
                    return true;
                }
            } else if kind.is_file() {
                let ext = entry.path().extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                if matches!(ext.as_str(), "tex" | "typ" | "txt" | "md" | "sty" | "cls")
                    && std::fs::read_to_string(entry.path()).is_ok_and(|text| text.contains('⟦'))
                {
                    return true;
                }
            }
        }
        false
    }
    walk(root, 0)
}

/// Shadow copy of a pdfLaTeX main file where `⟦` and `⟧` print as `[` and `]`.
/// Nothing is added before `\begin{document}` that adds a line or removes one.
pub fn unicode_fields_shadow(text: &str) -> Option<String> {
    let at = fmt::begin_document(text)?;
    let defs = "\\RequirePackage{inputenc}\
                \\ifcsname u8:\\detokenize{⟦}\\endcsname\\else\\DeclareUnicodeCharacter{27E6}{[}\\fi\
                \\ifcsname u8:\\detokenize{⟧}\\endcsname\\else\\DeclareUnicodeCharacter{27E7}{]}\\fi";
    Some(format!("{}{}{}", &text[..at], defs, &text[at..]))
}

/// `tlmgr install <package>` into the managed distribution.
pub async fn install_package(
    dist: &Distribution,
    package: &str,
    running: Arc<StdMutex<Option<ProcessTree>>>,
    timeout: Duration,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if crate::dist::perl_path().is_none() {
        return Err(crate::dist::PERL_MISSING.to_string());
    }
    let program = dist.tool("tlmgr");
    if !program.is_file() {
        return Err(format!("tlmgr not found in {}", dist.bin_dir.display()));
    }
    let mut cmd = tokio::process::Command::new(&program);
    cmd.args(["install", package])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    process::clean_env(cmd.as_std_mut(), process::PROXY_ENV);
    process::isolate(cmd.as_std_mut());
    cmd.env("PATH", process::search_path(&dist.bin_dir));
    cmd.env("TEXLIVE_INSTALL_NO_CONTEXT_CACHE", "1");
    let child = crate::spawn_command(cmd).map_err(|e| format!("tlmgr: {e}"))?;
    let tree = ProcessTree::adopt(child.id().unwrap_or(0));
    *running.lock().unwrap_or_else(|e| e.into_inner()) = Some(tree.clone());
    let waited = tokio::time::timeout(timeout, child.wait_with_output()).await;
    *running.lock().unwrap_or_else(|e| e.into_inner()) = None;
    match waited {
        Ok(Ok(out)) if out.status.success() => Ok(()),
        Ok(Ok(out)) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let out = String::from_utf8_lossy(&out.stdout);
            Err(format!("tlmgr install {package} failed: {}{}", out.trim(), err.trim()))
        }
        Ok(Err(e)) => Err(format!("tlmgr: {e}")),
        Err(_) => {
            tree.kill();
            Err(format!("tlmgr install {package} timed out"))
        }
    }
}

/// Page count/sizes/hashes for a built PDF.
///
/// PDFium gives exact sizes and a content hash per page (page objects + fonts), so
/// unchanged pages keep their hash across rebuilds and only changed pages re-render.
/// Without PDFium a small textual fallback still reports the page count.
pub fn page_meta(pdf: &Path) -> Vec<PageMeta> {
    crate::view::page_meta(pdf)
}

/// Hash of the files that decide whether another pass is needed.
fn snapshot(output_dir: &Path, stem: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    for ext in ["aux", "toc", "lof", "lot", "out", "ind", "gls", "bbl"] {
        let path = output_dir.join(format!("{stem}.{ext}"));
        if let Ok(bytes) = std::fs::read(&path) {
            h.update(ext.as_bytes());
            h.update((bytes.len() as u64).to_be_bytes());
            h.update(&bytes);
        }
    }
    h.finalize().into()
}

/// The diagnostic line range of `line` in `text` (byte offsets).
pub fn line_span(text: &str, line: u32) -> (u32, u32) {
    if line == 0 {
        return (0, 0);
    }
    let mut start = 0usize;
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if i as u32 + 1 == line {
            let end = start + l.trim_end_matches(['\n', '\r']).len();
            return (start as u32, end as u32);
        }
        start += l.len();
    }
    (text.len() as u32, text.len() as u32)
}

/// Severity mapping: box warnings are diagnostics only with "Show layout warnings".
pub fn keep(d: &log::LogDiagnostic, layout_warnings: bool) -> bool {
    !d.layout || layout_warnings
}

/// Whether the `.aux` or one it includes (`\\include` writes one per chapter) holds a citation.
fn cites_something(output_dir: &Path, aux: &str) -> bool {
    aux.contains("\\citation")
        || aux.lines().filter_map(|l| l.trim().strip_prefix("\\@input{")?.strip_suffix('}')).any(|chapter| {
            std::fs::read_to_string(output_dir.join(chapter)).is_ok_and(|text| text.contains("\\citation"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citations_in_included_chapters_count() {
        let dir = tempfile::tempdir().unwrap();
        let aux = "\\relax\n\\@input{chapters/01.aux}\n\\bibdata{refs}\n";
        std::fs::create_dir_all(dir.path().join("chapters")).unwrap();
        std::fs::write(dir.path().join("chapters/01.aux"), "\\relax\n").unwrap();
        assert!(!cites_something(dir.path(), aux));
        std::fs::write(dir.path().join("chapters/01.aux"), "\\citation{khan}\n").unwrap();
        assert!(cites_something(dir.path(), aux));
        assert!(cites_something(dir.path(), "\\citation{khan}\n"));
    }

    #[tokio::test]
    async fn removing_the_last_citation_removes_the_stale_bbl() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let build = root.join(".thesis/build");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::write(build.join("main.aux"), "\\relax\n\\bibdata{refs}\n").unwrap();
        std::fs::write(build.join("main.bbl"), "\\begin{thebibliography}{1}\n\\end{thebibliography}\n").unwrap();
        let dist = Distribution { kind: crate::dist::DistKind::Env, bin_dir: root.join("bin"), label: "fake".into() };
        let spec = LatexSpec {
            compiler: tw_core::project::LatexCompiler::Pdflatex,
            bibliography: BibTool::Bibtex,
            shell_escape: false,
        };
        let runner = Runner::new(
            dist,
            root,
            "main.tex".into(),
            spec,
            Arc::new(StdMutex::new(None)),
            Arc::new(AtomicBool::new(false)),
            Duration::from_secs(10),
            Vec::new(),
        );
        assert!(runner.run_helpers().await, "removing .bbl requires another TeX pass");
        assert!(!build.join("main.bbl").exists(), "stale bibliography must be gone");
    }

    #[test]
    fn line_span_is_the_reported_line() {
        let text = "one\ntwo\nthree\n";
        assert_eq!(line_span(text, 1), (0, 3));
        assert_eq!(line_span(text, 2), (4, 7));
        assert_eq!(line_span(text, 3), (8, 13));
        assert_eq!(line_span(text, 9), (14, 14));
    }

    #[test]
    fn snapshot_changes_with_aux() {
        let dir = tempfile::tempdir().unwrap();
        let a = snapshot(dir.path(), "main");
        std::fs::write(dir.path().join("main.aux"), "x").unwrap();
        assert_ne!(a, snapshot(dir.path(), "main"));
    }

    #[test]
    fn textual_pdf_counts_pages() {
        let dir = tempfile::tempdir().unwrap();
        let pdf = dir.path().join("a.pdf");
        std::fs::write(
            &pdf,
            "%PDF-1.4\n1 0 obj << /Type /Pages /Count 2 >>\n2 0 obj << /Type /Page /MediaBox [0 0 612 792] >>\n3 0 obj << /Type /Page /MediaBox [0 0 612 792] >>\n",
        )
        .unwrap();
        assert_eq!(crate::view::textual_page_count(&pdf), 2);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_timed_out_dump_falls_back_and_is_remembered() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        std::fs::write(root.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nx\n\\end{document}\n")
            .unwrap();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = bin.join("pdflatex");
        std::fs::write(&script, "#!/bin/sh\nsleep 100\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dist = Distribution { kind: crate::dist::DistKind::Env, bin_dir: bin, label: "fake".into() };
        let spec = LatexSpec {
            compiler: tw_core::project::LatexCompiler::Pdflatex,
            bibliography: BibTool::None,
            shell_escape: false,
        };
        let runner = Runner::new(
            dist,
            root.clone(),
            "main.tex".into(),
            spec,
            Arc::new(StdMutex::new(None)),
            Arc::new(AtomicBool::new(false)),
            Duration::from_millis(100),
            Vec::new(),
        );
        assert!(runner.fast_preview_format().await.unwrap().is_none(), "timeout falls back");
        let hash = fmt::hash(tw_core::project::LatexCompiler::Pdflatex, &runner.format_source().unwrap());
        assert!(fmt::failed_path(&runner.output_dir, &hash).is_file(), "failure remembered");

        let started = std::time::Instant::now();
        assert!(runner.fast_preview_format().await.unwrap().is_none());
        assert!(started.elapsed() < Duration::from_millis(100), "no second dump attempt");
    }

    #[test]
    fn layout_warnings_are_optional() {
        use engine_host::Severity;
        let d = log::LogDiagnostic {
            severity: Severity::Warning,
            file: None,
            line: None,
            message: "Overfull \\hbox".into(),
            detail: vec![],
            layout: true,
        };
        assert!(!keep(&d, false));
        assert!(keep(&d, true));
    }

    #[test]
    fn pdflatex_field_markers_print_as_brackets_in_the_shadow_main() {
        let main = "\\documentclass{article}\n\\begin{document}\nFrom ⟦Service period⟧.\n\\end{document}\n";
        let shadow = unicode_fields_shadow(main).unwrap();
        assert!(shadow.contains("\\ifcsname u8:\\detokenize{⟦}\\endcsname"));
        assert!(shadow.contains("\\ifcsname u8:\\detokenize{⟧}\\endcsname"));
        assert!(shadow.contains("\\DeclareUnicodeCharacter{27E6}{[}"));
        assert!(shadow.contains("\\DeclareUnicodeCharacter{27E7}{]}"));
        assert_eq!(shadow.lines().count(), main.lines().count(), "no line shifts for errors or SyncTeX");
        // \begin{document} keeps its own line, with the definitions before it on that line.
        assert!(shadow.lines().nth(1).unwrap().ends_with("\\begin{document}"));
        assert!(shadow.lines().nth(1).unwrap().starts_with("\\RequirePackage{inputenc}"));
        assert_eq!(unicode_fields_shadow("no document environment"), None);
    }

    #[test]
    fn unicode_fields_shadow_ignores_a_commented_begin_document() {
        let main = "% \\begin{document}\n\\documentclass{article}\n\\begin{document}\nFrom ⟦Service period⟧.\n\\end{document}\n";
        let shadow = unicode_fields_shadow(main).unwrap();
        assert_eq!(shadow.lines().count(), main.lines().count());
        assert!(shadow.lines().next().unwrap().starts_with("% \\begin{document}"), "comment untouched");
        let real = shadow.lines().nth(2).unwrap();
        assert!(real.starts_with("\\RequirePackage{inputenc}"), "defs go on the real begin line: {real}");
        assert!(real.ends_with("\\begin{document}"));
    }
}
