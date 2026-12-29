//! Rendered + source diff between two states of a project (Issue 4 §2.2/§2.3), and the
//! marked sources for the Supervisor review export (§5).
//!
//! Rendering runs in a **separate engine process per project** (idle-stopped after
//! [`IDLE_STOP`]), opened on the target state: the project folder itself for `now`,
//! else a checkout of the target commit under `.thesis/diff/<sha>/`. The changed
//! `.typ` files are overlaid with their diffmark-ed sources plus `tw-diff.typ`,
//! `sys.inputs.tw-mode = "diff"`. Results are cached by (base, target, filter); pages
//! are served by `twpreview://<project-id>~diff~<base>~<target>/<page>.svg?h=<hash>`.

pub mod git;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use doc_tools::diffmark::{self, ChangeKind};
use doc_tools::summarize::{self, Stats};
use engine_host::protocol::{DocumentInfo, MarkerKind, OpenProject, RenderFormat, RenderedFormat};
use engine_host::{EngineConfig, EngineHost, ExportPdf, PageRange, PdfStandard, Request, Response, engine_binary_path};
use tw_core::project::{LatexSpec, MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use self::git::Side;
use crate::commands::diff::{
    DiffChangeDto, DiffChangeKind, DiffFileDto, DiffFileStatus, DiffPageDto, DiffStatsDto, RenderedDiffDto,
    SourceDiffDto,
};
use crate::services::blocking;
use crate::state::AppState;
use vcs;

/// Stop a diff engine after this long without use.
pub const IDLE_STOP: Duration = Duration::from_secs(120);
/// Rendered diffs kept (per app).
const MAX_ENTRIES: usize = 12;
/// Rendered pages kept (per app, all diffs).
const MAX_PAGES: usize = 400;
/// "Rendered view unavailable for this change" (UI shows the Source diff instead).
pub const FALLBACK: &str = "Rendered view unavailable for this change";

#[derive(Clone)]
pub struct DiffPage {
    pub png: bool,
    pub bytes: Arc<Vec<u8>>,
}

struct DiffHost {
    host: Arc<EngineHost>,
    /// Key of the diff currently open in the engine.
    current: tokio::sync::Mutex<Option<String>>,
}

/// What the engine needs to (re)open a diff.
#[derive(Clone)]
struct Prepared {
    open: OpenProject,
    /// (project-relative path, marked source) incl. `tw-diff.typ`.
    overlays: Vec<(String, String)>,
}

struct Entry {
    key: String,
    project: ProjectId,
    engine_version: String,
    /// Typst: the diff engine reopens this when pages are requested.
    prepared: Option<Prepared>,
    /// LaTeX: the marked PDF pages are rendered from this file.
    pdf: Option<PathBuf>,
    dto: RenderedDiffDto,
}

#[derive(Default)]
pub struct DiffState {
    hosts: Mutex<HashMap<ProjectId, Arc<DiffHost>>>,
    entries: Mutex<VecDeque<Arc<Entry>>>,
    pages: Mutex<(HashMap<u128, DiffPage>, VecDeque<u128>)>,
    /// Serializes renders per app (one diff host at a time is plenty).
    render_lock: tokio::sync::Mutex<()>,
}

impl DiffState {
    fn entry(&self, key: &str) -> Option<Arc<Entry>> {
        self.entries.lock().expect("diff entries lock").iter().find(|e| e.key == key).cloned()
    }

    fn insert_entry(&self, e: Arc<Entry>) {
        let mut entries = self.entries.lock().expect("diff entries lock");
        entries.retain(|x| x.key != e.key);
        entries.push_front(e);
        entries.truncate(MAX_ENTRIES);
    }

    fn page(&self, hash: u128) -> Option<DiffPage> {
        self.pages.lock().expect("diff pages lock").0.get(&hash).cloned()
    }

    fn cache_pages(&self, pages: Vec<engine_host::protocol::RenderedPage>) {
        let mut guard = self.pages.lock().expect("diff pages lock");
        let (map, order) = &mut *guard;
        for p in pages {
            if map.contains_key(&p.hash) {
                continue;
            }
            let png = matches!(p.format, RenderedFormat::Png);
            map.insert(p.hash, DiffPage { png, bytes: Arc::new(p.bytes) });
            order.push_back(p.hash);
            while order.len() > MAX_PAGES {
                if let Some(old) = order.pop_front() {
                    map.remove(&old);
                }
            }
        }
    }

    /// Stop every diff engine (quit, tests).
    pub async fn shutdown(&self) {
        let hosts: Vec<_> = self.hosts.lock().expect("diff hosts lock").drain().map(|(_, h)| h).collect();
        for h in hosts {
            h.host.shutdown().await;
        }
    }
}

/// The project's diff engine (started on first use, stopped after [`IDLE_STOP`]).
fn diff_host(diff: &Arc<DiffState>, project: ProjectId, bin: PathBuf) -> Arc<DiffHost> {
    let mut hosts = diff.hosts.lock().expect("diff hosts lock");
    if let Some(h) = hosts.get(&project)
        && h.host.config().binary == bin
    {
        return h.clone();
    }
    let mut config = EngineConfig::new(bin);
    config.idle_timeout = IDLE_STOP;
    let host = Arc::new(EngineHost::new(config));
    host.start_idle_monitor();
    let h = Arc::new(DiffHost { host, current: tokio::sync::Mutex::new(None) });
    if let Some(old) = hosts.insert(project, h.clone()) {
        tauri::async_runtime::spawn(async move { old.host.shutdown().await });
    }
    h
}

struct ProjectCtx {
    root: PathBuf,
    engine: tw_core::project::EngineKind,
    engine_version: String,
    main: String,
    latex: Option<LatexSpec>,
}

async fn project_ctx(state: &AppState, id: ProjectId) -> AppResult<ProjectCtx> {
    let p = state.store.get_project(id)?.ok_or_else(|| AppError::not_found("Project not found"))?;
    let manifest = std::fs::read_to_string(p.path.join(MANIFEST_FILE)).ok().and_then(|t| Manifest::parse(&t).ok());
    Ok(ProjectCtx {
        root: p.path,
        engine: p.engine,
        engine_version: p.engine_version,
        main: manifest.as_ref().map(|m| m.engine.main.clone()).unwrap_or_else(|| "main.tex".into()),
        latex: manifest.and_then(|m| m.engine.latex),
    })
}

/// Write open buffers to disk when a side is `now`.
async fn flush_if_now(state: &AppState, id: ProjectId, base: &str, target: &str) -> AppResult<()> {
    let now = |s: &str| s.eq_ignore_ascii_case(crate::commands::diff::NOW);
    if (now(base) || now(target))
        && let Some(session) = state.write.existing(id)
    {
        session.flush().await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------
// The comparison itself (blocking: git + typst-syntax)

/// One changed file with both texts.
struct FileDiff {
    path: String,
    status: DiffFileStatus,
    base: Option<String>,
    target: Option<String>,
    binary: bool,
    /// Fingerprint of path + both raw contents (the `now` cache key).
    hash: u64,
}

struct Comparison {
    base: Side,
    target: Side,
    files: Vec<FileDiff>,
    /// Chapter numbers from the target (else base) `main.typ`.
    chapters: HashMap<String, u32>,
    /// `thesis.toml` engine.main of the target (else base).
    main: String,
}

fn manifest_main(text: Option<&str>) -> Option<String> {
    Manifest::parse(text?).ok().map(|m| m.engine.main)
}

fn compare(root: &Path, base: &str, target: &str, filter: Option<&[String]>) -> AppResult<Comparison> {
    let repo = git::open(root)?;
    let (b, t) = (git::resolve(root, base)?, git::resolve(root, target)?);
    let mut files = Vec::new();
    for (path, status) in git::changed_files(&repo, b, t)? {
        if let Some(f) = filter
            && !f.iter().any(|x| x == &path)
        {
            continue;
        }
        let bb = git::read(&repo, root, b, &path)?;
        let tb = git::read(&repo, root, t, &path)?;
        let binary = [&bb, &tb].iter().any(|x| x.as_ref().is_some_and(|v| std::str::from_utf8(v).is_err()));
        let hash =
            fnv(path.bytes().chain(bb.iter().flatten().copied()).chain([0xff]).chain(tb.iter().flatten().copied()));
        let text = |v: Option<Vec<u8>>| if binary { None } else { v.and_then(|v| String::from_utf8(v).ok()) };
        files.push(FileDiff { path, status, base: text(bb), target: text(tb), binary, hash });
    }
    let main = manifest_main(git::read_text(&repo, root, t, MANIFEST_FILE)?.as_deref())
        .or_else(|| manifest_main(git::read_text(&repo, root, b, MANIFEST_FILE).ok().flatten().as_deref()))
        .unwrap_or_else(|| "main.typ".into());
    let main_dir = Path::new(&main).parent().and_then(|p| p.to_str()).unwrap_or("").to_string();
    let main_text =
        git::read_text(&repo, root, t, &main)?.or(git::read_text(&repo, root, b, &main)?).unwrap_or_default();
    let chapters = summarize::chapter_numbers(&main_text, &main_dir);
    // Chapters in include order, then main/template files, then the rest.
    files.sort_by_key(|f| (chapters.get(&f.path).copied().unwrap_or(u32::MAX), f.path.clone()));
    Ok(Comparison { base: b, target: t, files, chapters, main })
}

fn stats_of(c: &Comparison) -> Stats {
    let mut s = Stats::default();
    for f in &c.files {
        if matches!(doc_tools::Lang::of_path(&f.path), Some(doc_tools::Lang::Latex)) {
            let (added, removed) = prose_word_delta(&f.path, f.base.as_deref(), f.target.as_deref());
            s.words_added += added;
            s.words_removed += removed;
        } else {
            s += summarize::file_stats(&f.path, f.base.as_deref(), f.target.as_deref());
        }
    }
    s
}

/// Word delta of one changed prose file (`0,0` for binary/code files).
fn prose_word_delta(path: &str, base: Option<&str>, target: Option<&str>) -> (u32, u32) {
    let Some(lang) = doc_tools::Lang::of_path(path) else { return (0, 0) };
    match lang {
        doc_tools::Lang::Typst => summarize::word_delta(base.unwrap_or(""), target.unwrap_or("")),
        doc_tools::Lang::Latex if doc_tools::Lang::is_prose_path(path) => {
            let a = doc_tools::count_words(lang, base.unwrap_or(""));
            let b = doc_tools::count_words(lang, target.unwrap_or(""));
            if b >= a { (b - a, 0) } else { (0, a - b) }
        }
        doc_tools::Lang::Latex => (0, 0),
    }
}

pub fn stats_dto(s: &Stats) -> DiffStatsDto {
    DiffStatsDto {
        words_added: s.words_added,
        words_removed: s.words_removed,
        tables_added: s.tables_added,
        tables_removed: s.tables_removed,
        figures_added: s.figures_added,
        figures_removed: s.figures_removed,
        equations_added: s.equations_added,
        equations_removed: s.equations_removed,
        citations_added: s.citations_added,
        citations_removed: s.citations_removed,
        headings_added: s.headings_added,
        headings_removed: s.headings_removed,
        blocks: s.blocks_text(),
        compared: s.compared_text(),
    }
}

fn file_dtos(c: &Comparison) -> Vec<DiffFileDto> {
    let mut out: Vec<DiffFileDto> = c
        .files
        .iter()
        .map(|f| {
            let (words_added, words_removed) = prose_word_delta(&f.path, f.base.as_deref(), f.target.as_deref());
            DiffFileDto {
                path: f.path.clone(),
                status: f.status,
                label: summarize::file_label(&f.path, &c.chapters),
                words_added,
                words_removed,
                binary: f.binary,
            }
        })
        .collect();
    // Prose first (chapter order is kept by the stable sort).
    out.sort_by_key(|f| !doc_tools::Lang::is_prose_path(&f.path));
    out
}

/// A marked change and the file it came from.
#[derive(Debug, Clone)]
pub struct MarkedChange {
    pub n: u32,
    pub kind: ChangeKind,
    pub file: String,
}

/// Diff-marked overlays (+ `tw-diff.typ`) for every changed `.typ` file of `c`.
fn marked_overlays(c: &Comparison) -> (Vec<(String, String)>, Vec<MarkedChange>) {
    let mut overlays = Vec::new();
    let mut changes = Vec::new();
    let mut next = 1;
    for f in &c.files {
        if !f.path.ends_with(".typ") {
            continue;
        }
        let Some(target) = f.target.as_deref() else { continue };
        let m = diffmark::mark(f.base.as_deref().unwrap_or(""), target, next);
        if m.changes.is_empty() {
            continue;
        }
        next += m.changes.len() as u32;
        changes.extend(m.changes.iter().map(|ch| MarkedChange { n: ch.n, kind: ch.kind, file: f.path.clone() }));
        overlays.push((f.path.clone(), m.source));
    }
    overlays.push((diffmark::TW_DIFF_PATH.to_string(), diffmark::TW_DIFF_TYP.to_string()));
    (overlays, changes)
}

fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// `<project-id>~diff~<base>~<target>` (lowercase; `now` sides carry a content
/// fingerprint so an edited "now" is a new key; a file filter adds its hash).
fn diff_key(project: ProjectId, c: &Comparison, filter: Option<&[String]>) -> String {
    let side = |s: Side| match s {
        Side::Commit(_) => s.short(),
        Side::Now => {
            let h = fnv(c.files.iter().flat_map(|f| f.hash.to_le_bytes()));
            format!("now-{:08x}", h as u32)
        }
    };
    let mut key = format!("{}~diff~{}~{}", project.to_string().to_ascii_lowercase(), side(c.base), side(c.target));
    if let Some(f) = filter {
        key.push_str(&format!("-{:08x}", fnv(f.join("\n").bytes()) as u32));
    }
    key
}

fn inputs(mode: &str) -> BTreeMap<String, String> {
    BTreeMap::from([("tw-mode".to_string(), mode.to_string())])
}

/// Root the diff World reads unchanged files from (the target state).
fn target_root(root: &Path, target: Side) -> AppResult<PathBuf> {
    match target {
        Side::Now => Ok(root.to_path_buf()),
        Side::Commit(oid) => {
            let dest = root.join(".thesis").join("diff").join(oid.to_string());
            let repo = git::open(root)?;
            git::checkout(&repo, oid, &dest)?;
            Ok(dest)
        }
    }
}

// ---------------------------------------------------------------------------------
// Commands

pub async fn files(state: &AppState, project: ProjectId, base: &str, target: &str) -> AppResult<Vec<DiffFileDto>> {
    flush_if_now(state, project, base, target).await?;
    let ctx = project_ctx(state, project).await?;
    let (base, target) = (base.to_string(), target.to_string());
    blocking(move || Ok(file_dtos(&compare(&ctx.root, &base, &target, None)?))).await
}

pub async fn stats(
    state: &AppState,
    project: ProjectId,
    base: &str,
    target: &str,
    files: Option<Vec<String>>,
) -> AppResult<DiffStatsDto> {
    flush_if_now(state, project, base, target).await?;
    let ctx = project_ctx(state, project).await?;
    let (base, target) = (base.to_string(), target.to_string());
    blocking(move || Ok(stats_dto(&stats_of(&compare(&ctx.root, &base, &target, files.as_deref())?)))).await
}

pub async fn source(
    state: &AppState,
    project: ProjectId,
    base: &str,
    target: &str,
    path: &str,
) -> AppResult<SourceDiffDto> {
    flush_if_now(state, project, base, target).await?;
    let ctx = project_ctx(state, project).await?;
    let (base, target, path) = (base.to_string(), target.to_string(), path.to_string());
    blocking(move || {
        let repo = git::open(&ctx.root)?;
        let (b, t) = (git::resolve(&ctx.root, &base)?, git::resolve(&ctx.root, &target)?);
        let base_raw = git::read(&repo, &ctx.root, b, &path)?;
        let target_raw = git::read(&repo, &ctx.root, t, &path)?;
        let text = |v: &Option<Vec<u8>>| v.as_ref().and_then(|b| String::from_utf8(b.clone()).ok());
        let (base_text, target_text) = (text(&base_raw), text(&target_raw));
        let status = match (&base_raw, &target_raw) {
            (None, Some(_)) => DiffFileStatus::Added,
            (Some(_), None) => DiffFileStatus::Deleted,
            _ => DiffFileStatus::Modified,
        };
        let (words_added, words_removed) = prose_word_delta(&path, base_text.as_deref(), target_text.as_deref());
        Ok(SourceDiffDto { path, status, base_text, target_text, words_added, words_removed })
    })
    .await
}

/// Everything computed before the engine runs.
struct Plan {
    key: String,
    base: Side,
    target: Side,
    stats: Stats,
    files: Vec<DiffFileDto>,
    changes: Vec<MarkedChange>,
    prepared: Option<Prepared>,
    reason: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn plan(
    root: &Path,
    project: ProjectId,
    base: &str,
    target: &str,
    filter: Option<&[String]>,
    components: &components::ComponentsManager,
    mode: &str,
) -> AppResult<Plan> {
    let c = compare(root, base, target, filter)?;
    let key = diff_key(project, &c, filter);
    let stats = stats_of(&c);
    let files = file_dtos(&c);
    let (overlays, changes) = marked_overlays(&c);
    let troot = target_root(root, c.target)?;
    let font_dirs = crate::services::fonts::project_font_dirs(components, &troot);
    let (prepared, reason) =
        match engine_host::open_for_project(&troot, components.components_dir(), font_dirs, false, inputs(mode)) {
            Ok(mut open) => {
                open.main = c.main.clone();
                (Some(Prepared { open, overlays }), None)
            }
            Err(e) => (None, Some(e.to_string())),
        };
    Ok(Plan { key, base: c.base, target: c.target, stats, files, changes, prepared, reason })
}

/// Open `prepared` in `host` and compile. `Err` = engine failure; `Ok(c)` with
/// `c.ok == false` = the marked document has errors.
async fn open_and_compile(host: &EngineHost, prepared: &Prepared) -> AppResult<engine_host::protocol::CompileResult> {
    host.call(Request::Open(prepared.open.clone())).await?;
    for (path, content) in &prepared.overlays {
        host.call(Request::SetFile { path: path.clone(), content: Some(content.clone()) }).await?;
    }
    host.compile(1).await?.ok_or_else(|| AppError::engine("The diff compile was superseded"))
}

pub async fn render(
    state: &AppState,
    project: ProjectId,
    base: &str,
    target: &str,
    files: Option<Vec<String>>,
) -> AppResult<RenderedDiffDto> {
    let started = Instant::now();
    flush_if_now(state, project, base, target).await?;
    let ctx = project_ctx(state, project).await?;
    if ctx.engine == tw_core::project::EngineKind::Latex {
        return render_latex(state, project, &ctx, base, target, files, started).await;
    }
    let components = state.components.clone();
    let _render = state.diff.render_lock.lock().await;
    let (root, b, t) = (ctx.root.clone(), base.to_string(), target.to_string());
    let plan = blocking(move || plan(&root, project, &b, &t, files.as_deref(), &components, "diff")).await?;

    if let Some(e) = state.diff.entry(&plan.key) {
        let mut dto = e.dto.clone();
        dto.cached = true;
        dto.duration_ms = started.elapsed().as_millis() as u32;
        return Ok(dto);
    }

    let mut dto = RenderedDiffDto {
        key: plan.key.clone(),
        base: plan.base.id(),
        target: plan.target.id(),
        pages: Vec::new(),
        changes: Vec::new(),
        stats: stats_dto(&plan.stats),
        files: plan.files.clone(),
        fallback: None,
        location: String::new(),
        duration_ms: 0,
        cached: false,
        unmarked: Vec::new(),
    };
    let fallback = |mut dto: RenderedDiffDto, why: &str| {
        tracing::info!(key = %dto.key, reason = why, "rendered diff unavailable");
        dto.fallback = Some(FALLBACK.to_string());
        dto.duration_ms = started.elapsed().as_millis() as u32;
        Ok(dto)
    };
    let Some(prepared) = plan.prepared else {
        return fallback(dto, plan.reason.as_deref().unwrap_or("no project manifest"));
    };
    let bin = engine_binary_path(state.components.components_dir(), &ctx.engine_version);
    if !bin.is_file() {
        return fallback(dto, "engine not installed");
    }
    let dh = diff_host(&state.diff, project, bin);
    let mut current = dh.current.lock().await;
    *current = None;
    let compiled = match open_and_compile(&dh.host, &prepared).await {
        Ok(c) => c,
        Err(e) => return fallback(dto, &e.to_string()),
    };
    if !compiled.ok {
        let first = compiled.diagnostics.first().map(|d| d.message.clone()).unwrap_or_default();
        return fallback(dto, &first);
    }
    *current = Some(plan.key.clone());
    let info = match dh.host.call(Request::DocumentInfo).await? {
        Response::DocumentInfo(i) => i,
        other => return fallback(dto, &format!("unexpected engine response {other:?}")),
    };
    dto.pages = compiled
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| DiffPageDto {
            index: i as u32,
            width_pt: p.width_pt,
            height_pt: p.height_pt,
            url: format!("twpreview://{}/{i}.svg?h={:032x}", plan.key, p.hash),
        })
        .collect();
    dto.changes = change_dtos(&info, &plan.changes);
    dto.location = dto.changes.first().map(|c| c.location.clone()).unwrap_or_else(|| location(&info, 0));
    dto.duration_ms = started.elapsed().as_millis() as u32;
    tracing::info!(
        key = %plan.key,
        ms = dto.duration_ms,
        compile_ms = compiled.duration_ms,
        pages = dto.pages.len(),
        changes = dto.changes.len(),
        "rendered diff"
    );

    // Warm the pages around the first change.
    let first_page = dto.changes.first().map_or(0, |c| c.page);
    let around: Vec<u32> = (first_page.saturating_sub(1)..(first_page + 2).min(dto.pages.len() as u32)).collect();
    if !around.is_empty()
        && let Ok(Response::Rendered(pages)) = dh
            .host
            .call(Request::RenderPages { pages: around, format: RenderFormat::Svg { fallback_scale: 2.0 } })
            .await
    {
        state.diff.cache_pages(pages);
    }
    drop(current);
    state.diff.insert_entry(Arc::new(Entry {
        key: plan.key.clone(),
        project,
        engine_version: ctx.engine_version,
        prepared: Some(prepared),
        pdf: None,
        dto: dto.clone(),
    }));
    Ok(dto)
}

/// Everything a LaTeX rendered diff computes before TeX runs.
struct LatexPlan {
    key: String,
    base: Side,
    target: Side,
    stats: Stats,
    files: Vec<DiffFileDto>,
    main: String,
    changed: Vec<String>,
    base_root: PathBuf,
    target_root: PathBuf,
    scratch: PathBuf,
}

fn latex_plan(
    root: &Path,
    project: ProjectId,
    base: &str,
    target: &str,
    filter: Option<&[String]>,
) -> AppResult<LatexPlan> {
    let c = compare(root, base, target, filter)?;
    let key = diff_key(project, &c, filter);
    let stats = stats_of(&c);
    let files = file_dtos(&c);
    let changed: Vec<String> = c.files.iter().map(|f| f.path.clone()).collect();
    let target_tree = target_root(root, c.target)?;
    let base_tree = target_root(root, c.base)?;
    let scratch = root.join(".thesis").join("diff").join(format!("{}-{}", c.base.short(), c.target.short()));
    Ok(LatexPlan {
        key,
        base: c.base,
        target: c.target,
        stats,
        files,
        main: c.main,
        changed,
        base_root: base_tree,
        target_root: target_tree,
        scratch,
    })
}

fn latex_fallback_dto(plan: &LatexPlan) -> RenderedDiffDto {
    RenderedDiffDto {
        key: plan.key.clone(),
        base: plan.base.id(),
        target: plan.target.id(),
        pages: Vec::new(),
        changes: Vec::new(),
        stats: stats_dto(&plan.stats),
        files: plan.files.clone(),
        fallback: Some(FALLBACK.to_string()),
        location: String::new(),
        duration_ms: 0,
        cached: false,
        unmarked: Vec::new(),
    }
}

async fn render_latex(
    state: &AppState,
    project: ProjectId,
    ctx: &ProjectCtx,
    base: &str,
    target: &str,
    files: Option<Vec<String>>,
    started: Instant,
) -> AppResult<RenderedDiffDto> {
    let dist = tex_distribution(state, &ctx.engine_version);
    let spec = ctx.latex;
    let _render = state.diff.render_lock.lock().await;
    let (root, b, t) = (ctx.root.clone(), base.to_string(), target.to_string());
    let plan = blocking(move || latex_plan(&root, project, &b, &t, files.as_deref())).await?;
    if let Some(e) = state.diff.entry(&plan.key) {
        let mut dto = e.dto.clone();
        dto.cached = true;
        dto.duration_ms = started.elapsed().as_millis() as u32;
        return Ok(dto);
    }
    let mut dto = latex_fallback_dto(&plan);
    let (Some(dist), Some(spec)) = (dist, spec) else {
        dto.duration_ms = started.elapsed().as_millis() as u32;
        return Ok(dto);
    };
    let request = latex_host::diff::DiffRequest {
        dist,
        spec,
        base_root: plan.base_root.clone(),
        target_root: plan.target_root.clone(),
        main: plan.main.clone(),
        changed: plan.changed.clone(),
        scratch: plan.scratch.clone(),
        font_dirs: crate::services::fonts::project_font_dirs(&state.components, &plan.target_root),
        timeout: std::time::Duration::from_secs(120),
        pdfa: false,
        mode: Some("diff".into()),
    };
    let marked = match latex_host::diff::build(request).await {
        Ok(m) => m,
        Err(e) => {
            tracing::info!(key = %plan.key, reason = %e, "latex rendered diff unavailable");
            dto.duration_ms = started.elapsed().as_millis() as u32;
            return Ok(dto);
        }
    };
    dto.pages = marked
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| DiffPageDto {
            index: i as u32,
            width_pt: p.width_pt,
            height_pt: p.height_pt,
            url: format!("twpreview://{}/{i}.png?h={:032x}", plan.key, p.hash),
        })
        .collect();
    dto.changes = marked
        .changes
        .iter()
        .enumerate()
        .map(|(i, c)| DiffChangeDto {
            n: i as u32 + 1,
            kind: match c.kind {
                latex_host::diff::ChangeKind::Insert => DiffChangeKind::Insert,
                latex_host::diff::ChangeKind::Delete => DiffChangeKind::Delete,
            },
            file: plan.main.clone(),
            page: c.page,
            x_pt: c.x_pt,
            y_pt: c.y_pt,
            location: location(&marked.info, c.page),
        })
        .collect();
    dto.unmarked = marked.unmarked.iter().map(|label| unmarked_part(&marked.info, label)).collect();
    dto.fallback = None;
    dto.location = dto.changes.first().map(|c| c.location.clone()).unwrap_or_else(|| location(&marked.info, 0));
    dto.duration_ms = started.elapsed().as_millis() as u32;
    tracing::info!(
        key = %plan.key,
        ms = dto.duration_ms,
        pages = dto.pages.len(),
        changes = dto.changes.len(),
        unmarked = dto.unmarked.len(),
        "latex rendered diff"
    );

    // The scratch build dir is reused per (base, target) pair, so a cached entry keeps
    // its own copy of the marked PDF (pages are rendered from it later).
    let kept = {
        let (root, key, pdf) = (ctx.root.clone(), plan.key.clone(), marked.pdf.clone());
        blocking(move || keep_marked_pdf(&root, &key, &pdf)).await?
    };
    let first_page = dto.changes.first().map_or(0, |c| c.page);
    let around: Vec<u32> = (first_page.saturating_sub(1)..(first_page + 2).min(dto.pages.len() as u32)).collect();
    if !around.is_empty() {
        // Warm in the background: the first History frame must not wait for PDFium.
        let pdf = kept.clone();
        let diff = state.diff.clone();
        tauri::async_runtime::spawn_blocking(move || {
            diff.cache_pages(render_latex_pages(&pdf, &around));
        });
    }
    state.diff.insert_entry(Arc::new(Entry {
        key: plan.key.clone(),
        project,
        engine_version: ctx.engine_version.clone(),
        prepared: None,
        pdf: Some(kept),
        dto: dto.clone(),
    }));
    Ok(dto)
}

/// Copy a marked PDF to `.thesis/diff/cache/<key>.pdf`; keeps the 8 newest copies.
fn keep_marked_pdf(root: &Path, key: &str, pdf: &Path) -> AppResult<PathBuf> {
    const KEEP: usize = 8;
    let dir = root.join(".thesis").join("diff").join("cache");
    std::fs::create_dir_all(&dir)?;
    let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let kept = dir.join(format!("{name}.pdf"));
    std::fs::copy(pdf, &kept)?;
    let mut copies: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dir)?
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    copies.sort_by_key(|c| std::cmp::Reverse(c.0));
    for (_, old) in copies.into_iter().skip(KEEP) {
        if old != kept {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(kept)
}

/// Render LaTeX diff pages as PNG (the same PDFium path as the editor preview).
fn render_latex_pages(pdf: &Path, pages: &[u32]) -> Vec<engine_host::protocol::RenderedPage> {
    let engine = pdf::PdfEngine::global();
    let hashes = engine.page_signatures(pdf).unwrap_or_default();
    let mut out = Vec::new();
    for &page in pages {
        match engine.render_page(pdf, page, 2.0, pdf::Priority::Visible) {
            Ok(bytes) => out.push(engine_host::protocol::RenderedPage {
                page,
                hash: hashes.get(page as usize).copied().unwrap_or(0),
                format: RenderedFormat::Png,
                bytes,
            }),
            Err(e) => tracing::warn!(page, error = %e, "render latex diff page"),
        }
    }
    out
}

/// Change positions in document order (by page, then y), renumbered 1…n.
fn change_dtos(info: &DocumentInfo, marked: &[MarkedChange]) -> Vec<DiffChangeDto> {
    let by_n: HashMap<u32, &MarkedChange> = marked.iter().map(|m| (m.n, m)).collect();
    let mut out: Vec<DiffChangeDto> = info
        .markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Change)
        .filter_map(|m| {
            let n: u32 = m.key.parse().ok()?;
            let mc = by_n.get(&n)?;
            Some(DiffChangeDto {
                n,
                kind: match mc.kind {
                    ChangeKind::Insert => DiffChangeKind::Insert,
                    ChangeKind::Delete => DiffChangeKind::Delete,
                    ChangeKind::Changed => DiffChangeKind::Changed,
                    ChangeKind::Removed => DiffChangeKind::Removed,
                },
                file: mc.file.clone(),
                page: m.page,
                x_pt: m.x_pt,
                y_pt: m.y_pt,
                location: location(info, m.page),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (a.page, a.y_pt, a.x_pt).partial_cmp(&(b.page, b.y_pt, b.x_pt)).unwrap_or(std::cmp::Ordering::Equal)
    });
    for (i, c) in out.iter_mut().enumerate() {
        c.n = i as u32 + 1;
    }
    out
}

/// "Chapter 3 · page 23": the last chapter heading at or before `page`; the printed
/// page number counts from the end of the front matter.
/// Pages of an unmarked part in the marked PDF: from the heading whose text starts with
/// the label to the next heading of the same or a higher level (whole document if none).
fn unmarked_part(info: &DocumentInfo, label: &str) -> crate::commands::diff::UnmarkedPartDto {
    let norm = label.trim().to_lowercase();
    let whole = (0, info.page_count);
    let (start_page, end_page) = info
        .headings
        .iter()
        .position(|h| h.text.trim().to_lowercase().starts_with(&norm))
        .map(|i| {
            let h = &info.headings[i];
            let end = info.headings[i + 1..]
                .iter()
                .find(|x| x.level <= h.level && x.page > h.page)
                .map_or(info.page_count, |x| x.page);
            (h.page, end.max(h.page + 1))
        })
        .unwrap_or(whole);
    crate::commands::diff::UnmarkedPartDto { label: label.to_string(), start_page, end_page }
}

pub fn location(info: &DocumentInfo, page: u32) -> String {
    let printed = if info.front_matter_pages > 0 && page >= info.front_matter_pages {
        page - info.front_matter_pages + 1
    } else {
        page + 1
    };
    let chapter = info.headings.iter().rev().find(|h| h.level == 1 && h.page <= page).map(|h| match &h.number {
        Some(n) => format!("Chapter {n}"),
        None => doc_tools::diffmark::truncate(&h.text, 32),
    });
    match chapter {
        Some(c) if !c.is_empty() => format!("{c} · page {printed}"),
        _ => format!("Page {printed}"),
    }
}

/// "Re-export from vNN" (Issue 4 §5): check the version out under `.thesis/diff/`
/// (the same temp checkout the rendered diff uses) and compile a fresh PDF at the
/// milestone's export path. Returns the project-relative path and page count.
pub async fn reexport_version(
    state: &AppState,
    project: ProjectId,
    version: u32,
) -> AppResult<crate::commands::export::ReexportedPdf> {
    let ctx = project_ctx(state, project).await?;
    if ctx.engine == tw_core::project::EngineKind::Latex {
        return reexport_version_latex(state, project, &ctx, version).await;
    }
    let rev = format!("v{version}");
    let export_path = vcs::milestones(&ctx.root)?
        .into_iter()
        .find(|m| m.version == Some(version))
        .and_then(|m| m.export)
        .unwrap_or_else(|| format!("exports/Thesis_v{version}_reexport.pdf"));
    let Side::Commit(oid) = git::resolve(&ctx.root, &rev)? else {
        return Err(AppError::invalid("Re-export needs a saved version"));
    };
    let root = ctx.root.clone();
    let troot = blocking(move || target_root(&root, Side::Commit(oid))).await?;
    let components = state.components.components_dir().to_path_buf();
    let fonts = crate::services::fonts::project_font_dirs(&state.components, &troot);
    let open = {
        let troot = troot.clone();
        blocking(move || {
            engine_host::open_for_project(&troot, &components, fonts, false, engine_host::default_inputs())
        })
        .await?
    };
    let bin = engine_binary_path(state.components.components_dir(), &ctx.engine_version);
    if !bin.is_file() {
        return Err(AppError::not_found("The Typst engine is not installed"));
    }
    let host = EngineHost::new(EngineConfig::new(bin));
    host.call(Request::Open(open)).await?;
    let compiled = host.compile(1).await?.ok_or_else(|| AppError::engine("The re-export was superseded"))?;
    if !compiled.ok {
        let first = compiled.diagnostics.first().map(|d| d.message.clone()).unwrap_or_default();
        host.shutdown().await;
        return Err(AppError::invalid(format!("v{version} does not compile: {first}")));
    }
    let out = ctx.root.join(&export_path);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    let request = Request::ExportPdf(ExportPdf {
        out: out.clone(),
        standard: None,
        pages: None,
        inputs: Some(engine_host::default_inputs()),
        ident: Some(project.to_string()),
    });
    let pages = match host.call(request).await {
        Ok(Response::Exported { pages, .. }) => pages,
        Ok(other) => {
            host.shutdown().await;
            return Err(AppError::engine(format!("Unexpected engine answer: {other:?}")));
        }
        Err(e) => {
            host.shutdown().await;
            return Err(AppError::from(e).with_detail("re-export"));
        }
    };
    host.shutdown().await;
    Ok(crate::commands::export::ReexportedPdf {
        version,
        label: format!("v{version}"),
        path: out.display().to_string(),
        pages,
    })
}

async fn reexport_version_latex(
    state: &AppState,
    _project: ProjectId,
    ctx: &ProjectCtx,
    version: u32,
) -> AppResult<crate::commands::export::ReexportedPdf> {
    let rev = format!("v{version}");
    let export_path = vcs::milestones(&ctx.root)?
        .into_iter()
        .find(|m| m.version == Some(version))
        .and_then(|m| m.export)
        .unwrap_or_else(|| format!("exports/Thesis_v{version}_reexport.pdf"));
    let Side::Commit(oid) = git::resolve(&ctx.root, &rev)? else {
        return Err(AppError::invalid("Re-export needs a saved version"));
    };
    let root = ctx.root.clone();
    let troot = blocking(move || target_root(&root, Side::Commit(oid))).await?;
    let dist =
        tex_distribution(state, &ctx.engine_version).ok_or_else(|| AppError::not_found("LaTeX is not installed"))?;
    let spec = ctx.latex.ok_or_else(|| AppError::invalid("This LaTeX project has no compiler settings"))?;
    let main = ctx.main.clone();
    let fonts = crate::services::fonts::project_font_dirs(&state.components, &troot);
    let (pdf, pages) =
        latex_host::diff::build_full(dist, spec, troot, main, fonts, std::time::Duration::from_secs(120))
            .await
            .map_err(|e| AppError::invalid(format!("v{version} does not compile: {e}")))?;
    let out = ctx.root.join(&export_path);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::copy(&pdf, &out)?;
    Ok(crate::commands::export::ReexportedPdf {
        version,
        label: format!("v{version}"),
        path: out.display().to_string(),
        pages: pages.len() as u32,
    })
}

/// A Supervisor review PDF for a LaTeX project: current text with changes since
/// `base` marked by latexdiff, compiled by the project's compiler.
pub async fn export_review_latex(
    state: &AppState,
    project: ProjectId,
    base: &str,
    req: ReviewExport,
) -> AppResult<(u32, u64)> {
    flush_if_now(state, project, base, crate::commands::diff::NOW).await?;
    let ctx = project_ctx(state, project).await?;
    let spec = ctx.latex.ok_or_else(|| AppError::invalid("This LaTeX project has no compiler settings"))?;
    let font_dirs = crate::services::fonts::project_font_dirs(&state.components, &ctx.root);
    let latex = LatexReview {
        root: ctx.root,
        engine_version: ctx.engine_version,
        spec,
        components_dir: state.components.components_dir().to_path_buf(),
        tex_system: state.settings().latex.use_system,
        font_dirs,
    };
    export_review_latex_at(latex, base, req).await
}

/// The TeX installation the editor uses too (Settings › LaTeX own installation, else managed).
fn tex_distribution(state: &AppState, version: &str) -> Option<latex_host::dist::Distribution> {
    crate::services::latex::resolve_distribution(
        state.components.components_dir(),
        version,
        state.settings().latex.use_system.as_deref(),
    )
}

/// What a LaTeX Supervisor review build needs (export jobs hold these without an `AppState`).
pub struct LatexReview {
    pub root: PathBuf,
    pub engine_version: String,
    pub spec: tw_core::project::LatexSpec,
    pub components_dir: PathBuf,
    /// Settings › LaTeX "Use my own TeX installation" (`None` = managed).
    pub tex_system: Option<PathBuf>,
    pub font_dirs: Vec<PathBuf>,
}

/// latexdiff `base` → working tree (open buffers already flushed), compiled with the
/// project's compiler; writes `req.out` (page ranges applied).
pub async fn export_review_latex_at(latex: LatexReview, base: &str, req: ReviewExport) -> AppResult<(u32, u64)> {
    let LatexReview { root, engine_version, spec, components_dir, tex_system, font_dirs } = latex;
    let c = {
        let root = root.clone();
        let base = base.to_string();
        blocking(move || compare(&root, &base, crate::commands::diff::NOW, None)).await?
    };
    let dist = crate::services::latex::resolve_distribution(&components_dir, &engine_version, tex_system.as_deref())
        .ok_or_else(|| AppError::not_found("LaTeX is not installed"))?;
    let base_root = {
        let root = root.clone();
        let base = c.base;
        blocking(move || target_root(&root, base)).await?
    };
    let scratch = root.join(".thesis").join("diff").join(format!("review-{}-now", c.base.short()));
    let build = latex_host::diff::DiffRequest {
        dist,
        spec,
        base_root,
        target_root: root.clone(),
        main: c.main,
        changed: c.files.iter().map(|f| f.path.clone()).collect(),
        scratch,
        font_dirs,
        timeout: std::time::Duration::from_secs(120),
        pdfa: req.standard.is_some(),
        mode: req.inputs.get("tw-mode").cloned().or_else(|| Some("review".into())),
    };
    let marked = latex_host::diff::build(build)
        .await
        .map_err(|e| AppError::invalid(format!("Supervisor review for LaTeX failed: {e}")))?;
    let ReviewExport { out, pages, .. } = req;
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let (count, bytes) = match pages {
        None => {
            std::fs::copy(&marked.pdf, &out)?;
            (marked.pages.len() as u32, std::fs::metadata(&out)?.len())
        }
        Some(ranges) => {
            let selected = ranges
                .iter()
                .flat_map(|r| {
                    let start = r.start.max(1);
                    let end = r.end.unwrap_or(marked.pages.len() as u32).min(marked.pages.len() as u32);
                    (start..=end).map(|p| p - 1).collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            if selected.is_empty() {
                return Err(AppError::invalid("The page range selects no pages"));
            }
            let count = selected.len() as u32;
            pdf::PdfEngine::global()
                .extract_pages(&marked.pdf, &out, &selected)
                .map_err(|e| AppError::internal(e.to_string()))?;
            (count, std::fs::metadata(&out)?.len())
        }
    };
    Ok((count, bytes))
}

/// A page of a rendered diff (scheme handler). Re-opens the diff in its engine when
/// another diff was rendered since.
pub async fn page(state: &AppState, key: &str, page: u32, hash: u128) -> Option<DiffPage> {
    if let Some(p) = state.diff.page(hash) {
        return Some(p);
    }
    let entry = state.diff.entry(key)?;
    if let Some(pdf) = &entry.pdf {
        let pdf = pdf.clone();
        let rendered =
            blocking(move || Ok(render_latex_pages(&pdf, &[page]).into_iter().next())).await.ok().flatten()?;
        state.diff.cache_pages(vec![rendered]);
        return state.diff.page(hash);
    }
    let bin = engine_binary_path(state.components.components_dir(), &entry.engine_version);
    let dh = diff_host(&state.diff, entry.project, bin);
    let mut current = dh.current.lock().await;
    if let Some(p) = state.diff.page(hash) {
        return Some(p);
    }
    if current.as_deref() != Some(key) {
        *current = None;
        let Some(prepared) = &entry.prepared else { return None };
        match open_and_compile(&dh.host, prepared).await {
            Ok(c) if c.ok => *current = Some(key.to_string()),
            _ => return None,
        }
    }
    let lo = page.saturating_sub(1);
    let hi = (page + 2).min(entry.dto.pages.len() as u32);
    match dh
        .host
        .call(Request::RenderPages { pages: (lo..hi).collect(), format: RenderFormat::Svg { fallback_scale: 2.0 } })
        .await
    {
        Ok(Response::Rendered(pages)) => state.diff.cache_pages(pages),
        Ok(other) => tracing::warn!(?other, "unexpected RenderPages response (diff)"),
        Err(e) => tracing::warn!(error = %e, "diff RenderPages failed"),
    }
    state.diff.page(hash)
}

// ---------------------------------------------------------------------------------
// Supervisor review export (§5)

/// Marked sources for a review export: changes from `base` to the current text.
pub struct ReviewDiff {
    /// Project-relative path → marked source (incl. `tw-diff.typ`).
    pub overlays: Vec<(String, String)>,
    pub changes: usize,
}

/// Overlays marking every change since `base` (a revision) in the current text.
pub fn review_overlays(root: &Path, base: &str) -> AppResult<ReviewDiff> {
    let c = compare(root, base, crate::commands::diff::NOW, None)?;
    let (overlays, changes) = marked_overlays(&c);
    Ok(ReviewDiff { overlays, changes: changes.len() })
}

/// A Supervisor review PDF export: the current text with marked changes, compiled by
/// a diff host with the preset's inputs (`tw-mode = "review"`). The caller falls back
/// to the unmarked editor export when this fails (so an export never dies on a mark).
pub struct ReviewExport {
    pub out: PathBuf,
    pub standard: Option<PdfStandard>,
    pub pages: Option<Vec<PageRange>>,
    pub inputs: BTreeMap<String, String>,
    pub ident: Option<String>,
}

/// Export `overlays` (from [`ReviewDiff::overlays`]) through the project's diff host.
#[allow(clippy::too_many_arguments)]
pub async fn export_review(
    diff: &Arc<DiffState>,
    project: ProjectId,
    bin: PathBuf,
    root: PathBuf,
    components_dir: PathBuf,
    font_dirs: Vec<PathBuf>,
    overlays: Vec<(String, String)>,
    req: ReviewExport,
) -> AppResult<(u32, u64)> {
    let ReviewExport { out, standard, pages, inputs, ident } = req;
    let open_inputs = inputs.clone();
    let open =
        blocking(move || engine_host::open_for_project(&root, &components_dir, font_dirs, false, open_inputs)).await?;
    let dh = diff_host(diff, project, bin);
    let mut current = dh.current.lock().await;
    *current = None;
    dh.host.call(Request::Open(open)).await?;
    for (path, content) in overlays {
        dh.host.call(Request::SetFile { path, content: Some(content) }).await?;
    }
    let request = Request::ExportPdf(ExportPdf { out, standard, pages, inputs: Some(inputs), ident });
    let (pages, bytes) = match dh.host.call(request).await {
        Ok(Response::Exported { bytes, pages, .. }) => (pages, bytes),
        Ok(other) => return Err(AppError::engine(format!("Unexpected engine answer: {other:?}"))),
        Err(e) => return Err(AppError::from(e).with_detail("review export")),
    };
    Ok((pages, bytes))
}

#[cfg(test)]
mod tests;
