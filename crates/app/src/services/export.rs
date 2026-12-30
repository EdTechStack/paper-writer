//! Export (06A/09A/09B): presets in `thesis.toml` (`[[export.presets]]`,
//! defaults when absent), background jobs through the project's engine
//! (`WriteSession::engine`), the source bundle zip, the persisted
//! `exports/.index.json` ("Last exports") and [`ExportHooks`] for Issue 4.

use std::collections::BTreeMap;
use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use engine_host::{PageRange, PdfStandard, Request, Response};
use serde::{Deserialize, Serialize};
use tw_core::project::{
    EngineKind, ExportPreset, LatexCompiler, LatexSpec, Manifest, ManifestChange, PresetFormat, ProjectKind,
};
use tw_core::settings::ExportSettings;
use tw_core::{AppError, AppResult, ProjectId, product};

use crate::commands::export::{
    ExportFinished, ExportFormat, ExportOptions, ExportOverview, ExportPresetDto, ExportProgress, ExportRecordDto,
    ExportStart, PageBudget,
};
use crate::events::WriteEvent;
use crate::services::write::WriteSession;
use crate::state::{AppState, Notifier};

/// What the hooks get instead of `AppState` (exports run in background jobs).
#[derive(Clone)]
pub struct HookCtx {
    /// Project id, root, store, notifier, commit author.
    pub vcs: crate::services::vcs::Ctx,
    pub state: Arc<crate::services::vcs::VcsState>,
    /// Commit `before_export` autosaved: the PDF is built from exactly this one
    /// (a milestone saved after the export must tag it, not a later HEAD).
    pub prepared_commit: Arc<std::sync::Mutex<Option<String>>>,
}

impl HookCtx {
    pub fn new(state: &AppState, project_id: ProjectId, root: &Path) -> Self {
        Self {
            vcs: crate::services::vcs::Ctx::with_root(state, project_id, root.to_path_buf()),
            state: state.vcs.clone(),
            prepared_commit: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    pub fn root(&self) -> &Path {
        &self.vcs.root
    }
}

/// Issue 4 plugs in here (save a version on export, milestones, review diff).
/// All methods are blocking (git); call them from `services::blocking`.
pub trait ExportHooks: Send + Sync {
    /// Before exporting (buffers flushed): autosave every area, so the PDF
    /// corresponds to a history point. Returns the Writing label it was built from.
    fn before_export(&self, ctx: &HookCtx, preset_name: &str, milestone: bool) -> Option<String> {
        let _ = (ctx, preset_name, milestone);
        None
    }
    /// After a successful export: tag `milestone/vNN` with the PDF (path/sha/pages) when requested.
    fn after_export(&self, ctx: &HookCtx, record: &ExportRecordDto, milestone: Option<&str>) {
        let _ = (ctx, record, milestone);
    }
    /// Typst source with diff markup against `base` for the "Supervisor review"
    /// preset, as (path, new text) overlays; `None` = no marks.
    fn review_diff(&self, ctx: &HookCtx, base: &str) -> Option<Vec<(String, String)>> {
        let _ = (ctx, base);
        None
    }
    /// Number of the milestone this export becomes (`{version}` in the filename
    /// pattern, "v25"); `None` = the project has no history yet.
    fn next_version(&self, ctx: &HookCtx) -> Option<u32> {
        let _ = ctx;
        None
    }
    /// Resolve a preset's `diff_against` (`last-milestone`) to a version label ("v22").
    fn diff_base(&self, ctx: &HookCtx, diff_against: &str) -> Option<String> {
        let _ = (ctx, diff_against);
        None
    }
    /// "built from v24.3" (the latest Writing label); `None` = no history.
    fn built_from(&self, ctx: &HookCtx) -> Option<String> {
        let _ = ctx;
        None
    }
    /// Capability `vcs.milestones` ("Save as milestone" row).
    fn milestones_available(&self, ctx: &HookCtx) -> bool {
        let _ = ctx;
        false
    }
}

/// No hooks (tests).
pub struct NoHooks;
impl ExportHooks for NoHooks {}

/// The active hooks: Issue 4 versioning (version on export, milestones, review diff).
pub fn hooks() -> &'static dyn ExportHooks {
    &crate::services::vcs::export_hooks::VersioningHooks
}

/// `exports/` inside the project (gitignored) holds the default folder and the index.
pub const EXPORTS_DIR: &str = "exports";
pub const INDEX_FILE: &str = "exports/.index.json";
/// Keep the index bounded.
const MAX_RECORDS: usize = 50;

// ── Index ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportIndex {
    pub schema: u32,
    /// Newest first.
    pub records: Vec<ExportRecord>,
}

