//! Issue 3 IPC: Citations (08A) and Edit Entry (08B). Owner: slice `library`
//! (backend) / `cite-ui` (UI).

use library::health::CitationFix;
use library::view::*;
use tauri::State;
use tw_core::citation::{CitationStyle, CiteContext, StyleChange, StyleFile, StylePicker, StyleUndo};
use tw_core::{AppResult, ProjectId};

use crate::services::citation_context as context_svc;
use crate::services::citation_style as style_svc;
use crate::services::library as svc;
use crate::state::AppState;

/// The one list of citation styles (Issue 11).
#[tauri::command]
#[specta::specta]
pub async fn citations_styles() -> AppResult<Vec<CitationStyle>> {
    Ok(tw_core::citation::styles())
}

/// What an insertion into `path` needs: syntax, bibliography package, csquotes,
/// style, page wording and main language, from the live document text.
#[tauri::command]
#[specta::specta]
pub async fn citations_context(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
) -> AppResult<CiteContext> {
    context_svc::context(&state, project_id, &path).await
}

/// Everything the style picker needs for this document (same shape for Typst and LaTeX).
#[tauri::command]
#[specta::specta]
pub async fn citations_picker(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<StylePicker> {
    style_svc::picker(&state, project_id).await
}

/// Change the document's citation style (Issue 11 §2), rewriting recognised
/// page texts in all chapters and returning an undo token.
#[tauri::command]
#[specta::specta]
pub async fn citations_set_style(
    state: State<'_, AppState>,
    project_id: ProjectId,
    style: String,
) -> AppResult<StyleChange> {
    style_svc::set_style(&state, project_id, &style).await
}

/// Undo a style change on the current text (never overwrites later typing).
#[tauri::command]
#[specta::specta]
pub async fn citations_undo_style(
    state: State<'_, AppState>,
    project_id: ProjectId,
    token: String,
) -> AppResult<StyleUndo> {
    style_svc::undo_style(&state, project_id, &token).await
}

/// Check an own `.csl` file for New Project; nothing is written.
#[tauri::command]
#[specta::specta]
pub async fn citations_check_style_file(path: String) -> AppResult<tw_core::citation::StyleFile> {
    crate::services::citation_style::check_style_file(&path)
}

/// Add an own `.csl` style file to the project (`styles/<name>.csl`).
#[tauri::command]
#[specta::specta]
pub async fn citations_add_style_file(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
) -> AppResult<StyleFile> {
    style_svc::add_style_file(&state, project_id, &path).await
}

/// Suggested citation style for a field of study (`None` = no hint).
#[tauri::command]
#[specta::specta]
pub async fn citations_hint(field: String) -> Option<String> {
    tw_core::citation::field_hint(&field).map(str::to_string)
}

#[tauri::command]
#[specta::specta]
pub async fn citations_list(
    state: State<'_, AppState>,
    project_id: ProjectId,
    filter: CitationFilter,
    search: Option<String>,
) -> AppResult<CitationsPage> {
    svc::citations(&state, project_id, filter, search).await
}

/// Inspector: formatted reference (IEEE/APA via the engine), USED IN, BibTeX.
#[tauri::command]
#[specta::specta]
pub async fn citations_detail(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<CitationDetail> {
    svc::citation_detail(&state, project_id, citekey).await
}

/// One-click fixes ("Did you mean …?", Fetch from Crossref, Merge, Add to library).
#[tauri::command]
#[specta::specta]
pub async fn citations_fix(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    fix: CitationFix,
) -> AppResult<()> {
    svc::citation_fix(&state, project_id, citekey, fix).await
}

#[tauri::command]
#[specta::specta]
pub async fn citations_entry_get(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<EntryForm> {
    svc::entry_get(&state, project_id, citekey).await
}

/// Save the Edit Entry sheet (fields or raw BibTeX; validated). Returns the saved form.
#[tauri::command]
#[specta::specta]
pub async fn citations_entry_save(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    save: EntrySave,
) -> AppResult<EntryForm> {
    svc::entry_save(&state, project_id, citekey, save).await
}
