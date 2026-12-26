//! In-app updates (Issue 7 §2, slice `updater`). The state machine lives in
//! `services::updater`; these commands stay thin.

use serde::{Deserialize, Serialize};
use tauri::State;
use tauri_specta::Event;
use tw_core::AppResult;

use crate::state::AppState;

/// Where the updater is. Broadcast on every change via [`UpdaterChanged`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateState {
    /// No public key / endpoint in this build (dev builds, before the owner's key exists). UI stays quiet.
    NotConfigured,
    UpToDate,
    Checking,
    /// `progress` 0.0–1.0, `None` while the size is unknown. `downloaded`/`total`
    /// feed the row's "18 of 42 MB" line.
    Downloading {
        version: String,
        progress: Option<f32>,
        downloaded: Option<u64>,
        total: Option<u64>,
    },
    /// Downloaded and verified; "Restart to Update" installs it.
    Ready {
        version: String,
        notes_url: Option<String>,
    },
    /// Update available, but this build cannot install it in place (unknown
    /// package type or missing `pkexec` on Linux). The UI offers Download.
    Download {
        version: String,
        notes_url: Option<String>,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct UpdateStatus {
    pub state: UpdateState,
    /// Running app version.
    pub current: String,
    /// RFC 3339 time of the last finished check, if any.
    pub last_checked: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, Event)]
#[tauri_specta(event_name = "updater://changed")]
pub struct UpdaterChanged(pub UpdateStatus);

/// Current updater state (no network).
#[tauri::command]
#[specta::specta]
pub async fn updater_status(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(state.updater.status(&app))
}

/// Check now (app menu "Check for Updates…", Settings "Check Now"). Returns the state after the check started.
#[tauri::command]
#[specta::specta]
pub async fn updater_check(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<UpdateStatus> {
    Ok(state.updater.check_now(&app))
}

/// Install the ready update and relaunch. Error when no update is ready.
#[tauri::command]
#[specta::specta]
pub async fn updater_restart(app: tauri::AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let status = state.updater.status(&app);
    if !matches!(status.state, UpdateState::Ready { .. }) {
        return Err(tw_core::AppError::invalid("No update is ready to install"));
    }
    if state.cli.demo {
        return Ok(());
    }
    state.updater.restart(&app);
    Ok(())
}