impl Default for ExportIndex {
    fn default() -> Self {
        Self { schema: 1, records: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportRecord {
    pub id: String,
    pub file_name: String,
    /// Absolute path.
    pub path: PathBuf,
    pub preset_id: String,
    pub preset_name: String,
    #[serde(default)]
    pub pages: Option<u32>,
    pub bytes: u64,
    #[serde(default)]
    pub version: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl ExportRecord {
    pub fn dto(&self) -> ExportRecordDto {
        ExportRecordDto {
            id: self.id.clone(),
            file_name: self.file_name.clone(),
            path: self.path.display().to_string(),
            preset_id: self.preset_id.clone(),
            preset_name: self.preset_name.clone(),
            pages: self.pages,
            bytes: self.bytes,
            version: self.version.clone(),
            created_at: self.created_at.to_rfc3339(),
            exists: self.path.is_file(),
        }
    }
}

impl ExportIndex {
    pub fn load(project_root: &Path) -> Self {
        match std::fs::read(project_root.join(INDEX_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                tracing::warn!(error = %e, "invalid exports/.index.json; starting fresh");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, project_root: &Path) -> AppResult<()> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| AppError::internal(e.to_string()))?;
        tw_core::fsutil::write_atomic(&project_root.join(INDEX_FILE), &json)?;
        Ok(())
    }

    /// Add a record (newest first); a re-export to the same path replaces the old row.
    pub fn push(&mut self, record: ExportRecord) {
        self.records.retain(|r| r.path != record.path);
        self.records.insert(0, record);
        self.records.truncate(MAX_RECORDS);
    }
}

// ── Presets, names, folders ─────────────────────────────────────────────────

fn read_manifest(root: &Path) -> AppResult<Manifest> {
    tw_core::project::read_manifest(root)
}

/// Format of a preset (PDF with `standard = "pdf/a-2b"` → PDF/A).
pub fn preset_format(p: &ExportPreset) -> ExportFormat {
    match p.format {
        PresetFormat::Zip => ExportFormat::Zip,
        PresetFormat::Pdf if p.standard.as_deref().and_then(PdfStandard::parse).is_some() => ExportFormat::PdfA,
        PresetFormat::Pdf => ExportFormat::Pdf,
    }
}

/// The preset's description keeps `{base}`: the view that knows the chosen milestone
/// resolves it (09A follows the dropdown, not the preset's default).
fn preset_dto(p: &ExportPreset, base: Option<&str>) -> ExportPresetDto {
    let format = preset_format(p);
    let tag = match format {
        ExportFormat::PdfA => "PDF/A-2b".to_string(),
        ExportFormat::Zip => ".zip".to_string(),
        ExportFormat::Pdf => match (&p.diff_against, base) {
            (Some(_), Some(b)) => format!("PDF · diff {b}"),
            _ => "PDF".to_string(),
        },
    };
    ExportPresetDto {
        id: p.id.clone(),
        name: p.name.clone(),
        description: p.description.clone().unwrap_or_default(),
        format,
        tag,
        is_default: p.default,
        diff_against: p.diff_against.clone(),
    }
}

/// `{short}` in the filename pattern: what the document is ("Thesis_v24.pdf").
pub fn short_name(kind: ProjectKind) -> &'static str {
    match kind {
        ProjectKind::MastersThesis | ProjectKind::BachelorsThesis | ProjectKind::PhdDissertation => "Thesis",
        ProjectKind::Expose => "Expose",
        ProjectKind::Paper => "Paper",
        ProjectKind::SeminarReport => "Report",
    }
}

/// Expand the filename pattern (`{short}_v{version}{-preset}`, `{date}`).
/// Without a version the `v{version}` part and its separator are dropped.
/// `preset` is `None` for the default preset (no suffix).
pub fn file_stem(pattern: &str, short: &str, version: Option<u32>, preset: Option<&str>, date: &str) -> String {
    let mut s = pattern.to_string();
    match version {
        Some(v) => s = s.replace("{version}", &v.to_string()),
        None => {
            for sep in ["_v{version}", "-v{version}", " v{version}", ".v{version}", "v{version}", "{version}"] {
                s = s.replace(sep, "");
            }
        }
    }
    s = s
        .replace("{short}", short)
        .replace("{-preset}", &preset.map(|p| format!("-{p}")).unwrap_or_default())
        .replace("{preset}", preset.unwrap_or(""))
        .replace("{date}", date);
    let s: String = s.chars().map(|c| if matches!(c, '/' | ':' | '\\') || c.is_control() { '-' } else { c }).collect();
    let s = s.trim().trim_matches(['.', '-', '_']).to_string();
    if s.is_empty() { short.to_string() } else { s }
}

/// The export folder: `Settings.export.folder`, else `<project>/exports`.
pub fn export_folder(settings: &ExportSettings, project_root: &Path) -> PathBuf {
    settings.folder.clone().unwrap_or_else(|| project_root.join(EXPORTS_DIR))
}

/// Sheet title: the part of the project title before the first colon.
fn sheet_title(title: &str) -> String {
    title.split(':').next().unwrap_or(title).trim().to_string()
}

/// "8f2c…91ab" style: first and last four hex digits.
pub fn short_sha(sha: &str) -> Option<String> {
    (sha.len() >= 8).then(|| format!("{}·{}", &sha[..4], &sha[sha.len() - 4..]))
}

/// "1-5, 8, 12-" (1-based) → engine page ranges.
pub fn parse_page_range(s: &str) -> AppResult<Option<Vec<PageRange>>> {
    let bad = || AppError::invalid("Page ranges look like 1-5, 8").with_detail(s.to_string());
    let mut out = Vec::new();
    for part in s.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once(['-', '–']) {
            Some((a, b)) => (a.trim(), Some(b.trim())),
            None => (part, None),
        };
        let start: u32 = a.parse().map_err(|_| bad())?;
        let end = match b {
            None => Some(start),
            Some("") => None,
            Some(b) => Some(b.parse::<u32>().map_err(|_| bad())?),
        };
        if start == 0 || end.is_some_and(|e| e < start) {
            return Err(bad());
        }
        out.push(PageRange { start, end });
    }
    Ok((!out.is_empty()).then_some(out))
}

/// Why PDF/A is unavailable for this project (`None` = available).
pub fn pdfa_blocked(m: &Manifest) -> Option<String> {
    (m.engine.kind == EngineKind::Latex
        && m.engine.latex.as_ref().is_some_and(|s| s.compiler == LatexCompiler::Xelatex))
    .then(|| "PDF/A needs pdfLaTeX or LuaLaTeX".to_string())
}

/// 09A: the milestone dropdown overrides the preset's own base ("last-milestone").
fn review_against<'a>(diff_base: Option<&'a str>, preset: &'a ExportPreset) -> Option<&'a str> {
    diff_base.or(preset.diff_against.as_deref())
}

// ── Overview ────────────────────────────────────────────────────────────────

pub async fn overview(state: &AppState, project_id: ProjectId) -> AppResult<ExportOverview> {
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();
    let m = read_manifest(&root)?;
    let settings = state.settings().export;
    let marked = m.export.project_default();
    let mut presets = m.export.effective_presets();
    // One truth for the Export page: the overview marks the chosen default (project mark,
    // else Settings › Export, else the first preset). Settings › Writing still reads the
    // project's own mark from project settings (`marked`), which this never writes.
    let chosen_id = marked
        .clone()
        .or_else(|| {
            settings.default_preset.as_deref().filter(|id| presets.iter().any(|p| p.id == *id)).map(str::to_string)
        })
        .unwrap_or_else(|| presets[0].id.clone());
    for p in &mut presets {
        p.default = p.id == chosen_id;
    }
    let hook_ctx = HookCtx::new(state, project_id, &root);
    let diff_against = presets.iter().find_map(|p| p.diff_against.clone());
    let (base, version, built_from, milestones_available) = crate::services::blocking(move || {
        let h = hooks();
        Ok((
            diff_against.and_then(|d| h.diff_base(&hook_ctx, &d)),
            h.next_version(&hook_ctx),
            h.built_from(&hook_ctx),
            h.milestones_available(&hook_ctx),
        ))
    })
    .await?;
    let default = presets.iter().find(|p| p.id == chosen_id).cloned().unwrap_or_else(|| presets[0].clone());
    let date = state.now().format("%Y-%m-%d").to_string();
    let stem = |version| file_stem(&settings.filename_pattern, short_name(m.kind), version, None, &date);
    let index = ExportIndex::load(&root);
    let estimated_bytes = index.records.iter().find(|r| r.preset_id == default.id).map(|r| r.bytes);
    let folder = export_folder(&settings, &root);
    let compiler_sha =
        state.components.installed().get("typst-engine", &m.engine.version).and_then(|c| short_sha(&c.sha256));
    Ok(ExportOverview {
        title: sheet_title(&m.title),
        file_stem: stem(None),
        milestone_file_stem: stem(version),
        presets: presets.iter().map(|p| preset_dto(p, base.as_deref())).collect(),
        last_exports: index.records.iter().map(ExportRecord::dto).collect(),
        budget: budget(state, &session, &m).await,
        folder_display: tw_core::paths::display(&folder),
        folder: folder.display().to_string(),
        typst_version: m.engine.version.clone(),
        compiler_sha,
        built_from: built_from.unwrap_or_else(|| "built from current draft".into()),
        estimated_bytes,
        milestones_available,
        next_version: version.map(|v| format!("v{v}")),
        pdfa_blocked: pdfa_blocked(&m),
        latex_compiler: m
            .engine
            .latex
            .filter(|_| m.engine.kind == EngineKind::Latex)
            .map(|l| l.compiler.label().to_string()),
    })
}

/// Page budget from the engine's `DocumentInfo` (falls back to the registry's
/// last known counts when the engine isn't available).
async fn budget(state: &AppState, session: &Arc<WriteSession>, m: &Manifest) -> PageBudget {
    let chapters = m.outline.chapters.len() as u32;
    match crate::services::write::document_info(state, session.project_id).await {
        Ok(info) => PageBudget {
            pages: info.page_count,
            limit: m.page_limit,
            words: info.body_words,
            references: info.cited_keys.len() as u32,
            chapters: if chapters > 0 {
                chapters
            } else {
                info.headings.iter().filter(|h| h.level == 1 && h.number.is_some()).count() as u32
            },
        },
        Err(e) => {
            tracing::debug!(error = %e, "export budget without engine");
            let summary = state.store.require_project(session.project_id).ok();
            PageBudget {
                pages: summary.as_ref().and_then(|s| s.page_count).unwrap_or(0),
                limit: m.page_limit,
                words: summary.as_ref().and_then(|s| s.word_count).unwrap_or(0),
                references: 0,
                chapters,
            }
        }
    }
}

// ── Running an export ───────────────────────────────────────────────────────

/// Everything the background job needs (owned).
struct Job {
    id: String,
    session: Arc<WriteSession>,
    notifier: Arc<dyn Notifier>,
    preset: ExportPreset,
    format: ExportFormat,
    out: PathBuf,
    inputs: BTreeMap<String, String>,
    pages: Option<Vec<PageRange>>,
    open_after: bool,
    created_at: DateTime<Utc>,
    /// Issue 4: versioning hooks context, milestone name.
    hook: HookCtx,
    milestone: Option<String>,
    /// Issue 4 (09A): milestone the Supervisor review marks changes against.
    diff_base: Option<String>,
    // Issue 4 diffmark: the Supervisor review path compiles through a diff host.
    diff: Arc<crate::services::diff::DiffState>,
    components_dir: PathBuf,
    font_dirs: Vec<PathBuf>,
    engine_version: String,
    /// `[engine.latex]` for the LaTeX export path (`None` = Typst).
    latex: Option<LatexSpec>,
    /// Settings › LaTeX own installation (LaTeX review builds use the editor's TeX).
    tex_system: Option<PathBuf>,
}

pub async fn run(state: &AppState, project_id: ProjectId, options: ExportOptions) -> AppResult<String> {
    let job = prepare(state, project_id, options)?;
    let id = job.id.clone();
    crate::services::write::spawn(async move { job.run().await });
    Ok(id)
}

/// Export with the empty-field rule: a PDF waits for the question until
/// `confirm_empty_fields` is true; a source bundle starts directly. The check
/// reads the open buffers, so unsaved typing is what gets exported and asked about.
pub async fn start(
    state: &AppState,
    project_id: ProjectId,
    options: ExportOptions,
    confirm_empty_fields: bool,
) -> AppResult<ExportStart> {
    let job = prepare(state, project_id, options)?;
    if job.format != ExportFormat::Zip && !confirm_empty_fields {
        let ctx = job.session.project_warning_context().await;
        let fields = crate::services::unfilled::empty_fields(&ctx);
        if !fields.is_empty() {
            return Ok(ExportStart::EmptyFields { fields });
        }
    }
    let id = job.id.clone();
    crate::services::write::spawn(async move { job.run().await });
    Ok(ExportStart::Started { job_id: id })
}

fn prepare(state: &AppState, project_id: ProjectId, o: ExportOptions) -> AppResult<Job> {
    let session = state.write.get(state, project_id)?;
    let root = session.root().to_path_buf();
    let m = read_manifest(&root)?;
    let settings = state.settings().export;
    let effective = m.export.effective_presets();
    let marked = m.export.project_default();
    let chosen_id = marked
        .or_else(|| {
            settings.default_preset.as_deref().filter(|id| effective.iter().any(|p| p.id == *id)).map(str::to_string)
        })
        .unwrap_or_else(|| effective[0].id.clone());
    let preset = effective
        .into_iter()
        .find(|p| p.id == o.preset_id)
        .ok_or_else(|| AppError::not_found(format!("No export preset {}", o.preset_id)))?;
    let format = o.format.unwrap_or_else(|| preset_format(&preset));
    if format == ExportFormat::PdfA
        && let Some(reason) = pdfa_blocked(&m)
    {
        return Err(AppError::invalid(reason));
    }
    let hook = HookCtx::new(state, project_id, &root);
    let milestone = o.save_milestone.then(|| {
        o.milestone_name.clone().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or(preset.name.clone())
    });
    // A `{version}` in the filename only when this export saves a milestone.
    let version = milestone.is_some().then(|| hooks().next_version(&hook)).flatten();
    let stem = match o.file_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(name) => file_stem(name, short_name(m.kind), version, None, ""),
        None => {
            let suffix = (preset.id != chosen_id).then_some(preset.id.as_str());
            let date = state.now().format("%Y-%m-%d").to_string();
            file_stem(&settings.filename_pattern, short_name(m.kind), version, suffix, &date)
        }
    };
    let ext = if format == ExportFormat::Zip { "zip" } else { "pdf" };
    let stem = stem.strip_suffix(&format!(".{ext}")).unwrap_or(&stem).to_string();
    let folder = o.folder.map(PathBuf::from).unwrap_or_else(|| export_folder(&settings, &root));
    let mut inputs = engine_host::default_inputs();
    inputs.extend(preset.inputs.clone());
    match o.link_color.as_deref() {
        Some("print") | Some("black") => {
            inputs.insert("tw-link-color".into(), "black".into());
        }
        Some("screen") | Some("accent") => {
            inputs.insert("tw-link-color".into(), "accent".into());
        }
        _ => {}
    }
    if let Some(n) = o.front_matter_numbering.as_deref().filter(|n| matches!(*n, "roman" | "arabic")) {
        inputs.insert("tw-front-numbering".into(), n.into());
    }
    // `embed_fonts` / `bookmarks`: Typst always embeds (subsetted) fonts and writes
    // bookmarks from the headings; `include_drafts` has no template hook yet.
    Ok(Job {
        id: ulid::Ulid::new().to_string(),
        session,
        notifier: state.notifier(),
        preset,
        format,
        out: folder.join(format!("{stem}.{ext}")),
        inputs,
        pages: o.page_range.as_deref().map(parse_page_range).transpose()?.flatten(),
        open_after: settings.open_after_export,
        created_at: state.now(),
        hook,
        milestone,
        diff_base: o.diff_base,
        diff: state.diff.clone(),
        components_dir: state.components.components_dir().to_path_buf(),
        font_dirs: crate::services::fonts::project_font_dirs(&state.components, &root),
        engine_version: m.engine.version.clone(),
        latex: if m.engine.kind == EngineKind::Latex { m.engine.latex } else { None },
        tex_system: state.settings().latex.use_system,
    })
}

impl Job {
    fn progress(&self, phase: &str, done: u32, total: u32) {
        self.notifier.write_event(WriteEvent::ExportProgress(ExportProgress {
            job_id: self.id.clone(),
            project_id: self.session.project_id.to_string(),
            phase: phase.into(),
            done,
            total,
        }));
    }

