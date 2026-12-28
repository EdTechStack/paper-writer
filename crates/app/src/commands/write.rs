//! Issue 2 IPC contract, part 1: the writing session and documents.
//!
//! Conventions for every Issue 2 command and event:
//! - `path` is project-relative with `/` separators (`chapters/03-retrieval.typ`).
//! - Text positions (`from`, `to`, `offset`) are **UTF-16 code units** (CodeMirror's
//!   native unit). Rust converts to byte offsets in exactly one place, the
//!   `DocumentStore` (`services::write`).
//! - Page indices are **0-based**; page hashes are 32-char lowercase hex (`u128`).
//! - Revisions (`rev`) are per file, owned by Rust, +1 per applied change batch.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::commands::engine::{CompileEvent, DiagnosticDto};
use crate::services::write as svc;
use crate::state::AppState;

/// What the Manuscript view needs to boot (`write_open`).
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct WriteSession {
    pub project_id: String,
    /// Absolute project folder.
    pub root: String,
    /// Entry file (`main.typ`).
    pub main: String,
    pub files: Vec<ProjectFile>,
    /// Pinned Typst version from `thesis.toml`.
    pub typst_version: String,
    /// `false` → show the inline "Install Typst x.y" banner instead of compiling.
    pub engine_installed: bool,
    /// LaTeX projects open read-only with a banner (overview §7.6).
    pub read_only: bool,
    /// Latest compile result, if the engine already compiled this project.
    pub last_compile: Option<CompileEvent>,
    /// Project warnings (empty fields) for the open document, if computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub project_warnings: Option<Vec<DiagnosticDto>>,
    /// Edit generation of `project_warnings`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub project_warnings_seq: Option<u64>,
    /// Opaque UI state blob saved with `write_ui_state_set` (tabs, split ratio,
    /// per-file cursor/scroll). Stored in `.thesis/ui.json`.
    pub ui_state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ProjectFile {
    pub path: String,
    pub kind: FileKind,
    /// Listed in `thesis.toml [outline]`.
    pub chapter: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Typ,
    Bib,
    Image,
    Other,
}

/// One change of a CodeMirror change set: replace `from..to` (UTF-16, positions in
/// the document **before** the batch, like CM6 `iterChanges` fromA/toA) with
/// `insert`. Changes in a batch are non-overlapping and sorted ascending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct DocChange {
    pub from: u32,
    pub to: u32,
    pub insert: String,
}

/// Authoritative text of an open file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DocSnapshot {
    pub path: String,
    pub text: String,
    pub rev: u64,
    /// Buffer differs from disk (unsaved; tab dot until Issue 4 supplies "since last version").
    pub dirty: bool,
    /// The file changed on disk while the buffer was dirty ("Reload · Keep mine" bar).
    pub conflict: bool,
}

/// Result of `doc_replace_text`: the inserted range (UTF-16) after the edit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TextReplaced {
    pub path: String,
    pub from: u32,
    pub to: u32,
    /// 1-based line of `from` ("Cited in Ch 3 · line 24").
    pub line: u32,
    pub rev: u64,
}

/// `#figure(image(…))` snippet for "Add figure…" (file already copied into `figures/`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FigureInsert {
    pub path: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ConflictChoice {
    /// Discard the buffer, load the disk version.
    Disk,
    /// Keep the buffer (written to disk on the next save).
    Mine,
}

/// Open the project for writing: starts its engine, opens the project in it,
/// starts the first compile in the background. Idempotent.
#[tauri::command]
#[specta::specta]
pub async fn write_open(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<WriteSession> {
    svc::open_session(&state, project_id).await
}

/// Flush all buffers and stop the project's engine (leaving the workspace).
/// Also closes the project's preview window. From a preview window it is a
/// no-op: the window shares the main window's session and never ends it.
#[tauri::command]
#[specta::specta]
pub async fn write_close(
    app: tauri::AppHandle,
    webview: tauri::Webview,
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<()> {
    if crate::window::is_preview_label(webview.label()) || crate::window::is_notes_label(webview.label()) {
        return Ok(());
    }
    crate::window::close_preview_window(&app, project_id);
    crate::window::close_notes_window(&app, project_id);
    svc::close_session(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn write_ui_state_set(state: State<'_, AppState>, project_id: ProjectId, ui_state: String) -> AppResult<()> {
    svc::set_ui_state(&state, project_id, ui_state).await
}

#[tauri::command]
#[specta::specta]
pub async fn doc_list_files(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<ProjectFile>> {
    svc::list_files(&state, project_id).await
}

/// Load a file into the `DocumentStore` (or return the open buffer).
#[tauri::command]
#[specta::specta]
pub async fn doc_open(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<DocSnapshot> {
    svc::doc_open(&state, project_id, &path).await
}

/// Apply one change batch (sent at most once per animation frame; the editor
/// never awaits it on the input path). Returns the new `rev`. A stale
/// `base_rev` fails with `Conflict`: the UI re-syncs with `doc_open`.
#[tauri::command]
#[specta::specta]
pub async fn doc_edit(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    base_rev: u64,
    changes: Vec<DocChange>,
) -> AppResult<u64> {
    // Issue 7: the updater waits until the user stopped typing.
    state.updater.note_activity();
    svc::doc_edit(&state, project_id, &path, base_rev, changes).await
}

/// Write now instead of after the 500 ms debounce (blur, file switch). `None` = all files.
#[tauri::command]
#[specta::specta]
pub async fn doc_save(state: State<'_, AppState>, project_id: ProjectId, path: Option<String>) -> AppResult<()> {
    svc::doc_save(&state, project_id, path.as_deref()).await
}

#[tauri::command]
#[specta::specta]
pub async fn doc_close(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<()> {
    svc::doc_close(&state, project_id, &path).await
}

/// Answer the "This file changed on disk · Reload · Keep mine" bar.
#[tauri::command]
#[specta::specta]
pub async fn doc_resolve_conflict(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    choice: ConflictChoice,
) -> AppResult<DocSnapshot> {
    svc::doc_resolve_conflict(&state, project_id, &path, choice).await
}

/// "+" menu › New file… (`content: None` = empty file).
#[tauri::command]
#[specta::specta]
pub async fn doc_create_file(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    content: Option<String>,
) -> AppResult<ProjectFile> {
    svc::doc_create_file(&state, project_id, &path, content).await
}

/// "+" menu › Add figure…: copy an image into `figures/` and return the snippet to insert.
#[tauri::command]
#[specta::specta]
pub async fn doc_add_figure(
    state: State<'_, AppState>,
    project_id: ProjectId,
    source: String,
) -> AppResult<FigureInsert> {
    svc::doc_add_figure(&state, project_id, &source).await
}

/// Issue 3: insert/replace text from outside the editor (Cite, Quote, "Did you mean"):
/// `from..to` in UTF-16 (`from: None` = end of file, `to: None` = insert). Applied like a
/// Rust-side edit (open editors get `doc://patched` as one undoable transaction). Undo
/// from a toast = call again with the returned range and the old text.
#[tauri::command]
#[specta::specta]
pub async fn doc_replace_text(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    from: Option<u32>,
    to: Option<u32>,
    text: String,
) -> AppResult<TextReplaced> {
    crate::services::write::files::doc_replace_text(&state, project_id, &path, from, to, &text).await
}
