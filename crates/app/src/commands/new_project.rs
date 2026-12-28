//! Issue 11 New Project (flow): default engine, kind data and the live page preview.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::AppResult;
use tw_core::project::{CreateProjectParams, EngineKind, ProjectKind, ProjectKindInfo, project_kinds};

use crate::state::AppState;

/// One page picture of the preview. `image` is a PNG data URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NewProjectPreviewPage {
    /// `title`, `contents`, `chapter`, a part key (`abstract`, `list-of-figures`, …)
    /// or `template` for the ready-made picture.
    pub key: String,
    /// Plain label ("Title page", "Contents", "First chapter", "List of figures").
    pub label: String,
    /// `data:image/png;base64,…`
    pub image: String,
}

/// Why a preview is the ready-made template picture instead of a live page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum NewProjectPreviewReason {
    /// LaTeX uses the ready-made template picture.
    Latex,
    /// The template is not installed yet.
    TemplateMissing,
    /// The Typst compiler is not installed yet.
    EngineMissing,
    /// The live page did not compile.
    Failed,
}

/// `new_project_preview`: pages as pictures for the current choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct NewProjectPreview {
    /// `true` = compiled live with the Typst engine; `false` = ready-made template picture.
    pub live: bool,
    /// The pages use sample text, not the user's text.
    pub sample: bool,
    pub pages: Vec<NewProjectPreviewPage>,
    /// Why the picture is ready-made (LaTeX, template/engine missing, failed).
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

/// Live page preview for the choices in `params`. Newest request wins; older ones are cancelled.
#[tauri::command]
#[specta::specta]
pub async fn new_project_preview(
    state: State<'_, AppState>,
    params: CreateProjectParams,
) -> AppResult<NewProjectPreview> {
    crate::services::new_project_preview::preview(&state, params).await
}

/// Stop the warm preview engine and remove the scratch folder (flow closed).
#[tauri::command]
#[specta::specta]
pub async fn new_project_preview_close(state: State<'_, AppState>) -> AppResult<()> {
    crate::services::new_project_preview::close(&state).await
}
