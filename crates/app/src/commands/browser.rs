//! Issue 14 IPC: connect a browser so that papers can be saved from it. Owner: slice `connect`.

use browser::connect::{BrowserConnection, BrowserConnections, BrowserId};
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_specta::Event;
use tw_core::{AppError, AppResult};

use crate::state::AppState;

/// A browser was connected, removed, or its extension said hello.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "browser://changed")]
pub struct BrowserChanged(pub BrowserConnections);

/// "Show in Paper Writer" in the browser's panel: open this paper in the Library.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "browser://show-paper")]
pub struct BrowserShowPaper {
    pub project_id: String,
    /// `None`: only bring the project's Library to the front.
    pub citekey: Option<String>,
}

fn not_yet<T>() -> AppResult<T> {
    Err(AppError::internal("Not available yet"))
}

/// Installed browsers and whether they are connected.
#[tauri::command]
#[specta::specta]
pub async fn browser_connections(_state: State<'_, AppState>) -> AppResult<BrowserConnections> {
    not_yet()
}

/// Write the browser's registration and the extension folder (nothing is written before this).
#[tauri::command]
#[specta::specta]
pub async fn browser_connect(_state: State<'_, AppState>, _browser: BrowserId) -> AppResult<BrowserConnection> {
    not_yet()
}

#[tauri::command]
#[specta::specta]
pub async fn browser_disconnect(_state: State<'_, AppState>, _browser: BrowserId) -> AppResult<BrowserConnection> {
    not_yet()
}

/// Step 1: copy the address of the extensions page (browsers don't let other apps open it).
#[tauri::command]
#[specta::specta]
pub async fn browser_copy_address(_state: State<'_, AppState>, _browser: BrowserId) -> AppResult<()> {
    not_yet()
}

/// Step 3: show the extension folder, selected, in the file manager.
#[tauri::command]
#[specta::specta]
pub async fn browser_show_folder(_state: State<'_, AppState>, _browser: BrowserId) -> AppResult<()> {
    not_yet()
}

/// "Try it with this paper": open an arXiv page in that browser.
#[tauri::command]
#[specta::specta]
pub async fn browser_try(_state: State<'_, AppState>, _browser: BrowserId) -> AppResult<()> {
    not_yet()
}
