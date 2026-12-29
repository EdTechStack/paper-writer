//! Issue 2 IPC contract, part 2: compile results, preview, jumps, IDE features,
//! diagnostics with quick fixes, compiler versions. Conventions: see `commands::write`.
//!
//! Preview pages are images at `twpreview://<project-id>/<page>.svg?h=<hash>`
//! (0-based page, immutable by hash; Windows: `http://twpreview.localhost/…`).
//! The response is SVG, or PNG (`Content-Type` tells) for very heavy pages.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppError, AppResult, ProjectId};

use crate::services::write as svc;
use crate::state::AppState;

/// `engine://compiled`: emitted after every compile of an open project
/// (results for stale revs are not emitted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "engine://compiled")]
pub struct CompileEvent {
    pub project_id: String,
    /// Highest file rev included, summed over files (monotonic per session).
    pub rev: u64,
    pub ok: bool,
    pub duration_ms: u32,
    /// Pages shown in the preview: this build's, or the last successful build's when `!ok`.
    pub pages: Vec<PageInfo>,
    pub diagnostics: Vec<DiagnosticDto>,
    pub errors: u32,
    pub warnings: u32,
    /// `true` when `pages` come from an earlier successful build (03E chip).
    pub stale: bool,
    /// RFC 3339 time of the build `pages` come from ("· 2 min ago").
    pub built_at: Option<String>,
    /// Status bar "Compiled with <label> in 0.9 s": "LuaLaTeX", "pdfLaTeX", "Typst 0.15.1".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub engine_label: Option<String>,
}

