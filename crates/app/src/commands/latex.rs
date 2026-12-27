//! Issue 6 IPC: Settings › LaTeX (10A-latex). Thin; logic in `services::latex`.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::latex as svc;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum TexSource {
    /// The app's TeX Live component.
    Managed,
    /// The user's own installation (MacTeX, TeX Live, MiKTeX).
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TexDistributionDto {
    pub source: TexSource,
    /// "TeX Live 2026", "MacTeX 2025".
    pub label: String,
    /// Folder with the TeX programs (shown under the label).
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LatexStatus {
    /// Installed managed TeX Live (`None` → offer "Install LaTeX").
    pub managed: Option<TexDistributionDto>,
    /// Own installations found in known places or picked by the user.
    pub system: Vec<TexDistributionDto>,
    /// "Use my own TeX installation": the chosen one's path (`None` = managed).
    pub use_system: Option<String>,
    /// "Install missing packages automatically" (managed TeX only).
    pub auto_install: bool,
    /// Disk use of the managed component (bytes).
    pub disk_bytes: u64,
    /// Download size of the managed component when not installed (bytes).
    pub download_bytes: Option<u64>,
    /// Titles of projects pinned to the managed TeX (Remove is refused while non-empty).
    pub pinned_by: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn latex_status(state: State<'_, AppState>) -> AppResult<LatexStatus> {
    svc::status(&state).await
}

/// `path: None` → back to the managed TeX Live. A path must contain TeX programs.
#[tauri::command]
#[specta::specta]
pub async fn latex_use_system(state: State<'_, AppState>, path: Option<String>) -> AppResult<LatexStatus> {
    svc::use_system(&state, path).await
}

#[tauri::command]
#[specta::specta]
pub async fn latex_set_auto_install(state: State<'_, AppState>, on: bool) -> AppResult<LatexStatus> {
    svc::set_auto_install(&state, on).await
}

/// Remove the managed TeX Live (refused while a LaTeX project pins it).
#[tauri::command]
#[specta::specta]
pub async fn latex_remove(state: State<'_, AppState>) -> AppResult<LatexStatus> {
    svc::remove(&state).await
}

/// "Show build log": reveal `<project>/.thesis/build/last.log` in Finder.
#[tauri::command]
#[specta::specta]
pub async fn latex_reveal_log(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<()> {
    svc::reveal_log(&state, project_id).await
}

/// Install one TeX package for a project (diagnostic quick fix for a missing
/// biblatex style). Emits `engine://package-progress`; leaves files unchanged on failure.
#[tauri::command]
#[specta::specta]
pub async fn latex_install_package(
    state: State<'_, AppState>,
    project_id: ProjectId,
    package_name: String,
) -> AppResult<()> {
    svc::ensure_package(&state, project_id, &package_name).await
}
