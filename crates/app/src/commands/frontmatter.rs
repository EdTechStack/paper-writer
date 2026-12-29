//! Issue 2 IPC contract, part 4: Document Settings (04A; "Title & Front Matter" in Issue 2). Every change is an
//! AST-precise edit of `template.typ` applied through the `DocumentStore` (so it
//! is undoable in an open editor via `doc://patched`, recompiles, and shows in
//! History). Conventions: see `commands::write`.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::frontmatter as svc;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FrontMatterForm {
    pub template: TemplateBadge,
    /// TITLE PAGE rows, from the template's `[[fields]]`.
    pub fields: Vec<FormField>,
    /// DOCUMENT PARTS rows in reading order: every `side = before` row, then every
    /// `side = after` row (the UI draws the fixed "Main text" row between them).
    pub front_matter: Vec<FrontMatterRow>,
    /// Chapters in `thesis.toml [outline]` ("Main text · 6 chapters").
    pub chapter_count: u32,
    pub typography: Typography,
    /// `template.typ` doesn't parse: show an inline note and freeze the form.
    pub parse_error: Option<ParseError>,
    /// `template.typ`
    pub path: String,
    /// Rev of `template.typ` this form was read from.
    pub rev: u64,
    /// Compiler section (LaTeX projects only, Issue 6 §4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub latex: Option<LatexCompilerForm>,
}

