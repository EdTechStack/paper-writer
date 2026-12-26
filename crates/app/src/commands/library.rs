//! Issue 3 IPC: Library (01A–01E, 00G), Reading queue (01D), highlights + paper note
//! (02A/02B), `@` candidates (03I). Owner: slice `library`. Conventions: pages
//! 0-based, `project_id: None` = across all projects (home views), DTOs in
//! `library::view`.

use library::ReadingState;
use library::view::*;
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::library as svc;
use crate::services::library_pdf as pdf_svc;
use crate::state::AppState;

/// Library table / grid / search (01A, 01E); `project_id: None` = All Papers (00G).
#[tauri::command]
#[specta::specta]
pub async fn library_list(
    state: State<'_, AppState>,
    project_id: Option<ProjectId>,
    query: LibraryQuery,
) -> AppResult<LibraryPage> {
    svc::list(&state, project_id, query).await
}

/// Inspector / reader header.
#[tauri::command]
#[specta::specta]
pub async fn library_paper(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<PaperDetail> {
    svc::paper(&state, project_id, citekey).await
}

#[tauri::command]
#[specta::specta]
pub async fn library_update_paper(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    patch: PaperPatch,
) -> AppResult<PaperDetail> {
    svc::update_paper(&state, project_id, citekey, patch).await
}

/// Validate a new cite key (charset, uniqueness) and count usages of the old one.
#[tauri::command]
#[specta::specta]
pub async fn library_check_citekey(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    new_key: String,
) -> AppResult<CitekeyCheck> {
    svc::check_citekey(&state, project_id, citekey, new_key).await
}

/// Rename: paper file, refs.bib and (optionally) `@old` → `@new` in the manuscript (AST-aware).
#[tauri::command]
#[specta::specta]
pub async fn library_rename_citekey(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    new_key: String,
    update_manuscript: bool,
) -> AppResult<CitekeyRenamed> {
    svc::rename_citekey(&state, project_id, citekey, new_key, update_manuscript).await
}

/// ⌫ in the library: remove (files go to a stash so the undo toast can restore them).
#[tauri::command]
#[specta::specta]
pub async fn library_remove(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekeys: Vec<String>,
) -> AppResult<RemovedPapers> {
    svc::remove(&state, project_id, citekeys).await
}

#[tauri::command]
#[specta::specta]
pub async fn library_undo_remove(state: State<'_, AppState>, project_id: ProjectId, token: String) -> AppResult<()> {
    svc::undo_remove(&state, project_id, token).await
}

/// Batch bar "Add to collection", sidebar drop, inspector.
#[tauri::command]
#[specta::specta]
pub async fn library_set_collections(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekeys: Vec<String>,
    add: Vec<String>,
    remove: Vec<String>,
) -> AppResult<()> {
    svc::set_collections(&state, project_id, citekeys, add, remove).await
}

/// Sidebar COLLECTIONS with live counts.
#[tauri::command]
#[specta::specta]
pub async fn library_collections(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<CollectionDto>> {
    svc::collections(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn library_collection_create(
    state: State<'_, AppState>,
    project_id: ProjectId,
    name: String,
    color: Option<String>,
) -> AppResult<CollectionDto> {
    svc::collection_create(&state, project_id, name, color).await
}

/// Rename / recolor (`None` = unchanged).
#[tauri::command]
#[specta::specta]
pub async fn library_collection_update(
    state: State<'_, AppState>,
    project_id: ProjectId,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> AppResult<()> {
    svc::collection_update(&state, project_id, id, name, color).await
}

#[tauri::command]
#[specta::specta]
pub async fn library_collection_delete(state: State<'_, AppState>, project_id: ProjectId, id: String) -> AppResult<()> {
    svc::collection_delete(&state, project_id, id).await
}

/// Batch bar "Export BibTeX" (returns the text; the UI copies/saves it).
#[tauri::command]
#[specta::specta]
pub async fn library_export_bibtex(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekeys: Vec<String>,
) -> AppResult<String> {
    svc::export_bibtex(&state, project_id, citekeys).await
}

/// All Papers "Add to project…" (PDFs are cloned, not copied). Returns the number added.
#[tauri::command]
#[specta::specta]
pub async fn library_add_to_project(
    state: State<'_, AppState>,
    from_project: ProjectId,
    citekeys: Vec<String>,
    to_project: ProjectId,
) -> AppResult<u32> {
    svc::add_to_project(&state, from_project, citekeys, to_project).await
}

/// Merge duplicates (`merge` is folded into `keep`; its citations are rewritten).
#[tauri::command]
#[specta::specta]
pub async fn library_merge(
    state: State<'_, AppState>,
    project_id: ProjectId,
    keep: String,
    merge: String,
) -> AppResult<()> {
    svc::merge(&state, project_id, keep, merge).await
}

/// 01D In progress + Up next.
#[tauri::command]
#[specta::specta]
pub async fn reading_queue(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<ReadingQueue> {
    svc::reading_queue(&state, project_id).await
}

/// Up next order after a drag (writes `reading.queue_position`).
#[tauri::command]
#[specta::specta]
pub async fn reading_reorder(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekeys: Vec<String>,
) -> AppResult<()> {
    svc::reading_reorder(&state, project_id, citekeys).await
}

#[tauri::command]
#[specta::specta]
pub async fn reading_set_state(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    reading: ReadingState,
) -> AppResult<()> {
    svc::reading_set_state(&state, project_id, citekey, reading).await
}

/// Reader: current page + reading time since the last call (flushed every 60 s and on close).
#[tauri::command]
#[specta::specta]
pub async fn reading_progress(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    page: u32,
    seconds: u32,
) -> AppResult<()> {
    svc::reading_progress(&state, project_id, citekey, page, seconds).await
}

/// 02E: the user read the different-version notice; it stays dismissed.
#[tauri::command]
#[specta::specta]
pub async fn library_dismiss_version_notice(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<()> {
    svc::dismiss_version_notice(&state, project_id, citekey).await
}

#[tauri::command]
#[specta::specta]
pub async fn highlights_list(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<Vec<HighlightDto>> {
    svc::highlights(&state, project_id, citekey).await
}

#[tauri::command]
#[specta::specta]
pub async fn highlight_create(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    highlight: NewHighlight,
) -> AppResult<HighlightDto> {
    svc::highlight_create(&state, project_id, citekey, highlight).await
}

#[tauri::command]
#[specta::specta]
pub async fn highlight_update(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    id: String,
    patch: HighlightPatch,
) -> AppResult<HighlightDto> {
    svc::highlight_update(&state, project_id, citekey, id, patch).await
}

/// Returns an opaque snapshot of the removed highlight for `highlight_restore` (undo).
#[tauri::command]
#[specta::specta]
pub async fn highlight_delete(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    id: String,
) -> AppResult<String> {
    svc::highlight_delete(&state, project_id, citekey, id).await
}

/// Undo: put a deleted highlight back from the snapshot `highlight_delete` returned.
#[tauri::command]
#[specta::specta]
pub async fn highlight_restore(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    snapshot: String,
) -> AppResult<HighlightDto> {
    svc::highlight_restore(&state, project_id, citekey, snapshot).await
}

/// 02A Paper note (autosaved field by field).
#[tauri::command]
#[specta::specta]
pub async fn paper_note_update(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    patch: PaperNotePatch,
) -> AppResult<PaperNoteDto> {
    svc::paper_note_update(&state, project_id, citekey, patch).await
}

/// Library papers for the `@` provider (03I); the UI fuzzy-matches locally (≤ 30 ms).
#[tauri::command]
#[specta::specta]
pub async fn cite_candidates(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<CiteCandidate>> {
    svc::cite_candidates(&state, project_id).await
}

/// §5: printed label of every PDF page and where the labels come from.
#[tauri::command]
#[specta::specta]
pub async fn library_printed_pages(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<crate::services::printed_pages::PrintedPages> {
    crate::services::printed_pages::printed_pages(&state, project_id, citekey).await
}

/// §5: "This page is printed as page …" (`printed = None` clears the manual value).
#[tauri::command]
#[specta::specta]
pub async fn library_set_first_page(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    pdf_page: u32,
    printed: Option<String>,
) -> AppResult<crate::services::printed_pages::PrintedPages> {
    crate::services::printed_pages::set_first_page(&state, project_id, citekey, pdf_page, printed).await
}

/// §8: download one paper's missing PDF (source_url, arXiv or open-access DOI).
#[tauri::command]
#[specta::specta]
pub async fn library_download_pdf(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
) -> AppResult<PaperDetail> {
    pdf_svc::download_pdf(&state, project_id, citekey).await
}

/// §8: "Download missing PDFs (12)" — queued in the background, progress on `import://progress`.
#[tauri::command]
#[specta::specta]
pub async fn library_download_missing(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<u32> {
    pdf_svc::download_missing(&state, project_id).await
}

/// §8: "Choose File…" — a picked file replaces the missing PDF (same rules as a download).
#[tauri::command]
#[specta::specta]
pub async fn library_choose_pdf(
    state: State<'_, AppState>,
    project_id: ProjectId,
    citekey: String,
    path: String,
) -> AppResult<PaperDetail> {
    pdf_svc::choose_pdf(&state, project_id, citekey, path).await
}
