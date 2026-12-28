//! Issue 11 §8 fonts: the list for New Project and Document Settings, and
//! what choosing a font does (copied into the project's `fonts/` folder).

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::state::AppState;

/// File names of one family's four usual faces (the files in `fonts/` when the
/// font lives in the project, else the font folder / system file name).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FontFiles {
    pub regular: Option<String>,
    pub bold: Option<String>,
    pub italic: Option<String>,
    pub bold_italic: Option<String>,
    /// Face index inside a `.ttc`/`.otc` collection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub regular_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub bold_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub italic_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub bold_italic_index: Option<u32>,
}

/// One font family in `fonts_list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FontFamilyInfo {
    pub name: String,
    /// In the template's `[typography] body_font` list.
    pub typical: bool,
    /// Shipped with the installed `fonts-thesis` package.
    pub bundled: bool,
    /// Stored in the project's `fonts/` folder.
    pub in_project: bool,
    /// Found in this computer's font folders.
    pub installed: bool,
    pub files: FontFiles,
    /// Faces this family does not have: `bold`, `italic`, `bold italic`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub missing_faces: Vec<String>,
}

/// `fonts_list`: families, the fixed-font reason (if any) and sizes allowed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FontsList {
    pub families: Vec<FontFamilyInfo>,
    /// Template's usual families in template order.
    pub typical: Vec<String>,
    /// `Some` when the template cannot use a chosen font (pdfLaTeX or fixed font).
    pub fixed: Option<String>,
    /// Body sizes in pt (6–24 in 0.5 steps, or 10/11/12 for a standard LaTeX class).
    pub sizes: Vec<f64>,
}

/// Font families for New Project (`template_id`) or Document Settings (`project_id`).
#[tauri::command]
#[specta::specta]
pub async fn fonts_list(
    state: State<'_, AppState>,
    project_id: Option<ProjectId>,
    template_id: Option<String>,
) -> AppResult<FontsList> {
    crate::services::fonts::list(&state, project_id, template_id).await
}
