//! Issue 11 New Project (flow): default engine, kind data and the live page preview.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::AppResult;
use tw_core::project::{CreateProjectParams, EngineKind, ProjectKind, ProjectKindInfo, project_kinds};

use crate::commands::engine::PageInfo;
use crate::state::AppState;

/// A page the preview can name: `title`, `contents`, `chapter` or a part key (`abstract`, `list-of-figures`, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NewProjectPreviewMark {
    pub key: String,
    /// 0-based page.
    pub page: u32,
}

/// Why a preview shows the template's ready-made pages instead of live ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum NewProjectPreviewReason {
    /// LaTeX is not installed, or its pages are still being built.
    Latex,
    /// The template is not installed yet.
    TemplateMissing,
    /// The Typst compiler is not installed yet.
    EngineMissing,
    /// The live page did not compile.
    Failed,
}

/// `new_project_preview`: every page of the sample document for the current choices. The page
/// images are at `twpreview://new-project/<page>.svg?h=<hash>&s=<scale>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NewProjectPreview {
    /// `true` = compiled for these choices; `false` = the template's ready-made pages.
    pub live: bool,
    /// LaTeX needs seconds: these pages stand in (ready-made, or one quick pass), ask again with `build`.
    pub building: bool,
    pub pages: Vec<PageInfo>,
    pub marks: Vec<NewProjectPreviewMark>,
    /// Why the pages are ready-made (LaTeX, template/engine missing, failed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub reason: Option<NewProjectPreviewReason>,
    /// Faces of the chosen font that are missing: `bold`, `italic`, `bold italic`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub missing_faces: Vec<String>,
}

/// What each project kind is, how long it usually is and what it contains.
#[tauri::command]
#[specta::specta]
pub async fn new_project_kinds() -> AppResult<Vec<ProjectKindInfo>> {
    Ok(project_kinds())
}

/// Engine for a new project (G11): last created project, else onboarding, else Typst.
#[tauri::command]
#[specta::specta]
pub async fn new_project_default_engine(state: State<'_, AppState>) -> AppResult<EngineKind> {
    Ok(crate::services::projects::default_engine(&state))
}

/// Name of the folder `projects_create` would make for this title, kind and place.
#[tauri::command]
#[specta::specta]
pub async fn new_project_folder(
    state: State<'_, AppState>,
    title: String,
    kind: ProjectKind,
    location: Option<PathBuf>,
) -> AppResult<String> {
    let parent = crate::services::projects::parent_dir(&state, location.as_deref());
    let dir = tw_core::project::fs::new_project_dir(&parent, &title, kind);
    Ok(dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Sample pages for the choices in `params`. Newest request wins; older ones are cancelled.
/// LaTeX answers at once with ready-made pages unless `build` allows a compile of some seconds.
#[tauri::command]
#[specta::specta]
pub async fn new_project_preview(
    state: State<'_, AppState>,
    params: CreateProjectParams,
    build: bool,
) -> AppResult<NewProjectPreview> {
    crate::services::new_project_preview::preview(&state, params, build).await
}

/// Stop the warm preview engine and remove the scratch folder (flow closed).
#[tauri::command]
#[specta::specta]
pub async fn new_project_preview_close(state: State<'_, AppState>) -> AppResult<()> {
    crate::services::new_project_preview::close(&state).await
}
