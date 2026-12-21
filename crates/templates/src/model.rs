use serde::{Deserialize, Serialize};
use tw_core::project::{EngineKind, ProjectKind};

/// One gallery card (00D) = one template variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TemplateInfo {
    pub id: String,
    pub version: String,
    pub variant: Option<String>,
    /// "Uni Münster: Master's Thesis"
    pub name: String,
    /// Short name for selects: "Uni Münster"
    pub short_name: String,
    pub engine: EngineKind,
    pub kinds: Vec<ProjectKind>,
    /// "Default" | "University" | "Built-in" | "acl.sty" | "IEEEtran"
    pub badge: Option<String>,
    /// Render the badge in mono (LaTeX class names).
    pub badge_mono: bool,
    pub unofficial: bool,
    /// "Florian Bohlken · MIT · github.com/Flibbo/uni-ms-tt"
    pub credit: Option<String>,
    pub universities: Vec<String>,
    /// Component is installed locally (else creating a project installs it first).
    pub installed: bool,
    pub download_size: u64,
    /// `twthumb://template/<id>/<variant>` (generated preview.png)
    pub preview_url: Option<String>,
    /// Placeholder entry (kept for older galleries; real templates are false).
    pub coming_soon: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct UniversityMatch {
    pub template_id: String,
    /// Chip copy: "Münster template available"
    pub label: String,
    pub unofficial: bool,
    /// "Community template, not endorsed by the University of Münster. Check your examination office's requirements."
    pub disclaimer: Option<String>,
    /// Canonical university name (e.g. "University of Münster").
    pub university: String,
}