    async fn run(self) {
        let result = self.export().await;
        let root = self.session.root().to_path_buf();
        let finished = match result {
            Ok((record, summary)) => {
                let mut index = ExportIndex::load(&root);
                index.push(record.clone());
                if let Err(e) = index.save(&root) {
                    tracing::warn!(error = %e, "could not write exports/.index.json");
                }
                let dto = record.dto();
                let (hook, d, milestone) = (self.hook.clone(), dto.clone(), self.milestone.clone());
                let _ = crate::services::blocking(move || {
                    hooks().after_export(&hook, &d, milestone.as_deref());
                    Ok(())
                })
                .await;
                if self.open_after
                    && let Err(e) = tauri_plugin_opener::open_path(&record.path, None::<&str>)
                {
                    tracing::warn!(error = %e, "could not open the export");
                }
                tracing::info!(path = %record.path.display(), bytes = record.bytes, "export finished");
                ExportFinished {
                    job_id: self.id.clone(),
                    project_id: self.session.project_id.to_string(),
                    record: Some(dto),
                    error: None,
                    summary: Some(summary),
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "export failed");
                ExportFinished {
                    job_id: self.id.clone(),
                    project_id: self.session.project_id.to_string(),
                    record: None,
                    error: Some(e),
                    summary: None,
                }
            }
        };
        self.notifier.write_event(WriteEvent::ExportFinished(finished));
    }

