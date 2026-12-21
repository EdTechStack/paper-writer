//! Issue 6b: adopt an existing LaTeX folder (Set up sheet). Thin; logic in `services::adopt`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{
    AppResult, ProjectId,
    project::{BibTool, LatexCompiler, ProjectKind, ProjectSummary},
};

use crate::services::adopt as svc;
use crate::state::AppState;

/// Why the compiler was picked (hint under the Compiler select).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum CompilerReason {
    /// `% !TEX program = …` magic comment.
    MagicComment,
    /// `fontspec` / `unicode-math` in the preamble → LuaLaTeX.
    Fontspec,
    /// Nothing found: pdfLaTeX, the default for imported projects.
    Default,
}

/// What the Set up sheet shows for a folder (detected values, user-changeable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct AdoptDetection {
    /// Absolute folder.
    pub path: String,
    /// "~/Thesis/seminar-thesis" style display path.
    pub path_display: String,
    /// Set when the folder is already in the project list (old read-only project).
    pub registered: Option<ProjectId>,
    /// From `\title{}` (plain text), else the folder name.
    pub title: String,
    pub kind: ProjectKind,
    /// Project-relative `.tex` files with `\documentclass` + `\begin{document}`; empty = none found.
    pub main_candidates: Vec<String>,
    /// Default pick (`% !TEX root`, `main.tex`, `thesis.tex`, else the first candidate).
    pub main: Option<String>,
    pub compiler: LatexCompiler,
    pub compiler_reason: CompilerReason,
    pub bibliography: BibTool,
    /// Chapter files in the main file's `\include`/`\input` order (project-relative).
    pub chapters: Vec<String>,
    /// Project-relative `.bib` files.
    pub bib_files: Vec<String>,
    /// Entries across `bib_files` (summary line: "… 86 references will be added to your Library").
    pub bib_entries: u32,
}

/// The Set up sheet's choices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct AdoptParams {
    /// Absolute folder (from `AdoptDetection.path`).
    pub path: String,
    pub title: String,
    pub kind: ProjectKind,
    /// Project-relative main file.
    pub main: String,
    pub compiler: LatexCompiler,
    pub bibliography: BibTool,
}

/// `None` = not a LaTeX folder that needs setup (the caller falls back to `projects_import_folder`).
#[tauri::command]
#[specta::specta]
pub async fn adopt_detect(state: State<'_, AppState>, path: PathBuf) -> AppResult<Option<AdoptDetection>> {
    svc::detect(&state, path).await
}

/// Write `thesis.toml` (+ `.gitignore` if none), start history, import `.bib` entries, register.
#[tauri::command]
#[specta::specta]
pub async fn adopt_apply(state: State<'_, AppState>, params: AdoptParams) -> AppResult<ProjectSummary> {
    svc::apply(&state, params).await
}
