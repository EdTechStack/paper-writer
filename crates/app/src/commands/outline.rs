//! Issue 2 IPC contract, part 3: sidebar OUTLINE (03A) and spell check.
//! Conventions: see `commands::write`.

use serde::{Deserialize, Serialize};
use tauri::State;
use tw_core::{AppResult, ProjectId};

use crate::services::write as svc;
use crate::state::AppState;

/// `outline://changed`: chapters, titles, targets or word counts changed
/// (emitted debounced ~1 s after edits, and after outline commands). UI refetches `outline_get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "outline://changed")]
pub struct OutlineChanged {
    pub project_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct OutlineDto {
    pub chapters: Vec<ChapterDto>,
    /// Sum of chapter words (status bar "total" mode).
    pub total_words: u32,
    /// Switched-on document parts with their own file, in reading order, shown above
    /// the chapters (Abstract, Acknowledgements). Generated parts (contents, lists,
    /// bibliography) are not listed.
    pub parts_before: Vec<OutlinePartDto>,
    /// Same for the parts after the main text (Appendix, …).
    pub parts_after: Vec<OutlinePartDto>,
    /// Level of the document's top heading: 1 = chapter, 2 = section
    /// (article classes; the document bar says "New section", "Section 3").
    pub top_level: u32,
}

/// A document part the user writes, in the sidebar OUTLINE (clicking opens its file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct OutlinePartDto {
    /// `[[front_matter]]` key (`abstract`, `list-of-figures`).
    pub key: String,
    /// "Abstract", "List of figures".
    pub label: String,
    /// Project files of this part (never empty), e.g. `abstract.typ` + `abstract-de.typ` for EN + DE.
    pub files: Vec<PartFileDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PartFileDto {
    pub path: String,
    /// Language label when the part has one file per language ("English", "Deutsch").
    pub label: Option<String>,
    /// UTF-16 offset of the part inside `path` when it shares a file with other content
    /// (a LaTeX `abstract` environment in `main.tex`); `None` = the whole file, open at the top.
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ChapterDto {
    pub file: String,
    /// First level-1 heading of the file (falls back to the manifest title).
    pub title: String,
    /// 1-based position.
    pub number: u32,
    pub target_words: Option<u32>,
    /// `doc_tools::count_words` of the current buffer.
    pub words: u32,
    pub done: bool,
    /// Level-2 headings ("3.1 Sequence vs. token").
    pub sections: Vec<SectionDto>,
    /// File listed in `thesis.toml` but missing on disk.
    pub missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SectionDto {
    pub title: String,
    pub level: u32,
    /// 0-based line and UTF-16 offset of the heading.
    pub line: u32,
    pub offset: u32,
}

#[tauri::command]
#[specta::specta]
pub async fn outline_get(state: State<'_, AppState>, project_id: ProjectId) -> AppResult<OutlineDto> {
    svc::outline_get(&state, project_id).await
}

/// "New chapter": `chapters/NN-slug.typ` with `= Title <ch:slug>`, include added to `main.typ`.
#[tauri::command]
#[specta::specta]
pub async fn outline_create_chapter(
    state: State<'_, AppState>,
    project_id: ProjectId,
    title: String,
) -> AppResult<ChapterDto> {
    svc::outline_create_chapter(&state, project_id, &title).await
}

/// Renames heading + file + `main.typ` include (AST edits).
#[tauri::command]
#[specta::specta]
pub async fn outline_rename_chapter(
    state: State<'_, AppState>,
    project_id: ProjectId,
    file: String,
    title: String,
) -> AppResult<OutlineDto> {
    svc::outline_rename_chapter(&state, project_id, &file, &title).await
}

#[tauri::command]
#[specta::specta]
pub async fn outline_set_target(
    state: State<'_, AppState>,
    project_id: ProjectId,
    file: String,
    target_words: Option<u32>,
) -> AppResult<OutlineDto> {
    svc::outline_set_target(&state, project_id, &file, target_words).await
}

#[tauri::command]
#[specta::specta]
pub async fn outline_set_done(
    state: State<'_, AppState>,
    project_id: ProjectId,
    file: String,
    done: bool,
) -> AppResult<OutlineDto> {
    svc::outline_set_done(&state, project_id, &file, done).await
}

/// Move up/down and drag reorder (manifest + `#include` order in `main.typ`).
#[tauri::command]
#[specta::specta]
pub async fn outline_move(
    state: State<'_, AppState>,
    project_id: ProjectId,
    file: String,
    to_index: u32,
) -> AppResult<OutlineDto> {
    svc::outline_move(&state, project_id, &file, to_index).await
}

/// Moves the file to the Trash and removes it from the manifest and `main.typ`.
#[tauri::command]
#[specta::specta]
pub async fn outline_delete_chapter(
    state: State<'_, AppState>,
    project_id: ProjectId,
    file: String,
) -> AppResult<OutlineDto> {
    svc::outline_delete_chapter(&state, project_id, &file).await
}

// ── Spell check (§5) ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct TextRange {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Misspelling {
    pub from: u32,
    pub to: u32,
    pub word: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SpellStatus {
    pub languages: Vec<SpellLanguage>,
    /// Active language ids from Settings (`en_US`, `de_DE`).
    pub active: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SpellLanguage {
    /// `en_US`
    pub id: String,
    /// "English (US)"
    pub label: String,
    pub installed: bool,
    pub size_bytes: Option<u64>,
}

/// Check visible ranges of an open document (UI debounces 300 ms, sends changed lines only).
#[tauri::command]
#[specta::specta]
pub async fn spell_check(
    state: State<'_, AppState>,
    project_id: ProjectId,
    path: String,
    ranges: Vec<TextRange>,
) -> AppResult<Vec<Misspelling>> {
    svc::spell_check(&state, project_id, &path, ranges).await
}

/// Up to 5 suggestions.
#[tauri::command]
#[specta::specta]
pub async fn spell_suggest(state: State<'_, AppState>, project_id: ProjectId, word: String) -> AppResult<Vec<String>> {
    svc::spell_suggest(&state, project_id, &word).await
}

/// "Add to project dictionary" (`dictionary.txt`, versioned).
#[tauri::command]
#[specta::specta]
pub async fn spell_add_word(state: State<'_, AppState>, project_id: ProjectId, word: String) -> AppResult<()> {
    svc::spell_add_word(&state, project_id, &word).await
}

/// "Ignore" (this session).
#[tauri::command]
#[specta::specta]
pub async fn spell_ignore_word(state: State<'_, AppState>, project_id: ProjectId, word: String) -> AppResult<()> {
    svc::spell_ignore_word(&state, project_id, &word).await
}

#[tauri::command]
#[specta::specta]
pub async fn spell_status(state: State<'_, AppState>) -> AppResult<SpellStatus> {
    svc::spell_status(&state).await
}