    /// Compile the marked review tree through the diff service; `None` = the
    /// caller falls back to the unmarked editor export (an export never dies
    /// because marks could not be made).
    async fn export_marked(
        &self,
        overlays: Vec<(String, String)>,
        standard: Option<PdfStandard>,
    ) -> Option<(u32, u64)> {
        let bin = engine_host::engine_binary_path(&self.components_dir, &self.engine_version);
        let req = crate::services::diff::ReviewExport {
            out: self.out.clone(),
            standard,
            pages: self.pages.clone(),
            inputs: self.inputs.clone(),
            ident: Some(self.session.project_id.to_string()),
        };
        let root = self.session.root().to_path_buf();
        match crate::services::diff::export_review(
            &self.diff,
            self.session.project_id,
            bin,
            root,
            self.components_dir.clone(),
            self.font_dirs.clone(),
            overlays,
            req,
        )
        .await
        {
            Ok(x) => Some(x),
            Err(e) => {
                tracing::warn!(error = %e, "review export failed; exporting without marks");
                None
            }
        }
    }

    /// LaTeX Supervisor review: latexdiff `base` → now, compiled with the project's
    /// compiler. `None` = fall back to the unmarked export, like the Typst path.
    async fn export_marked_latex(
        &self,
        base: &str,
        spec: LatexSpec,
        standard: Option<PdfStandard>,
    ) -> Option<(u32, u64)> {
        let latex = crate::services::diff::LatexReview {
            root: self.session.root().to_path_buf(),
            engine_version: self.engine_version.clone(),
            spec,
            components_dir: self.components_dir.clone(),
            tex_system: self.tex_system.clone(),
            font_dirs: self.font_dirs.clone(),
        };
        let req = crate::services::diff::ReviewExport {
            out: self.out.clone(),
            standard,
            pages: self.pages.clone(),
            inputs: self.inputs.clone(),
            ident: Some(self.session.project_id.to_string()),
        };
        match crate::services::diff::export_review_latex_at(latex, base, req).await {
            Ok(x) => Some(x),
            Err(e) => {
                tracing::warn!(error = %e, "LaTeX review export failed; exporting without marks");
                None
            }
        }
    }

