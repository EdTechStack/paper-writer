//! Issue 3 IPC: Notes (07A, 07B, 00H All Notes), the Notes right pane (03B) and the
//! Notes window (03D). Owner: slice `notes`. The Notes window mirrors the preview
//! window (Issue 2b): `WebviewWindow` label `notes-<projectId>` (non-alphanumerics →
//! `_`, capability `notes-*`), loading the app with `#notes-window=<projectId>`, frame
//! restored from `.thesis/ui.json` `notes_window`, closed with the project / main window.

use notes::view::*;
use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::notes as svc;
use crate::state::AppState;

/// `notes://changed`: notes were created/edited/removed (also by external edits).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "notes://changed")]
pub struct NotesChanged {
    pub project_id: String,
    pub ids: Vec<String>,
    pub removed: Vec<String>,
}

/// `window://notes`: the project's Notes window opened or closed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "window://notes")]
pub struct NotesWindowEvent {
    pub project_id: String,
    pub open: bool,
    /// Note to show (when the window was asked to open a specific note).
    pub note_id: Option<String>,
}

/// `window://open-paper`: the Notes window asks the main window to open the
/// reader at a paper / highlight (03D "p. 4 ↗", "Open in Reader →", "Open in PDF").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "window://open-paper")]
pub struct OpenPaperRequest {
    pub project_id: String,
    pub citekey: String,
    /// 0-based page.
    pub page: Option<u32>,
    pub highlight_id: Option<String>,
}

/// List (07A/07B/03B); `project_id: None` = All Notes (00H).
#[tauri::command]
#[specta::specta]
pub async fn notes_list(
    state: State<'_, AppState>,
    project_id: Option<ProjectId>,
    query: NotesQuery,
) -> AppResult<NotesPage> {
    svc::list(&state, project_id, query).await
}

#[tauri::command]
#[specta::specta]
pub async fn note_get(state: State<'_, AppState>, project_id: ProjectId, id: String) -> AppResult<NoteDetail> {
    svc::get(&state, project_id, id).await
}

/// "+ New Note", reader "Add note", section note composer, "Quote → note".
#[tauri::command]
#[specta::specta]
pub async fn note_create(state: State<'_, AppState>, project_id: ProjectId, note: NewNote) -> AppResult<NoteDetail> {
    svc::create(&state, project_id, note).await
}

/// Write the body (the UI debounces 400 ms → "● Saved").
#[tauri::command]
#[specta::specta]
pub async fn note_save(
    state: State<'_, AppState>,
    project_id: ProjectId,
    id: String,
    body: String,
) -> AppResult<NoteSaved> {
    svc::save(&state, project_id, id, body).await
}

/// Title, pin, kind, tags.
#[tauri::command]
#[specta::specta]
pub async fn note_update(
    state: State<'_, AppState>,
    project_id: ProjectId,
    id: String,
    patch: NoteMetaPatch,
) -> AppResult<NoteListItem> {
    svc::update(&state, project_id, id, patch).await
}

/// Move to the Trash (undo toast → `note_restore`).
#[tauri::command]
#[specta::specta]
pub async fn note_delete(state: State<'_, AppState>, project_id: ProjectId, id: String) -> AppResult<()> {
    svc::delete(&state, project_id, id).await
}

#[tauri::command]
#[specta::specta]
pub async fn note_restore(state: State<'_, AppState>, project_id: ProjectId, id: String) -> AppResult<()> {
    svc::restore(&state, project_id, id).await
}

/// ⋯ › Move to project. Returns the note id in the target project.
#[tauri::command]
#[specta::specta]
pub async fn note_move(
    state: State<'_, AppState>,
    project_id: ProjectId,
    id: String,
    to_project: ProjectId,
) -> AppResult<String> {
    svc::move_to(&state, project_id, id, to_project).await
}

/// ⋯ › Export .md (to an absolute path chosen with the save dialog).
#[tauri::command]
#[specta::specta]
pub async fn note_export(state: State<'_, AppState>, project_id: ProjectId, id: String, dest: String) -> AppResult<()> {
    svc::export(&state, project_id, id, dest).await
}

/// `[[` autocomplete.
#[tauri::command]
#[specta::specta]
pub async fn note_titles(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<NoteTitle>> {
    svc::titles(&state, project_id).await
}

/// Relink a lost manuscript anchor (`index` into `NoteDetail.links`).
#[tauri::command]
#[specta::specta]
pub async fn note_relink(
    state: State<'_, AppState>,
    project_id: ProjectId,
    id: String,
    index: u32,
    link: NoteLinkInput,
) -> AppResult<NoteDetail> {
    svc::relink(&state, project_id, id, index, link).await
}

/// Open (or focus) the project's Notes window (03D), optionally showing a note.
#[tauri::command]
#[specta::specta]
pub async fn notes_window_open(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: ProjectId,
    note_id: Option<String>,
) -> AppResult<()> {
    svc::window_open(&app, &state, project_id, note_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_window_close(app: tauri::AppHandle, project_id: ProjectId) -> AppResult<()> {
    svc::window_close(&app, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_window_is_open(app: tauri::AppHandle, project_id: ProjectId) -> AppResult<bool> {
    svc::window_is_open(&app, project_id).await
}
