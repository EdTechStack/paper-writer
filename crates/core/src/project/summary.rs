//! IPC-facing project types (projects home 00B, switcher 00E, new-project sheet 00C).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::{EngineKind, Language, ProjectKind, ProjectStatus};
use crate::ProjectId;

/// One row in the registry, enriched with what the cards show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ProjectSummary {
    pub id: ProjectId,
    pub path: PathBuf,
    pub title: String,
    pub short_title: Option<String>,
    pub kind: ProjectKind,
    pub status: ProjectStatus,
    pub engine: EngineKind,
    pub engine_version: String,
    pub template_id: String,
    pub template_variant: Option<String>,
    pub language: Language,
    pub field: Option<String>,
    pub due: Option<NaiveDate>,
    pub last_opened: Option<DateTime<Utc>>,
    pub last_edited: Option<DateTime<Utc>>,
    pub word_count: Option<u32>,
    pub page_count: Option<u32>,
    /// One entry per outline chapter: 0.0–1.0 share done (drives the 6 segmented bars).
    pub chapter_progress: Vec<f32>,
    /// 1-based index of the chapter currently being written ("Chapter 3 of 6").
    pub current_chapter: Option<u32>,
    /// `twthumb://project/<id>?h=<rev>` once a thumbnail exists.
    pub thumbnail_url: Option<String>,
    /// Folder no longer exists ("Moved or deleted · Locate…").
    pub missing: bool,
    pub archived: bool,
    /// Foreign LaTeX folders (no app-written `[engine.latex]`) still need setup; the
    /// Set up sheet turns them into normal editable projects (Issue 6b).
    pub read_only: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectFilter {
    #[default]
    All,
    Theses,
    PapersReports,
    Archive,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectSort {
    #[default]
    Recent,
    DueDate,
    Alphabetical,
}

/// Sidebar counts (00B: All Projects 7, Theses 3, Papers & Reports 4, Archive 2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ProjectCounts {
    pub all: u32,
    pub theses: u32,
    pub papers_reports: u32,
    pub archive: u32,
    /// ACROSS PROJECTS (filled by Issue 3; 0 until then outside demo mode).
    pub all_papers: u32,
    pub all_notes: u32,
    pub templates: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ProjectList {
    pub projects: Vec<ProjectSummary>,
    pub counts: ProjectCounts,
}

/// Input of `projects_create` (00C).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct CreateProjectParams {
    pub title: String,
    pub kind: ProjectKind,
    pub engine: EngineKind,
    pub template_id: String,
    pub template_variant: Option<String>,
    pub field: Option<String>,
    pub due: Option<NaiveDate>,
    pub language: Language,
    /// Parent folder; `None` = settings default (`~/Thesis`).
    pub location: Option<PathBuf>,
    /// Bind the repo prepared during onboarding 11F / create one if GitHub is connected.
    pub github: Option<GithubBinding>,
    /// Citation style id from `tw_core::citation`; `None` = template default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub citation_style: Option<String>,
    /// Body font family; only templates with `[typography]` support it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub body_font: Option<String>,
    /// Body size in pt; only templates with `[typography]` support it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub body_size: Option<f64>,
    /// Switched-on document part keys (in template order); `None` = template defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub parts: Option<Vec<String>>,
    /// Target page count written to `thesis.toml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub page_limit: Option<u32>,
    /// Abstract languages in page order; only templates with the abstract `languages` option support it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub abstract_languages: Option<Vec<String>>,
}

/// What each project kind is, how long it usually is and what it contains
/// (New Project step 1). Data, never a made-up list in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ProjectKindInfo {
    pub kind: ProjectKind,
    /// Plain name: "Master's thesis".
    pub label: String,
    /// Usual length: "60–100 pages".
    pub pages: String,
    /// What is inside: "Title page, abstract, chapters, declaration."
    pub contains: String,
}

/// New Project options for all six project kinds, in design order.
pub fn project_kinds() -> Vec<ProjectKindInfo> {
    let info = |kind, label: &str, pages: &str, contains: &str| ProjectKindInfo {
        kind,
        label: label.into(),
        pages: pages.into(),
        contains: contains.into(),
    };
    vec![
        info(
            ProjectKind::MastersThesis,
            "Master's thesis",
            "60–100 pages",
            "Title page, abstract, chapters, declaration.",
        ),
        info(
            ProjectKind::BachelorsThesis,
            "Bachelor's thesis",
            "30–60 pages",
            "Title page, abstract, chapters, declaration.",
        ),
        info(
            ProjectKind::PhdDissertation,
            "PhD thesis",
            "150–300 pages",
            "Title page, abstract, parts and chapters, publications.",
        ),
        info(ProjectKind::Paper, "Paper", "6–12 pages", "Title, abstract, two columns, references."),
        info(ProjectKind::SeminarReport, "Seminar report", "10–20 pages", "Title page, sections, references."),
        info(ProjectKind::Expose, "Exposé", "3–10 pages", "Question, method, schedule, references."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_have_data_for_every_purpose() {
        let all = project_kinds();
        assert_eq!(all.len(), ProjectKind::ALL.len());
        for kind in ProjectKind::ALL {
            let row = all.iter().find(|k| k.kind == kind).unwrap_or_else(|| panic!("no info for {kind:?}"));
            assert!(!row.label.is_empty() && !row.pages.is_empty() && !row.contains.is_empty());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct GithubBinding {
    /// Existing remote to push to (`https://github.com/<owner>/<name>.git`), or `None` to create `<slug>`.
    pub remote: Option<String>,
    pub private: bool,
}