    async fn export(&self) -> AppResult<(ExportRecord, String)> {
        if let Some(dir) = self.out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        self.session.flush().await?;
        // Issue 4: the PDF corresponds to a history point (all areas autosaved first).
        let (hook, preset, ms) = (self.hook.clone(), self.preset.name.clone(), self.milestone.is_some());
        let built_from = crate::services::blocking(move || Ok(hooks().before_export(&hook, &preset, ms))).await?;
        // Record the Writing label ("v24.3"); the sheet copy adds "built from".
        let version = built_from.as_deref().and_then(|s| s.strip_prefix("built from ")).map(str::to_string);
        // Issue 4 diffmark: a "Supervisor review" preset marks changes since its base
        // and compiles through a diff host (never through the editor's engine).
        // LaTeX marks with latexdiff against `base`; Typst gets marked overlays from diffmark.
        let review_base = match review_against(self.diff_base.as_deref(), &self.preset) {
            Some(against) => {
                let (hook, against) = (self.hook.clone(), against.to_string());
                crate::services::blocking(move || Ok(hooks().diff_base(&hook, &against))).await?
            }
            None => None,
        };
        let review = match (&review_base, self.latex) {
            (Some(base), None) => {
                let (hook, base) = (self.hook.clone(), base.clone());
                crate::services::blocking(move || Ok(hooks().review_diff(&hook, &base))).await?
            }
            _ => None,
        };
        let (pages, bytes, summary) = if self.format == ExportFormat::Zip {
            let session = self.session.clone();
            let out = self.out.clone();
            let notifier = self.notifier.clone();
            let (id, project) = (self.id.clone(), self.session.project_id.to_string());
            let latex = self.latex;
            let (files, bytes) = crate::services::blocking(move || {
                let progress = &mut |done: u32, total: u32| {
                    if done == total || done.is_multiple_of(25) {
                        notifier.write_event(WriteEvent::ExportProgress(ExportProgress {
                            job_id: id.clone(),
                            project_id: project.clone(),
                            phase: "zipping".into(),
                            done,
                            total,
                        }));
                    }
                };
                match latex {
                    Some(spec) => write_latex_source_bundle(session.root(), &out, spec, progress),
                    None => write_source_bundle(session.root(), &out, progress),
                }
            })
            .await?;
            (None, bytes, format!("{files} files · {}", human_size(bytes)))
        } else {
            let total = self.session.last_compile().await.map(|c| c.page_count).unwrap_or(0);
            self.progress("compiling", 0, total);
            let standard = (self.format == ExportFormat::PdfA).then_some(PdfStandard::A2b);
            let marked = match (review, &review_base, self.latex) {
                (Some(overlays), _, None) => self.export_marked(overlays, standard).await,
                (_, Some(base), Some(spec)) => self.export_marked_latex(base, spec, standard).await,
                _ => None,
            };
            let (pages, bytes) = match marked {
                Some(x) => x,
                None => {
                    let host = self.session.engine().await?;
                    let request = Request::ExportPdf(engine_host::ExportPdf {
                        out: self.out.clone(),
                        standard,
                        pages: self.pages.clone(),
                        inputs: Some(self.inputs.clone()),
                        ident: Some(self.session.project_id.to_string()),
                    });
                    match host.call(request).await {
                        Ok(Response::Exported { bytes, pages, .. }) => (pages, bytes),
                        Ok(other) => return Err(AppError::engine(format!("Unexpected engine answer: {other:?}"))),
                        Err(e) => {
                            return Err(AppError::from(e).with_detail(format!("export to {}", self.out.display())));
                        }
                    }
                }
            };
            self.progress("writing", pages, pages);
            let summary = match standard {
                Some(_) => format!("PDF/A-2b validated · {pages} pages"),
                None => format!("{pages} pages · {}", human_size(bytes)),
            };
            (Some(pages), bytes, summary)
        };
        let record = ExportRecord {
            id: self.id.clone(),
            file_name: self.out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            path: self.out.clone(),
            preset_id: self.preset.id.clone(),
            preset_name: self.preset.name.clone(),
            pages,
            bytes,
            version,
            created_at: self.created_at,
        };
        Ok((record, summary))
    }
}

/// "2.4 MB" (decimal units, like Finder).
pub fn human_size(bytes: u64) -> String {
    match bytes {
        b if b >= 1_000_000 => format!("{:.1} MB", b as f64 / 1e6),
        b if b >= 1_000 => format!("{} KB", (b as f64 / 1e3).round() as u64),
        b => format!("{b} bytes"),
    }
}

// ── Source bundle ───────────────────────────────────────────────────────────

/// Folders never bundled (exports, caches, git internals).
const BUNDLE_SKIP: [&str; 4] = [".git", "exports", ".thesis", "node_modules"];

/// Project files for the source bundle: everything git would track (tracked or
/// untracked-but-not-ignored); without a repository all files except
/// `exports/`, `.thesis/`. Sorted, project-relative with `/`.
pub fn bundle_files(root: &Path) -> AppResult<Vec<String>> {
    let repo = git2::Repository::open(root).ok();
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        for e in std::fs::read_dir(root.join(&rel_dir))?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let rel = rel_dir.join(&name);
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if rel_dir.as_os_str().is_empty() && BUNDLE_SKIP.contains(&name.as_str()) {
                continue;
            }
            if name == ".DS_Store" {
                continue;
            }
            if let Some(repo) = &repo
                && repo.is_path_ignored(&rel).unwrap_or(false)
            {
                continue;
            }
            if is_dir {
                stack.push(rel);
            } else if e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Stream the project's source files into a zip at `out` (entries under the
/// project folder name). Returns (files, bytes of the zip).
pub fn write_source_bundle(root: &Path, out: &Path, progress: &mut dyn FnMut(u32, u32)) -> AppResult<(u32, u64)> {
    let files = bundle_files(root)?;
    let prefix = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "thesis".into());
    let tmp = out.with_extension("zip.part");
    let zip_err = |e: zip::result::ZipError| AppError::internal("Could not write the zip").with_detail(e.to_string());
    let result = (|| -> AppResult<u64> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        let total = files.len() as u32;
        for (i, rel) in files.iter().enumerate() {
            zip.start_file(format!("{prefix}/{rel}"), opts).map_err(zip_err)?;
            let mut f = std::fs::File::open(root.join(rel))?;
            std::io::copy(&mut f, &mut zip)?;
            progress(i as u32 + 1, total);
        }
        let mut file = zip.finish().map_err(zip_err)?;
        file.flush()?;
        Ok(file.stream_position()?)
    })();
    match result {
        Ok(bytes) => {
            tw_core::fsutil::rename(&tmp, out)?;
            Ok((files.len() as u32, bytes))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// LaTeX files that never belong in an "Overleaf-ready" source zip.
const LATEX_SKIP_EXT: [&str; 14] =
    ["aux", "log", "out", "toc", "lof", "lot", "bbl", "blg", "bcf", "run", "synctex", "fdb_latexmk", "fls", "xdv"];

fn is_latex_build_product(path: &str) -> bool {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if path.ends_with(".run.xml") || path.ends_with(".synctex.gz") {
        return true;
    }
    LATEX_SKIP_EXT.contains(&ext.as_str())
}

/// Source files of a LaTeX project for the Overleaf zip: no build products,
/// `.thesis/`, `exports/`, `.git/` or `library/pdf/`.
pub fn latex_bundle_files(root: &Path) -> AppResult<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        for e in std::fs::read_dir(root.join(&rel_dir))?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let rel = rel_dir.join(&name);
            let first = rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("");
            if rel_dir.as_os_str().is_empty() && BUNDLE_SKIP.contains(&name.as_str()) {
                continue;
            }
            if name == ".DS_Store" || (first == "library" && rel.starts_with("library/pdf")) {
                continue;
            }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                stack.push(rel);
            } else if e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if !is_latex_build_product(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// `latexmkrc` for Overleaf: the project's compiler and bibliography tool.
pub fn latexmkrc(spec: LatexSpec) -> String {
    let (mode, command) = match spec.compiler {
        LatexCompiler::Pdflatex => (1, "$pdflatex = 'pdflatex -interaction=nonstopmode -synctex=1 %O %S';"),
        LatexCompiler::Xelatex => (5, "$xelatex = 'xelatex -interaction=nonstopmode -synctex=1 %O %S';"),
        LatexCompiler::Lualatex => (4, "$lualatex = 'lualatex -interaction=nonstopmode -synctex=1 %O %S';"),
    };
    format!(
        "# Written by {} ({})\n$pdf_mode = {mode};\n{command}\n$bibtex_use = 2;\n$max_repeat = 5;\n",
        product::NAME,
        spec.compiler.label()
    )
}

/// Stream a LaTeX project into an Overleaf-ready zip (entries under the project
/// folder name). Adds `latexmkrc` with the pinned compiler.
pub fn write_latex_source_bundle(
    root: &Path,
    out: &Path,
    spec: LatexSpec,
    progress: &mut dyn FnMut(u32, u32),
) -> AppResult<(u32, u64)> {
    let files = latex_bundle_files(root)?;
    let prefix = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "thesis".into());
    let tmp = out.with_extension("zip.part");
    let zip_err = |e: zip::result::ZipError| AppError::internal("Could not write the zip").with_detail(e.to_string());
    let total = files.len() as u32 + 1;
    let result = (|| -> AppResult<u64> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&tmp)?);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for (i, rel) in files.iter().enumerate() {
            zip.start_file(format!("{prefix}/{rel}"), opts).map_err(zip_err)?;
            let mut f = std::fs::File::open(root.join(rel))?;
            std::io::copy(&mut f, &mut zip)?;
            progress(i as u32 + 1, total);
        }
        zip.start_file(format!("{prefix}/latexmkrc"), opts).map_err(zip_err)?;
        zip.write_all(latexmkrc(spec).as_bytes())?;
        progress(total, total);
        let mut file = zip.finish().map_err(zip_err)?;
        file.flush()?;
        Ok(file.stream_position()?)
    })();
    match result {
        Ok(bytes) => {
            tw_core::fsutil::rename(&tmp, out)?;
            Ok((total, bytes))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// ── Presets ─────────────────────────────────────────────────────────────────

pub async fn set_default_preset(state: &AppState, project_id: ProjectId, preset_id: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    set_default_preset_in(session.root(), preset_id)
}

/// Mark `preset_id` as the project's default export (Issue 13 §4): writes the
/// effective presets the first time and keeps comments/unknown keys via the
/// shared manifest edit path.
pub fn set_default_preset_in(root: &Path, preset_id: &str) -> AppResult<()> {
    tw_core::project::edit_manifest(root, &ManifestChange::DefaultPreset(Some(preset_id.to_string())))?;
    Ok(())
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
