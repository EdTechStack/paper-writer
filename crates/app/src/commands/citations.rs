//! Issue 3 IPC: Citations (08A) and Edit Entry (08B). Owner: slice `library`
//! (backend) / `cite-ui` (UI).

use library::health::CitationFix;
use library::view::*;
use tauri::State;
use tw_core::citation::{CitationStyle, CiteContext};
use tw_core::{AppResult, ProjectId};

use crate::services::citation_context as context_svc;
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
    style: CiteStyle,
) -> AppResult<CitationDetail> {
    svc::citation_detail(&state, project_id, citekey, style).await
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
