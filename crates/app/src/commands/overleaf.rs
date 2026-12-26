//! Issue 6b: import from Overleaf (zip or git). Thin; logic in `services::overleaf`.
//! Both return the Set up sheet's detection for the new folder under `~/Thesis`.

use std::path::PathBuf;

use tauri::{State, ipc::Channel};
use tw_core::AppResult;

use crate::commands::adopt::AdoptDetection;
use crate::commands::sync::CloneProgress;
use crate::services::overleaf as svc;
use crate::state::AppState;

/// Unpack an Overleaf source zip (zip-slip safe, no symlinks, size limits) into a new folder.
#[tauri::command]
#[specta::specta]
pub async fn overleaf_import_zip(state: State<'_, AppState>, path: PathBuf) -> AppResult<AdoptDetection> {
    svc::import_zip(&state, path).await
}

/// Clone an Overleaf git project (`https://git.overleaf.com/<id>`). `token: None` = the saved one.
#[tauri::command]
#[specta::specta]
pub async fn overleaf_clone(
    state: State<'_, AppState>,
    url: String,
    token: Option<String>,
    remember_token: bool,
    on_progress: Channel<CloneProgress>,
) -> AppResult<AdoptDetection> {
    svc::clone(&state, url, token, remember_token, move |p| {
        let _ = on_progress.send(p);
    })
    .await
}

/// A token is saved in the Keychain (account `overleaf`).
#[tauri::command]
#[specta::specta]
pub async fn overleaf_token_saved(state: State<'_, AppState>) -> AppResult<bool> {
    svc::token_saved(&state).await
}

/// Where the Overleaf token lives ("none" | "saved" | "session" | "locked").
#[tauri::command]
#[specta::specta]
pub async fn overleaf_token_state(
    state: State<'_, AppState>,
) -> AppResult<crate::services::overleaf::token::OverleafTokenState> {
    svc::token_state(&state).await
}

/// Unlock the Linux keyring (the desktop shows its dialog) and look for the token again.
#[tauri::command]
#[specta::specta]
pub async fn overleaf_unlock_token(
    state: State<'_, AppState>,
) -> AppResult<crate::services::overleaf::token::OverleafTokenState> {
    svc::unlock_token(&state).await
}

#[tauri::command]
#[specta::specta]
pub async fn overleaf_forget_token(state: State<'_, AppState>) -> AppResult<()> {
    svc::forget_token(&state).await
}

/// Set up sheet cancelled after an import: delete the folder, only if this service created it
/// in this app run and no project uses it.
#[tauri::command]
#[specta::specta]
pub async fn overleaf_discard(state: State<'_, AppState>, path: PathBuf) -> AppResult<()> {
    svc::discard(&state, path).await
}
