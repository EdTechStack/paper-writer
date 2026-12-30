//! `#[tauri::command] #[specta::specta] async fn domain_verb(...) -> Result<T, AppError>`
//! (overview §6). Register every command in `crate::specta_builder()`.

pub mod about;
pub mod adopt;
pub mod app;
pub mod blocks;
pub mod browser;
pub mod citations;
pub mod components;
pub mod diff;
pub mod engine;
pub mod export;
pub mod files;
pub mod fonts;
pub mod frontmatter;
pub mod github;
pub mod history;
pub mod import;
pub mod latex;
pub mod library;
pub mod new_project;
pub mod notes;
pub mod outline;
pub mod overleaf;
pub mod palette;
pub mod perf;
pub mod project_settings;
pub mod projects;
pub mod reader;
pub mod recovery;
pub mod research_settings;
pub mod settings;
pub mod shortcuts;
pub mod sync;
pub mod templates;
pub mod updater;
pub mod write;
