//! Issue 4 IPC contract (`diffmark` slice): rendered + source diff between two
//! states of a project (05A compare pane, 05B "Compared with now").
//!
//! A *side* (`base`, `target`) is any git revision (`a1b2c3d`, full sha,
//! `milestone/v22`, `HEAD`) or `"now"` = the current text (open buffers are flushed
//! first). Results are cached by (base commit, target commit).

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::diff as svc;
use crate::state::AppState;

/// The current text of the project (working tree after flushing open buffers).
pub const NOW: &str = "now";

/// Word / block deltas between two states (target relative to base).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DiffStatsDto {
    pub words_added: u32,
    pub words_removed: u32,
    pub tables_added: u32,
    pub tables_removed: u32,
    pub figures_added: u32,
    pub figures_removed: u32,
    pub equations_added: u32,
    pub equations_removed: u32,
    pub citations_added: u32,
    pub citations_removed: u32,
    pub headings_added: u32,
    pub headings_removed: u32,
    /// Right half of the 05A glass pill: "1 table · 2 citations added" ("" when nothing
    /// but words changed; removals: "· 1 figure removed").
    pub blocks: String,
    /// 05B "Compared with now" row (base = now, target = the version to restore):
    /// "−412 words · −1 table · −2 citations" (sign = direction of the larger change).
    pub compared: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum DiffFileStatus {
    Added,
    Modified,
    Deleted,
}

/// One changed file (Source view file switcher).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DiffFileDto {
    /// Project-relative, `/`-separated (`chapters/03-retrieval.typ`).
    pub path: String,
    pub status: DiffFileStatus,
    /// "Chapter 3" for chapter files (from `main.typ` include order), else the file name.
    pub label: String,
    /// Markup words (`.typ` only; 0 otherwise).
    pub words_added: u32,
    pub words_removed: u32,
    /// Binary or non-text file (no source diff).
    pub binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum DiffChangeKind {
    /// Inserted words (green underline).
    Insert,
    /// Deleted words (red strikethrough).
    Delete,
    /// Changed/new block: table, figure, equation, code (margin bar + NEW).
    Changed,
    /// A removed block ("Table 3.2 removed").
    Removed,
}

/// One numbered change (`<tw-change-N>`) and where it ended up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DiffChangeDto {
    /// 1-based, document order ("Change 1 of 4").
    pub n: u32,
    pub kind: DiffChangeKind,
    pub file: String,
    /// 0-based page index into `RenderedDiffDto::pages`.
    pub page: u32,
    /// Position of the change start on the page (pt, page-relative).
    pub x_pt: f64,
    pub y_pt: f64,
    /// "Chapter 3 · page 23" (page = printed page number when known, else index + 1).
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DiffPageDto {
    /// 0-based.
    pub index: u32,
    pub width_pt: f64,
    pub height_pt: f64,
    /// `twpreview://<project-id>~diff~<base>~<target>/<index>.svg?h=<hash>`.
    pub url: String,
}

/// 05A Rendered compare pane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct RenderedDiffDto {
    /// `<project-id>~diff~<base>~<target>` (resolved short ids; `now` stays `now`).
    pub key: String,
    /// Resolved commit ids (full sha) or `"now"`.
    pub base: String,
    pub target: String,
    /// Every page of the marked document (empty when `fallback` is set).
    pub pages: Vec<DiffPageDto>,
    /// In document order.
    pub changes: Vec<DiffChangeDto>,
    pub stats: DiffStatsDto,
    pub files: Vec<DiffFileDto>,
    /// Set when the rendered view is unavailable: "Rendered view unavailable for this
    /// change" → the UI shows the Source diff instead.
    pub fallback: Option<String>,
    /// Location label of the first change ("Chapter 3 · page 23"), or of page 1.
    pub location: String,
    pub duration_ms: u32,
    /// Served from the (base, target) cache.
    pub cached: bool,
    /// Issue 6b (LaTeX): parts whose changes latexdiff could not mark; they show unmarked
    /// with a note on their pages. Always empty for Typst.
    pub unmarked: Vec<UnmarkedPartDto>,
}

/// A part of the marked LaTeX PDF whose changes are not marked (05A-tex note).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct UnmarkedPartDto {
    /// "Appendix A".
    pub label: String,
    /// 0-based first page of the part in the marked PDF.
    pub start_page: u32,
    /// 0-based page after the part (exclusive); the page count when it runs to the end.
    pub end_page: u32,
}

/// 05A Source compare pane (CodeMirror merge view, unified + word-level).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SourceDiffDto {
    pub path: String,
    pub status: DiffFileStatus,
    /// `None` when the file doesn't exist on that side or is binary.
    pub base_text: Option<String>,
    pub target_text: Option<String>,
    pub words_added: u32,
    pub words_removed: u32,
}

/// Changed files between two states (`*.typ` first, then other files).
#[tauri::command]
#[specta::specta]
pub async fn diff_files(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
) -> AppResult<Vec<DiffFileDto>> {
    svc::files(&state, project_id, &base, &target).await
}

/// Word/block stats only (fast, no rendering): 05A pill, 05B "Compared with now".
/// `files`: limit to these paths (`None` = all).
#[tauri::command]
#[specta::specta]
pub async fn diff_stats(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
    files: Option<Vec<String>>,
) -> AppResult<DiffStatsDto> {
    svc::stats(&state, project_id, &base, &target, files).await
}

/// Typeset the target with changes marked (separate engine). `files`: mark only these
/// paths (`None` = every changed `.typ`). Never fails for a bad marked source: sets
/// `fallback` instead.
#[tauri::command]
#[specta::specta]
pub async fn diff_render(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
    files: Option<Vec<String>>,
) -> AppResult<RenderedDiffDto> {
    svc::render(&state, project_id, &base, &target, files).await
}

/// Both texts of one file for the Source view.
#[tauri::command]
#[specta::specta]
pub async fn diff_source(
    state: State<'_, AppState>,
    project_id: ProjectId,
    base: String,
    target: String,
    path: String,
) -> AppResult<SourceDiffDto> {
    svc::source(&state, project_id, &base, &target, &path).await
}
