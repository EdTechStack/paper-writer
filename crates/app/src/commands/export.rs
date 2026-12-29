//! Issue 2 IPC contract, part 5: Export sheet (06A) and Export page (09A/09B).
//! Exports run in the background; progress and completion arrive as events.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppError, AppResult, ProjectId};

use crate::services::export as svc;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ExportFormat {
    /// "PDF for reading and sharing"
    Pdf,
    /// "PDF/A-2b for archiving"
    PdfA,
    /// "Source bundle .zip"
    Zip,
}

/// `[[export.presets]]` in `thesis.toml` (defaults written on first use).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ExportPresetDto {
    pub id: String,
    pub name: String,
    /// `{base}` already substituted ("… changes since v22 marked.").
    pub description: String,
    pub format: ExportFormat,
    /// Right-aligned mono tag: "PDF/A-2b", "PDF · diff v22", ".zip".
    pub tag: String,
    pub is_default: bool,
    /// Issue 4 (`last-milestone`); until then exported without marks.
    pub diff_against: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ExportRecordDto {
    pub id: String,
    /// `Thesis_v24.pdf`
    pub file_name: String,
    /// Absolute path.
    pub path: String,
    pub preset_id: String,
    pub preset_name: String,
    pub pages: Option<u32>,
    pub bytes: u64,
    /// "v24" (Issue 4), else `None`.
    pub version: Option<String>,
    /// RFC 3339.
    pub created_at: String,
    /// File still exists (else the row shows "Moved or deleted").
    pub exists: bool,
}

/// Page budget header (09A).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PageBudget {
    pub pages: u32,
    /// `thesis.toml page_limit`.
    pub limit: Option<u32>,
    pub words: u32,
    pub references: u32,
    pub chapters: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ExportOverview {
    /// Sheet title without extension ("When to Retrieve"; click to rename).
    pub title: String,
    /// Default file name without extension from the filename pattern, for an export that
    /// saves no milestone (`Thesis`).
    pub file_stem: String,
    /// The same for an export that becomes the next milestone (`Thesis_v25`).
    pub milestone_file_stem: String,
    pub presets: Vec<ExportPresetDto>,
    pub last_exports: Vec<ExportRecordDto>,
    pub budget: PageBudget,
    /// Absolute export folder.
    pub folder: String,
    /// "~/Thesis/Exports" style display path.
    pub folder_display: String,
    pub typst_version: String,
    /// Short component sha ("8f2c·91ab") of the installed engine.
    pub compiler_sha: Option<String>,
    /// "built from v24" (Issue 4) or "built from current draft".
    pub built_from: String,
    /// From the last export or a dry run.
    pub estimated_bytes: Option<u64>,
    /// Issue 4 capability `vcs.milestones` registered ("Save as milestone" row visible).
    pub milestones_available: bool,
    /// "v25" the milestone would be attached to (Issue 4).
    pub next_version: Option<String>,
    /// Issue 6b: why PDF/A can't be exported ("PDF/A needs pdfLaTeX or LuaLaTeX"); `None` = available.
    pub pdfa_blocked: Option<String>,
    /// LaTeX compiler label from `[engine.latex]` ("pdfLaTeX"); `None` for Typst.
    pub latex_compiler: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ExportOptions {
    pub preset_id: String,
    /// Overrides the preset's format (06A Format select).
    pub format: Option<ExportFormat>,
    /// Without extension; `None` = pattern default.
    pub file_name: Option<String>,
    /// Absolute folder; `None` = settings/default.
    pub folder: Option<String>,
    pub embed_fonts: bool,
    pub bookmarks: bool,
    /// "1-5, 8" (1-based); `None` = all.
    pub page_range: Option<String>,
    /// `roman` | `arabic` → `sys.inputs tw-front-numbering`.
    pub front_matter_numbering: Option<String>,
    /// `print` (black) | `screen` (accent) → `tw-link-color`.
    pub link_color: Option<String>,
    pub include_drafts: bool,
    /// Issue 4.
    pub save_milestone: bool,
    pub milestone_name: Option<String>,
    /// Issue 4: the milestone a review preset marks changes against ("v22");
    /// `None` = the preset's own base ("last-milestone").
    pub diff_base: Option<String>,
}

/// `export://progress`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "export://progress")]
pub struct ExportProgress {
    pub job_id: String,
    pub project_id: String,
    /// `compiling` | `writing` | `validating` | `zipping`
    pub phase: String,
    pub done: u32,
    pub total: u32,
}

/// `export://finished` (toast 09B, "Last exports" row with the green tint).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "export://finished")]
pub struct ExportFinished {
    pub job_id: String,
    pub project_id: String,
    pub record: Option<ExportRecordDto>,
    pub error: Option<AppError>,
    /// Toast meta: "PDF/A-2b validated · 42 pages".
    pub summary: Option<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn export_overview(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<ExportOverview> {
    svc::overview(&state, project_id).await
}

/// "Re-export from vNN": a milestone whose PDF is gone is rebuilt from the version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ReexportedPdf {
    pub version: u32,
    pub label: String,
    /// Absolute path of the new PDF.
    pub path: String,
    pub pages: u32,
}

#[tauri::command]
#[specta::specta]
pub async fn export_reexport_version(
    state: State<'_, AppState>,
    project_id: ProjectId,
    version: u32,
) -> AppResult<ReexportedPdf> {
    crate::services::diff::reexport_version(&state, project_id, version).await
}

/// One empty field in the export question. `from`/`to` are UTF-16 offsets in
/// `path` (the editor range to select for Go to First Field).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct EmptyField {
    pub name: String,
    pub path: String,
    pub from: u32,
    pub to: u32,
    pub line: u32,
}

/// What `export_run` did: started a background job, or asked about empty fields
/// before anything is written. A source bundle never asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ExportStart {
    Started { job_id: String },
    EmptyFields { fields: Vec<EmptyField> },
}

/// Starts a background export; returns the job id immediately, or the empty
/// fields that need an answer first (`confirm_empty_fields: true` = Export Anyway).
#[tauri::command]
#[specta::specta]
pub async fn export_run(
    state: State<'_, AppState>,
    project_id: ProjectId,
    options: ExportOptions,
    confirm_empty_fields: bool,
) -> AppResult<ExportStart> {
    svc::start(&state, project_id, options, confirm_empty_fields).await
}

/// Mark a preset as the project's default.
#[tauri::command]
#[specta::specta]
pub async fn export_set_default_preset(
    state: State<'_, AppState>,
    project_id: ProjectId,
    preset_id: String,
) -> AppResult<()> {
    svc::set_default_preset(&state, project_id, &preset_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn export_reveal(path: String) -> AppResult<()> {
    tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|e| {
        AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER)).with_detail(e.to_string())
    })
}

#[tauri::command]
#[specta::specta]
pub async fn export_open(path: String) -> AppResult<()> {
    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| AppError::internal("Could not open the file").with_detail(e.to_string()))
}
