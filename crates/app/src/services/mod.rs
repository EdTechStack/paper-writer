//! Orchestration across domain crates that doesn't belong to any single one
//! (e.g. project creation = templates scaffold → core folder → store registry →
//! vcs → github). Commands stay thin and call into here; the headless smoke flow
//! uses the same functions.

pub mod adopt;
pub mod backup;
pub mod blocks;
pub mod browser_connect;
pub mod browser_inbox;
pub mod citation_context;
pub mod citation_style;
pub mod diagnostics;
pub mod diff;
pub mod export;
pub mod files;
pub mod fonts;
pub mod frontmatter;
pub mod import;
pub mod latex;
pub mod latex_project;
pub mod library;
pub mod library_citations;
pub mod library_cites;
pub mod library_index;
pub mod library_pdf;
pub mod new_project_preview;
mod new_project_sample;
pub mod notes;
pub mod overleaf;
pub mod printed_pages;
pub mod project_settings;
pub mod projects;
pub mod reader;
pub mod search;
pub mod sync;
pub mod template_preview;
pub mod thumbnails;
pub mod unfilled;
pub mod updater;
pub mod vcs;
pub mod write;

use tw_core::{AppError, AppResult};

/// Run blocking work (disk, SQLite, git) off the async runtime.
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::internal("Background task failed").with_detail(e.to_string()))?
}