/// Document Settings › Compiler (04A-tex).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LatexCompilerForm {
    pub spec: tw_core::project::LatexSpec,
    /// Pinned TeX version: `tex-2026` or `system`.
    pub version: String,
    /// Choices for the version select (`tex-2026`, …, `system` when an own installation exists).
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TemplateBadge {
    pub id: String,
    /// "Uni Münster"
    pub name: String,
    pub version: String,
    pub variant: Option<String>,
    pub unofficial: bool,
    /// Tooltip for the "Unofficial" pill.
    pub disclaimer: Option<String>,
    /// Newer installed adapter version → "Update template".
    pub update_available: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FormField {
    /// Key in `config` (`title`, `first-assessor`).
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    /// Icon name for `iconByName` (`title`, `person`, `cap`, …).
    pub icon: String,
    pub multiline: bool,
    pub optional: bool,
    /// `select` options.
    pub options: Vec<String>,
    pub value: FieldValue,
    pub placeholder: Option<String>,
    /// UTF-16 range of the value expression in `template.typ` (focus ⇄ preview, click-to-field).
    pub from: Option<u32>,
    pub to: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Text,
    Email,
    Select,
    Date,
    /// Read-only (University for Münster).
    Fixed,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FieldValue {
    Text {
        value: String,
    },
    /// `YYYY-MM-DD`
    Date {
        value: String,
    },
    Auto,
    None,
    /// Project-relative image path (the logo); `auto` template default shows as `Auto`.
    Image {
        path: String,
    },
    /// Not editable in the form (shown as code).
    Raw {
        source: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FrontMatterRow {
    pub key: String,
    pub label: String,
    pub enabled: bool,
    /// `false` → no drag handle (Münster: Abstract, Table of contents, Bibliography).
    pub movable: bool,
    /// Where the part currently is (Issue 2b §B9).
    pub side: PartSide,
    /// Where the template allows it (`template.toml [[front_matter]] placement`).
    pub placement: PartPlacement,
    /// Info hint ("Check the exact wording required by your examination office.").
    pub hint: Option<String>,
    /// Abstract "EN + DE" menu.
    pub languages: Option<LanguageChoice>,
    /// Table of contents "− Depth 2 +".
    pub depth: Option<DepthChoice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LanguageChoice {
    pub options: Vec<String>,
    pub selected: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct DepthChoice {
    pub min: u32,
    pub max: u32,
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Typography {
    pub body_font: String,
    pub body_size: f64,
    pub citation_style: String,
    pub font_options: Vec<String>,
    pub size_options: Vec<f64>,
    pub citation_styles: Vec<CitationStyleOption>,
    /// Publisher template sets the style (ACL, IEEE); the row is read-only.
    pub set_by_template: bool,
    /// Faces of the chosen font that are missing: `bold`, `italic`, `bold italic`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub missing_faces: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CitationStyleOption {
    /// `ieee`
    pub id: String,
    /// "IEEE — numeric [1]"
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ParseError {
    pub message: String,
    /// 1-based line in `template.typ`.
    pub line: Option<u32>,
}

/// Before or after the main text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PartSide {
    Before,
    After,
}

/// Which side(s) a part may be dropped on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PartPlacement {
    Before,
    After,
    Either,
}

/// DOCUMENT PARTS state to write: the vector order is the new reading order
/// (within each side); `side` moves a part across the main text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FrontMatterUpdate {
    pub key: String,
    pub side: PartSide,
    pub enabled: bool,
    pub languages: Option<Vec<String>>,
    pub depth: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TemplateOption {
    pub id: String,
    pub variant: Option<String>,
    /// "Uni Münster: Master's Thesis"
    pub name: String,
    pub unofficial: bool,
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SwitchTemplateResult {
    /// Labels of fields the new template doesn't have (listed in the confirmation popover).
    pub lost_fields: Vec<String>,
    /// `false` for the dry run (`confirm = false`).
    pub applied: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn frontmatter_get(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<FrontMatterForm> {
    svc::get(&state, project_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn frontmatter_set_field(
    state: State<'_, AppState>,
    project_id: ProjectId,
    key: String,
    value: FieldValue,
) -> AppResult<FrontMatterForm> {
    svc::set_field(&state, project_id, &key, value).await
}

#[tauri::command]
#[specta::specta]
pub async fn frontmatter_set_front_matter(
    state: State<'_, AppState>,
    project_id: ProjectId,
    rows: Vec<FrontMatterUpdate>,
) -> AppResult<FrontMatterForm> {
    svc::set_front_matter(&state, project_id, rows).await
}

#[tauri::command]
#[specta::specta]
pub async fn frontmatter_set_typography(
    state: State<'_, AppState>,
    project_id: ProjectId,
    body_font: Option<String>,
    body_size: Option<f64>,
    citation_style: Option<String>,
) -> AppResult<FrontMatterForm> {
    svc::set_typography(&state, project_id, body_font, body_size, citation_style).await
}

/// Copy an SVG/PNG/PDF into `figures/` and point the logo field at it.
#[tauri::command]
#[specta::specta]
pub async fn frontmatter_set_logo(
    state: State<'_, AppState>,
    project_id: ProjectId,
    source: String,
) -> AppResult<FrontMatterForm> {
    svc::set_logo(&state, project_id, &source).await
}

#[tauri::command]
#[specta::specta]
pub async fn frontmatter_template_options(
    state: State<'_, AppState>,
    project_id: ProjectId,
) -> AppResult<Vec<TemplateOption>> {
    svc::template_options(&state, project_id).await
}

/// Switch template/variant, mapping fields by key. `confirm = false` = dry run.
#[tauri::command]
#[specta::specta]
pub async fn frontmatter_switch_template(
    state: State<'_, AppState>,
    project_id: ProjectId,
    template_id: String,
    variant: Option<String>,
    confirm: bool,
) -> AppResult<SwitchTemplateResult> {
    svc::switch_template(&state, project_id, &template_id, variant.as_deref(), confirm).await
}

/// Document Settings › Compiler: writes `[engine.latex]` + `[engine] version`
/// and restarts the project's LaTeX host.
#[tauri::command]
#[specta::specta]
pub async fn frontmatter_set_compiler(
    state: State<'_, AppState>,
    project_id: ProjectId,
    spec: tw_core::project::LatexSpec,
    version: String,
) -> AppResult<FrontMatterForm> {
    crate::services::latex_project::set_compiler(&state, project_id, spec, version).await
}
