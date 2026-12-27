//! Issue 2b IPC contract: the Folder pane (03F, §B4), the bibliography for the
//! grouped `@` completion (§B3), the preview window (03C, §B5) and one-time UI
//! hints (§B1). Conventions: see `commands::write`.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::files as svc;
use crate::state::AppState;

/// One node of the project tree (`files_tree`). Hidden: `.git`, `.thesis`, `exports/`, `.DS_Store`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FileNode {
    /// File/folder name (`03-retrieval.typ`, `chapters`).
    pub name: String,
    /// Project-relative path with `/`.
    pub path: String,
    pub is_dir: bool,
    pub kind: FileNodeKind,
    /// Right-aligned detail in 03F: chapter title for chapter files ("Retrieval Strategies"),
    /// "Document Settings" for `template.typ`, "17 references" for `.bib`, "Spelling" for
    /// `dictionary.txt`, the item count for folders ("6").
    pub detail: Option<String>,
    /// Folders only, sorted: folders first, then files, by name (case-insensitive).
    pub children: Vec<FileNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FileNodeKind {
    Folder,
    Typ,
    Bib,
    Toml,
    Image,
    Pdf,
    Text,
    Other,
}

/// A BibTeX entry of the project's bibliography files (`@` References group).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BibEntryDto {
    pub key: String,
    /// Family names in order ("Corrigan", "Vogel", "Costa", "Horvat").
    pub authors: Vec<String>,
    pub year: Option<String>,
    pub title: String,
    /// Journal / booktitle / publisher.
    pub venue: Option<String>,
    /// `article`, `inproceedings`, …
    pub entry_type: String,
    /// Project-relative `.bib` path the entry comes from.
    pub file: String,
}

/// `window://preview`: the project's preview window opened or closed (main window
/// switches its right pane default to Folder while it is open).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "window://preview")]
pub struct PreviewWindowEvent {
    pub project_id: String,
    pub open: bool,
}

/// `write://cursor`: the main window's editor cursor (emitted by the UI) so the
/// preview window can draw the cursor-sync bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "write://cursor")]
pub struct CursorSyncEvent {
    pub project_id: String,
    pub path: String,
    /// UTF-16.
    pub offset: u32,
}

/// `write://quote-copied`: the main window copied a quote in the reader
/// (Issue 11 §4). Emitted by the UI so the Notes window knows the source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "write://quote-copied")]
pub struct QuoteCopiedEvent {
    pub project_id: String,
    pub citekey: String,
    /// Normalized quote text; empty for an area highlight.
    pub text: String,
    /// Plain text put on the clipboard.
    pub clipboard: String,
    /// 0-based PDF page.
    pub page: u32,
    pub last_page: u32,
    pub area: bool,
    pub highlight_id: Option<String>,
    pub paper_title: String,
    pub paper_short: String,
    pub source_project_title: String,
}

/// `write://reveal`: open a source location in the main window (click-to-source in
/// the preview window; emitted by the UI). The main window comes to the front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "write://reveal")]
pub struct RevealSourceEvent {
    pub project_id: String,
    pub path: String,
    /// UTF-16.
    pub offset: u32,
    pub flash: bool,
}

/// Saved geometry/zoom of a project's preview window (`.thesis/ui.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PreviewWindowState {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
    /// 1.0 = 100 %; `None` = fit width.
    pub zoom: Option<f64>,
}

#[tauri::command]
#[specta::specta]
pub async fn files_tree(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<FileNode>> {
    svc::tree(&state, project_id).await
}

/// Folder pane › New file / New folder. Returns the created node's path.
#[tauri::command]
#[specta::specta]
pub async fn files_create(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    is_dir: bool,
) -> AppResult<String> {
    svc::create(&state, project_id, &path, is_dir).await
}

/// Rename or move (`to` is the full new project-relative path). Chapter files keep
/// `thesis.toml [outline]` and the `#include` in `main.typ` in sync; open buffers follow.
#[tauri::command]
#[specta::specta]
pub async fn files_rename(
    state: State<'_, AppState>,
    project_id: ProjectId,
    from: String,
    to: String,
) -> AppResult<String> {
    svc::rename(&state, project_id, &from, &to).await
}

/// Move to the macOS Trash (chapter files are also removed from the outline and `main.typ`).
#[tauri::command]
#[specta::specta]
pub async fn files_trash(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<()> {
    svc::trash(&state, project_id, &path).await
}

/// Reveal in Finder (`None` = the project folder).
#[tauri::command]
#[specta::specta]
pub async fn files_reveal(state: State<'_, AppState>, project_id: ProjectId, path: Option<String>) -> AppResult<()> {
    svc::reveal(&state, project_id, path.as_deref()).await
}

/// Space: Quick Look (`qlmanage -p`).
#[tauri::command]
#[specta::specta]
pub async fn files_quick_look(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<()> {
    svc::quick_look(&state, project_id, &path).await
}

/// "Open with default app" for files the editor can't show.
#[tauri::command]
#[specta::specta]
pub async fn files_open_default(state: State<'_, AppState>, project_id: ProjectId, path: String) -> AppResult<()> {
    svc::open_default(&state, project_id, &path).await
}

/// Copy files dropped from Finder (absolute paths) into a project folder (`figures`).
/// Name clashes get a ` 2` suffix. Returns the new project-relative paths.
#[tauri::command]
#[specta::specta]
pub async fn files_import(
    state: State<'_, AppState>,
    project_id: ProjectId,
    sources: Vec<String>,
    dir: String,
) -> AppResult<Vec<String>> {
    svc::import(&state, project_id, sources, &dir).await
}

/// Entries of the project's `.bib` files (cached by file hash).
#[tauri::command]
#[specta::specta]
pub async fn bib_entries(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<BibEntryDto>> {
    svc::bib_entries(&state, project_id).await
}

/// Open (or focus) the project's preview window (03C). Restores its saved frame.
#[tauri::command]
#[specta::specta]
pub async fn preview_window_open(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<()> {
    svc::preview_window_open(&app, &state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn preview_window_close(app: tauri::AppHandle, project_id: ProjectId) -> AppResult<()> {
    svc::preview_window_close(&app, project_id).await
}

/// Is the project's preview window open (main window boot: right pane default)?
#[tauri::command]
#[specta::specta]
pub async fn preview_window_is_open(app: tauri::AppHandle, project_id: ProjectId) -> AppResult<bool> {
    svc::preview_window_is_open(&app, project_id).await
}

/// Saved preview-window zoom etc. (the window UI persists its zoom with `preview_window_state_set`).
#[tauri::command]
#[specta::specta]
pub async fn preview_window_state_get(
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<Option<PreviewWindowState>> {
    svc::preview_window_state_get(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn preview_window_state_set(
    state: State<'_, AppState>,
    project_id: ProjectId,
    window_state: PreviewWindowState,
) -> AppResult<()> {
    svc::preview_window_state_set(&state, project_id, window_state).await
}

/// One-time hints seen in this project (`.thesis/ui.json` `hints`), e.g. `preview-select` (03G pill).
#[tauri::command]
#[specta::specta]
pub async fn ui_hints_seen(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<Vec<String>> {
    svc::hints_seen(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn ui_hint_mark_seen(state: State<'_, AppState>, project_id: ProjectId, hint: String) -> AppResult<()> {
    svc::hint_mark_seen(&state, project_id, &hint).await
}
