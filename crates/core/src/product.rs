//! Product identity: name, ids and public URLs (Issue 7). Every Rust use of the
//! product name or a project URL reads these constants; the UI gets them via
//! `app_about`. The `LEGACY_*` values are the pre-rename identity ("Thesis
//! Writer"); code that reads old data back must keep accepting them.

/// User-visible product name.
pub const NAME: &str = "Paper Writer";
/// macOS bundle identifier (reverse DNS of the project's GitHub Pages domain).
pub const BUNDLE_ID: &str = "io.github.edtechstack.paperwriter";
/// Executable name.
pub const BINARY: &str = "paper-writer";

/// `owner/name` of the public source + releases repository.
pub const REPO: &str = "EdTechStack/paper-writer";
pub const REPO_URL: &str = "https://github.com/EdTechStack/paper-writer";
/// GitHub Pages site (landing page).
pub const SITE_URL: &str = "https://edtechstack.github.io/paper-writer/";
/// User docs on the site.
pub const DOCS_URL: &str = "https://edtechstack.github.io/paper-writer/docs/";
pub const DISCUSSIONS_URL: &str = "https://github.com/EdTechStack/paper-writer/discussions";
/// New-issue page; append `?template=bug_report.yml&version=…&os=…&engine=…`.
pub const ISSUES_NEW_URL: &str = "https://github.com/EdTechStack/paper-writer/issues/new";
/// Topic set on the user's thesis backup repositories.
pub const GITHUB_TOPIC: &str = "paper-writer";

/// Pre-rename identity (renamed 2026-12-09). Read-only compatibility.
pub const LEGACY_NAME: &str = "Thesis Writer";
pub const LEGACY_BUNDLE_ID: &str = "app.thesiswriter.desktop";
pub const LEGACY_GITHUB_TOPIC: &str = "thesis-writer";

/// File name of the Typst engine sidecar inside its component folder.
pub const ENGINE_FILE: &str = if cfg!(windows) { "tw-typst-engine.exe" } else { "tw-typst-engine" };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_derived_from_repo() {
        assert_eq!(REPO_URL, format!("https://github.com/{REPO}"));
        assert!(DOCS_URL.starts_with(SITE_URL));
        assert!(DISCUSSIONS_URL.starts_with(REPO_URL));
        assert!(ISSUES_NEW_URL.starts_with(REPO_URL));
    }
}
