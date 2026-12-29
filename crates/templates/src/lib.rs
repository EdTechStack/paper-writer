//! Template package format (Issue 1 §6.1), registry, university matching and
//! project scaffolding.

pub mod blocks;
pub mod config;
pub mod embedded;
pub mod import;
pub mod latex_config;
pub mod model;
pub mod package;
pub mod parts;
pub mod registry;
pub mod scaffold;
pub mod university;

pub use embedded::ensure_builtin;
pub use import::{Imported, import};
pub use model::*;
pub use package::{FieldTarget, LatexTemplate, Placement, Side, TemplateManifest, tw_package_spec};
pub use registry::{default_template, latex_default_template, list, preview_bytes, preview_document, template_dir};
pub use scaffold::{
    OwnStyle, Scaffold, ScaffoldFile, ScaffoldRequest, body_sizes, scaffold_project, thumbnail_path, validate_body_size,
};
pub use university::match_university;

/// Our corrected MLA file, copied to [`MLA_PATH`] in projects that use MLA.
/// Source: citation-style-language/styles (CC BY-SA 3.0, authors in the file),
/// with the citation layout fixed to print `(Khan 4)`, not `(Khan, 4)`.
pub const MLA_CSL: &str = include_str!("../resources/mla.csl");
/// Project-relative path of the corrected MLA style.
pub const MLA_PATH: &str = "styles/mla.csl";

/// The default university template (unofficial, University of Münster).
pub const MUENSTER_ID: &str = "uni-ms-thesis";
/// Built-in template embedded in the app (offline fallback).
pub const PLAIN_REPORT_ID: &str = "plain-report";
/// Our LaTeX thesis template (Issue 6 §5).
pub const LATEX_THESIS_ID: &str = "latex-thesis";
pub const ACL_PAPER_ID: &str = "acl-paper";
pub const IEEE_CONFERENCE_ID: &str = "ieee-conference";
pub const LATEX_BLANK_ID: &str = "latex-blank";
/// Blank one-page Typst document (Issue 12 §4).
pub const TYPST_BLANK_ID: &str = "typst-blank";
/// Every built-in LaTeX template, in gallery order.
pub const LATEX_TEMPLATE_IDS: [&str; 4] = [LATEX_THESIS_ID, ACL_PAPER_ID, IEEE_CONFERENCE_ID, LATEX_BLANK_ID];
