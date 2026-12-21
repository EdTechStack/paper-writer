//! Issue 3 IPC: adding papers (01B drop, ⌘V paste, 01C Add Paper sheet, BibTeX file,
//! folder, Zotero 01F, onboarding step 7). Owner: slice `import`. Progress arrives as
//! `import://progress`; finished papers also as `library://changed`.

use library::import::*;
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::import as svc;
use crate::state::AppState;

/// Dropped/chosen files and folders (PDFs recurse; `.bib` files are imported as BibTeX).
#[tauri::command]
#[specta::specta]
pub async fn import_paths(
    state: State<'_, AppState>,
    project_id: ProjectId,
    paths: Vec<String>,
) -> AppResult<ImportBatch> {
    svc::paths(&state, project_id, paths).await
}

/// ⌘V in the Library: DOI, arXiv URL/id, doi.org URL or BibTeX text.
#[tauri::command]
#[specta::specta]
pub async fn import_paste(state: State<'_, AppState>, project_id: ProjectId, text: String) -> AppResult<ImportBatch> {
    svc::paste(&state, project_id, text).await
}

/// 01C live lookup (the UI debounces 250 ms; results cached per query).
#[tauri::command]
#[specta::specta]
pub async fn import_lookup(
    state: State<'_, AppState>,
    project_id: ProjectId,
    query: String,
) -> AppResult<LookupResult> {
    svc::lookup(&state, project_id, query).await
}

/// 01C "Add Paper" (⌘↩).
#[tauri::command]
#[specta::specta]
pub async fn import_add(
    state: State<'_, AppState>,
    project_id: ProjectId,
    request: AddPaperRequest,
) -> AppResult<AddedPaper> {
    svc::add(&state, project_id, request).await
}

/// Count what a source would import (01F preview, step 7 card meta).
#[tauri::command]
#[specta::specta]
pub async fn import_scan(state: State<'_, AppState>, source: ImportSource) -> AppResult<ImportScan> {
    svc::scan(&state, source).await
}

/// Auto-detect `~/Zotero/zotero.sqlite` (step 7 "Found 214 items in Zotero"); `None` = not found.
#[tauri::command]
#[specta::specta]
pub async fn import_detect_zotero(state: State<'_, AppState>) -> AppResult<Option<ImportScan>> {
    svc::detect_zotero(&state).await
}

/// Run a bulk import in the background. `project_id: None` (onboarding, no project yet)
/// stages it in `settings.onboarding.library_import`; it runs into the first project created.
#[tauri::command]
#[specta::specta]
pub async fn import_run(
    state: State<'_, AppState>,
    project_id: Option<ProjectId>,
    source: ImportSource,
    options: ImportOptions,
) -> AppResult<ImportBatch> {
    svc::run(&state, project_id, source, options).await
}

/// Retry offline/failed items now.
#[tauri::command]
#[specta::specta]
pub async fn import_retry(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<()> {
    svc::retry(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn import_cancel(state: State<'_, AppState>, batch_id: String) -> AppResult<()> {
    svc::cancel(&state, batch_id).await
}
