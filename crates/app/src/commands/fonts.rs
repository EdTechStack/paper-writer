//! Issue 11 §8 fonts: the list for New Project and Document Settings, and
//! what choosing a font does (copied into the project's `fonts/` folder).

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::citation::CitationKind;
use tw_core::project::{EngineKind, ProjectKind};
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

/// One `[[front_matter]]` entry of a template (Issue 11 §8, New Project 18M).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct TemplatePartFact {
    pub key: String,
    /// Template label ("Abstract", "List of figures", …).
    pub label: String,
    /// On by default for a new project.
    pub default: bool,
    /// Offered as a switch on the New Project fonts page (generated slots like
    /// `toc` and `bibliography` are not switched there).
    pub toggle: bool,
}

/// A citation style the template fixes (ACL, IEEE, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FixedStyleFact {
    /// Picker id (`plainnat`, `ieee`, …).
    pub id: String,
    /// Plain name ("ACL", "IEEE").
    pub name: String,
    pub kind: CitationKind,
}

/// Facts a template + variant gives New Project, read from its `TemplateManifest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TemplateFacts {
    pub engine: EngineKind,
    pub kinds: Vec<ProjectKind>,
    pub parts: Vec<TemplatePartFact>,
    /// Always-on parts (`toc`, `bibliography`) that ride along when parts are set.
    pub always_parts: Vec<String>,
    /// Languages the abstract supports (`en`, `de`; empty = no second abstract).
    pub abstract_languages: Vec<String>,
    pub typical_fonts: Vec<String>,
    pub default_font: Option<String>,
    pub default_size: Option<f64>,
    /// Plain reason when the template fixes its font (pdfLaTeX or fixed font).
    pub fixed_font_reason: Option<String>,
    /// Styles the template prints well, in display order (first = template default).
    pub citation_styles: Vec<String>,
    pub fixed_style: Option<FixedStyleFact>,
    /// Body sizes the template allows in pt; empty = the template sets its size.
    pub sizes: Vec<f64>,
}

/// `fonts_list`: families, the fixed-font reason (if any), sizes allowed and the
/// template facts for New Project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FontsList {
    pub families: Vec<FontFamilyInfo>,
    /// Template's usual families in template order.
    pub typical: Vec<String>,
    /// `Some` when the template cannot use a chosen font (pdfLaTeX or fixed font).
    pub fixed: Option<String>,
    /// Body sizes in pt (6–24 in 0.5 steps, or 10/11/12 for a standard LaTeX class).
    pub sizes: Vec<f64>,
    /// Template facts (parts, styles, abstract languages, defaults) when known.
    pub facts: Option<TemplateFacts>,
}

/// Font families for New Project (`template_id`, optional `template_variant`) or
/// Document Settings (`project_id`).
#[tauri::command]
#[specta::specta]
pub async fn fonts_list(
    state: State<'_, AppState>,
    project_id: Option<ProjectId>,
    template_id: Option<String>,
    template_variant: Option<String>,
) -> AppResult<FontsList> {
    crate::services::fonts::list(&state, project_id, template_id, template_variant).await
}
