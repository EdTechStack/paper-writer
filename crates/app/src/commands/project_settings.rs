//! Settings › This project (Issue 13 §4): what `thesis.toml` holds, so it travels with the project.

use std::path::PathBuf;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{
    AppError, AppResult, ProjectId,
    project::{ProjectKind, ProjectStatus},
};

use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ProjectSettings {
    pub kind: ProjectKind,
    pub field: Option<String>,
    pub due: Option<NaiveDate>,
    pub page_limit: Option<u32>,
    pub status: ProjectStatus,
    pub folder: PathBuf,
    /// Spell-check languages only for this project; `None` = same as all projects.
    pub spell_languages: Option<Vec<String>>,
    /// Default export only for this project (preset id); `None` = same as all projects.
    pub default_preset: Option<String>,
}

/// One changed setting; for the two overrides `None` = use the general setting again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "setting", content = "value", rename_all = "snake_case")]
pub enum ProjectSettingChange {
    Kind(ProjectKind),
    Field(Option<String>),
    Due(Option<NaiveDate>),
    PageLimit(Option<u32>),
    Status(ProjectStatus),
    SpellLanguages(Option<Vec<String>>),
    DefaultPreset(Option<String>),
}

#[tauri::command]
#[specta::specta]
pub async fn project_settings_get(_state: State<'_, AppState>, _project_id: ProjectId) -> AppResult<ProjectSettings> {
    // LATER(issue-13): slice `settings-core`.
    Err(AppError::internal("Project settings are not available yet"))
}

/// Write one setting to the project's `thesis.toml`; returns the settings as they are now.
#[tauri::command]
#[specta::specta]
pub async fn project_settings_update(
    _state: State<'_, AppState>,
    _project_id: ProjectId,
    _change: ProjectSettingChange,
) -> AppResult<ProjectSettings> {
    // LATER(issue-13): slice `settings-core`.
    Err(AppError::internal("Project settings are not available yet"))
}
