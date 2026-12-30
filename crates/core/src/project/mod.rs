//! Project folder layout (overview §5.2), the `thesis.toml` manifest and the
//! IPC-facing project summary types.

pub mod codes;
pub mod edit;
pub mod fs;
pub mod manifest;
pub mod summary;

pub use codes::code;
pub use edit::*;
pub use fs::{Project, ProjectFiles, ensure_gitignore_lines, read_manifest};
pub use manifest::*;
pub use summary::*;

pub const MANIFEST_FILE: &str = "thesis.toml";
/// Library collections (Issue 4 §1.2): Papers data, moved out of `thesis.toml`.
pub const COLLECTIONS_FILE: &str = "library/collections.toml";
/// Files are `\n` on disk on every system, so a Mac and a Windows computer that share a
/// project never see whole-file changes.
pub const GITATTRIBUTES: &str =
    "* text=auto eol=lf\n*.pdf binary\n*.png binary\n*.jpg binary\n*.jpeg binary\n*.gif binary\n*.webp binary\n";
pub const GITIGNORE: &str = "exports/\n.thesis/\nlibrary/pdf/\n.DS_Store\n*.toml.bak\n*.toml.corrupt\n\
*.aux\n*.log\n*.out\n*.toc\n*.lof\n*.lot\n*.bbl\n*.blg\n*.bcf\n*.run.xml\n*.synctex.gz\n*.fdb_latexmk\n*.fls\n*.xdv\n";

/// Typst version pinned into new/imported projects when no template says otherwise.
pub const DEFAULT_TYPST_VERSION: &str = "0.15.1";
