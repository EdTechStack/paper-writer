use std::path::PathBuf;
use tauri::State;
use tw_core::{
    AppError, AppResult, ProjectId,
    project::{CreateProjectParams, ProjectFilter, ProjectList, ProjectSort, ProjectStatus, ProjectSummary},
};

use crate::services::projects as svc;
use crate::state::AppState;

#[tauri::command]
#[specta::specta]
pub async fn projects_list(
    state: State<'_, AppState>,
    filter: ProjectFilter,
    sort: ProjectSort,
) -> AppResult<ProjectList> {
    svc::list(&state, filter, sort)
}

/// 00C Create: scaffold → folder → registry → git (→ GitHub repo + background push).
#[tauri::command]
#[specta::specta]
pub async fn projects_create(state: State<'_, AppState>, params: CreateProjectParams) -> AppResult<ProjectSummary> {
    svc::create(&state, params).await
}

#[tauri::command]
#[specta::specta]
pub async fn projects_open(state: State<'_, AppState>, id: ProjectId) -> AppResult<ProjectSummary> {
    svc::open(&state, id).await
}

#[tauri::command]
#[specta::specta]
pub async fn projects_archive(state: State<'_, AppState>, id: ProjectId, archived: bool) -> AppResult<()> {
    svc::archive(&state, id, archived).await
}

#[tauri::command]
#[specta::specta]
pub async fn projects_set_status(state: State<'_, AppState>, id: ProjectId, status: ProjectStatus) -> AppResult<()> {
    svc::set_status(&state, id, status).await
}

/// Remove from the list (does not delete files).
#[tauri::command]
#[specta::specta]
pub async fn projects_remove(state: State<'_, AppState>, id: ProjectId) -> AppResult<()> {
    svc::remove(&state, id)
}

#[tauri::command]
#[specta::specta]
pub async fn projects_reveal_in_finder(state: State<'_, AppState>, id: ProjectId) -> AppResult<()> {
    let p = state.store.require_project(id)?;
    if !p.path.exists() {
        return Err(AppError::not_found("Moved or deleted")
            .with_action(tw_core::ErrorAction::Locate)
            .with_detail(p.path.display().to_string()));
    }
    crate::services::files::reveal_item(&p.path).map_err(|e| {
        if e.message.contains(tw_core::words::FILE_MANAGER) {
            e
        } else {
            AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER)).with_detail(e.to_string())
        }
    })
}

/// "Locate…" on a project whose folder moved: re-register the new folder.
#[tauri::command]
#[specta::specta]
pub async fn projects_locate(state: State<'_, AppState>, id: ProjectId, path: PathBuf) -> AppResult<ProjectSummary> {
    svc::locate(&state, id, path).await
}

/// Existing Typst folder → adds `thesis.toml` and registers it.
#[tauri::command]
#[specta::specta]
pub async fn projects_import_folder(state: State<'_, AppState>, path: PathBuf) -> AppResult<ProjectSummary> {
    svc::import_folder(&state, path).await
}