/// `engine://project-warnings`: warnings from project checks (empty fields),
/// separate from compiler diagnostics. Emitted after typing, after a compile
/// when it changed, and on `write_open`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "engine://project-warnings")]
pub struct ProjectWarningsEvent {
    pub project_id: String,
    /// Edit generation these warnings were computed for.
    pub seq: u64,
    pub warnings: Vec<DiagnosticDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PageInfo {
    /// 32-char hex content hash; part of the `twpreview://` URL.
    pub hash: String,
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DiagSeverity {
    Error,
    Warning,
}

/// A diagnostic, humanized (`diagnostics::humanize`) and with quick fixes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DiagnosticDto {
    /// Stable within one compile event.
    pub id: String,
    pub severity: DiagSeverity,
    /// Friendly title: "Unknown citation key corrigan2024sirg".
    pub title: String,
    /// Friendly body text before the suggestion ("Did you mean").
    pub body: Option<String>,
    /// Rendered in accent mono after `body` ("@corrigan2024segmentlevel") followed by "?".
    pub suggestion: Option<String>,
    /// Original Typst message (shown under "Details").
    pub message: String,
    pub hints: Vec<String>,
    /// `None` for diagnostics without a project location (package-internal…).
    pub path: Option<String>,
    pub from: u32,
    pub to: u32,
    /// 1-based.
    pub line: u32,
    pub col: u32,
    /// First fix = ⌘. / "Fix".
    pub fixes: Vec<QuickFix>,
    /// Small meta line in the problem list ("王小明 · line 9", "Line 10"); fallback is "path · line N".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub meta: Option<String>,
    /// Quiet note under the action in the problem list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct QuickFix {
    /// Link-button label: "Fix", "Add to refs.bib…", "Create file", "Use Libertinus Serif".
    pub title: String,
    /// Text edits the UI applies through CodeMirror (undoable), UTF-16.
    pub edits: Vec<FileEdit>,
    /// Or/and a UI command.
    pub action: Option<FixAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FileEdit {
    pub path: String,
    pub from: u32,
    pub to: u32,
    pub insert: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FixAction {
    /// Open a file (optionally at a UTF-16 offset), e.g. refs.bib with a stub entry appended.
    OpenFile { path: String, offset: Option<u32> },
    /// Issue 3: open the Add Paper sheet prefilled with this key.
    AddReference { key: String },
    /// Missing file: let the user pick an existing file to reference instead.
    ChooseFile { path: String },
    /// Missing file: create it (`doc_create_file`) and open it.
    CreateFile { path: String },
    /// Missing letters: switch Settings › Editor › `use_system_fonts` on and compile again.
    UseSystemFonts,
    /// pdfLaTeX missing letters: change the project's compiler to LuaLaTeX.
    SwitchToLuaLatex,
    /// Project warning row: open the file and select this range (UTF-16).
    SelectRange { path: String, from: u32, to: u32 },
    /// Missing TeX package (`biblatex-apa`): install it (with package-progress) and compile again.
    InstallPackage { package: String },
}

/// `engine://status`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "engine://status")]
pub struct EngineStatusEvent {
    pub project_id: String,
    pub state: EngineState,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum EngineState {
    Starting,
    Idle,
    Compiling,
    /// "Restarting compiler…" (crash recovery; last pages stay visible).
    Restarting,
    /// Sticky error until `engine_restart`.
    Crashed,
    NotInstalled,
}

/// `engine://package-progress` (status bar "Downloading package cetz 0.3…").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "engine://package-progress")]
pub struct PackageProgressEvent {
    pub project_id: String,
    pub spec: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Jump {
    /// UTF-16 offset in a project file (package files are not jumped to).
    Source {
        path: String,
        offset: u32,
        line: u32,
        col: u32,
    },
    Url {
        url: String,
    },
    Position {
        page: u32,
        x_pt: f64,
        y_pt: f64,
    },
}

/// Cursor-sync bar geometry (pt, page-relative).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CursorBoxDto {
    pub page: u32,
    pub x_pt: f64,
    pub top_pt: f64,
    pub bottom_pt: f64,
    pub cursor_x_pt: f64,
    pub cursor_y_pt: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CompletionList {
    /// UTF-16 start of the token being completed (replace `from..cursor`).
    pub from: u32,
    pub items: Vec<CompletionDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CompletionDto {
    /// `syntax` | `func` | `type` | `param` | `constant` | `path` | `package` | `label` | `font` | `symbol`
    pub kind: String,
    pub label: String,
    /// Snippet with typst-ide placeholders (`${}` / `${name}`); `None` = `label`.
    pub apply: Option<String>,
    pub detail: Option<String>,
    /// For `symbol`: the glyph.
    pub symbol: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum TooltipDto {
    Text(String),
    Code(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DocumentInfoDto {
    pub page_count: u32,
    pub headings: Vec<HeadingDto>,
    pub labels: Vec<LabelDto>,
    pub figures: Vec<FigureDto>,
    pub cited_keys: Vec<String>,
    pub front_matter_pages: u32,
    pub body_words: u32,
    /// `<tw-field:*>` / `<tw-part:*>` boxes (Issue 2b §B7/§B8): field ⇄ page and page → part.
    pub markers: Vec<MarkerDto>,
    /// First page after the main text (`<tw-back-matter-start>`), if the document has back matter.
    pub back_matter_page: Option<u32>,
}

/// A labeled template element on a page (pt, page-relative).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct MarkerDto {
    /// `field` (form value on the title page) | `part` (first page of a document part).
    pub kind: String,
    /// Form field key (`supervisor`) or part key (`list-of-figures`).
    pub key: String,
    pub page: u32,
    pub x_pt: f64,
    pub y_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
}

/// Selectable text of one preview page (Issue 2b §B1). pt, page-relative, top-left origin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PageTextDto {
    pub page: u32,
    /// Page hash the runs belong to (32-char hex).
    pub hash: String,
    pub runs: Vec<TextRunDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TextRunDto {
    pub text: String,
    pub x_pt: f64,
    /// Top of the line box.
    pub y_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
    pub baseline_pt: f64,
    pub size_pt: f64,
    /// Start x of each `char` (Unicode scalar, not UTF-16) relative to `x_pt`.
    pub char_x: Vec<f32>,
    /// Visual line index in reading order (⌘C inserts a line break between lines).
    pub line: u32,
    /// Source of the run (project files only), UTF-16 offset.
    pub source: Option<Jump>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct HeadingDto {
    pub level: u32,
    pub text: String,
    pub number: Option<String>,
    pub page: u32,
    pub path: Option<String>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LabelDto {
    pub name: String,
    pub kind: String,
    pub page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FigureDto {
    pub kind: String,
    pub number: Option<String>,
    pub caption: String,
    pub label: Option<String>,
    pub page: u32,
}

/// Settings › Editor › Compiler "Change…" popover.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EngineVersionDto {
    pub version: String,
    pub installed: bool,
    /// Download size when not installed.
    pub size_bytes: Option<u64>,
    /// Pinned by this project.
    pub pinned: bool,
    pub latest: bool,
}

/// Compile now (normally compiles are scheduled by edits per the Live preview setting).
#[tauri::command]
#[specta::specta]
pub async fn engine_compile(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<()> {
    svc::compile_now(&state, project_id).await
}

/// Pages in/near the viewport (debounced 100 ms by the UI): pre-rendered after each compile.
#[tauri::command]
#[specta::specta]
pub async fn engine_viewport(state: State<'_, AppState>, project_id: ProjectId, pages: Vec<u32>) -> AppResult<()> {
    svc::viewport(&state, project_id, pages).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_jump_from_click(
    state: State<'_, AppState>,
    project_id: ProjectId,
    page: u32,
    x_pt: f64,
    y_pt: f64,
) -> AppResult<Option<Jump>> {
    svc::jump_from_click(&state, project_id, page, x_pt, y_pt).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_jump_from_cursor(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    offset: u32,
) -> AppResult<Vec<CursorBoxDto>> {
    svc::jump_from_cursor(&state, project_id, &path, offset).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_complete(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    offset: u32,
    explicit: bool,
) -> AppResult<Option<CompletionList>> {
    svc::complete(&state, project_id, &path, offset, explicit).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_tooltip(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    offset: u32,
) -> AppResult<Option<TooltipDto>> {
    svc::tooltip(&state, project_id, &path, offset).await
}

/// ⌘-click / F12. Returns a `Jump::Source`.
#[tauri::command]
#[specta::specta]
pub async fn engine_definition(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    offset: u32,
) -> AppResult<Option<Jump>> {
    svc::definition(&state, project_id, &path, offset).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_document_info(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<DocumentInfoDto> {
    svc::document_info(&state, project_id).await
}

/// Text runs of a preview page (selection layer). `hash` = the page hash the UI shows; a
/// stale hash (page changed meanwhile) fails with `NotFound` so the UI refetches.
#[tauri::command]
#[specta::specta]
pub async fn engine_page_text(
    state: State<'_, AppState>,
    project_id: ProjectId,
    page: u32,
    hash: String,
) -> AppResult<PageTextDto> {
    svc::page_text(&state, project_id, page, &hash).await
}

/// "Restart compiler" (clears the sticky crash state).
#[tauri::command]
#[specta::specta]
pub async fn engine_restart(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<()> {
    svc::restart_engine(&state, project_id).await
}

/// Missing letters: switch Settings › Editor › "Use system fonts" on, reload the
/// engine with system fonts, and compile again.
#[tauri::command]
#[specta::specta]
pub async fn engine_use_system_fonts(
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<tw_core::settings::Settings> {
    svc::use_system_fonts(&state, project_id).await
}

/// Font families available to the project (Front Matter "Body font", unknown-font fix).
#[tauri::command]
#[specta::specta]
pub async fn engine_fonts(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<String>> {
    svc::fonts(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn engine_versions(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<EngineVersionDto>> {
    svc::engine_versions(&state, project_id).await
}

/// Install (if needed) and pin a Typst version in `thesis.toml`, then recompile.
#[tauri::command]
#[specta::specta]
pub async fn engine_pin_version(state: State<'_, AppState>, project_id: ProjectId, version: String) -> AppResult<()> {
    svc::pin_engine_version(&state, project_id, &version).await
}

/// Hex helper shared by the preview scheme and DTO conversion.
pub fn hash_hex(hash: u128) -> String {
    format!("{hash:032x}")
}

pub fn parse_hash_hex(s: &str) -> AppResult<u128> {
    u128::from_str_radix(s, 16).map_err(|_| AppError::invalid("bad page hash"))
}
