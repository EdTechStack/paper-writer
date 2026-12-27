//! Blocks service (Issue 12): thin bridge between IPC commands and the
//! `templates::blocks` domain logic. Owns the in-memory undo tokens for delete
//! and emits `blocks://changed`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use doc_tools::Lang;
use templates::blocks::{
    Block, BlockCheck, BlockCheckRequest, BlockDeleted, BlockEntry, BlockImportItem, BlockImportOutcome, BlockMarker,
    BlockRender, BlockRenderRequest, BlockSaveOutcome, BlockSaveRequest, BlockSyntax, RemovedBlock,
};
use tw_core::{AppError, AppResult, ProjectId};

use crate::services::write::store::str_utf16_to_byte;
use crate::state::AppState;

/// Deleted files waiting for Undo, by token. An undo toast is short-lived, so
/// the bytes stay in memory instead of reading the platform Trash back.
static UNDO: OnceLock<Mutex<HashMap<String, RemovedBlock>>> = OnceLock::new();

fn undo_map() -> &'static Mutex<HashMap<String, RemovedBlock>> {
    UNDO.get_or_init(|| Mutex::new(HashMap::new()))
}

fn document_lang(file: &str) -> AppResult<Lang> {
    match doc_tools::Lang::of_path(file) {
        Some(lang) => Ok(lang),
        None => Err(AppError::invalid("Blocks only go into Typst and LaTeX documents.").with_detail(file.to_string())),
    }
}

fn language_tag(language: tw_core::project::Language) -> &'static str {
    match language {
        tw_core::project::Language::De => "de",
        tw_core::project::Language::En => "en",
        tw_core::project::Language::EnDe => "en+de",
    }
}

pub async fn list(state: &AppState) -> AppResult<Vec<BlockEntry>> {
    Ok(templates::blocks::list(&state.paths.blocks()))
}

/// Field markers in arbitrary block text, with UTF-16 ranges. The rule stays
/// in `templates::blocks`; the sheet only renders what Rust recognizes.
pub fn text_markers(syntax: BlockSyntax, text: &str) -> Vec<BlockMarker> {
    templates::blocks::markers_utf16(syntax, text)
}

pub async fn check(state: &AppState, request: BlockCheckRequest) -> AppResult<BlockCheck> {
    let lang = document_lang(&request.file)?;
    let language = language_tag(state.store.require_project(request.project_id)?.language);
    let session = state.write.get(state, request.project_id)?;
    // Open buffer, not the stale file on disk.
    let (doc, _rev) = session.text(&request.file).await?;
    let from = str_utf16_to_byte(&doc, request.from)
        .ok_or_else(|| AppError::invalid("The selection is outside the document."))?;
    let to = str_utf16_to_byte(&doc, request.to)
        .ok_or_else(|| AppError::invalid("The selection is outside the document."))?;
    templates::blocks::check_bytes(lang, language, &doc, from, to)
}

pub async fn save(state: &AppState, request: BlockSaveRequest) -> AppResult<BlockSaveOutcome> {
    let outcome = templates::blocks::save(&state.paths.blocks(), request, state.now())?;
    if matches!(outcome, BlockSaveOutcome::Saved { .. }) {
        state.notifier().blocks_changed();
    }
    Ok(outcome)
}

pub async fn delete(state: &AppState, id: String) -> AppResult<BlockDeleted> {
    let dir = state.paths.blocks();
    let removed = templates::blocks::take_for_delete(&dir, &id)?;
    let path = templates::blocks::block_path(&dir, &removed.file)?;
    crate::services::write::fileops::move_to_trash(&path)?;
    let token = ProjectId::new().to_string();
    undo_map().lock().expect("blocks undo lock").insert(token.clone(), removed.clone());
    state.notifier().blocks_changed();
    Ok(BlockDeleted { token, id: removed.block.id, name: removed.block.name, file: removed.file })
}

pub async fn undo_delete(state: &AppState, token: String) -> AppResult<Block> {
    let removed = undo_map().lock().expect("blocks undo lock").remove(&token);
    let Some(removed) = removed else {
        return Err(AppError::invalid("That delete can no longer be undone."));
    };
    match templates::blocks::restore_block(&state.paths.blocks(), &removed.file, &removed.bytes) {
        Ok(block) => {
            state.notifier().blocks_changed();
            Ok(block)
        }
        Err(e) => {
            undo_map().lock().expect("blocks undo lock").insert(token, removed);
            Err(e)
        }
    }
}

pub async fn import(state: &AppState, paths: Vec<String>) -> AppResult<Vec<BlockImportItem>> {
    let items = templates::blocks::import(&state.paths.blocks(), &paths);
    if items
        .iter()
        .any(|item| matches!(item.outcome, BlockImportOutcome::Imported { .. } | BlockImportOutcome::Newer { .. }))
    {
        state.notifier().blocks_changed();
    }
    Ok(items)
}

pub async fn reveal(state: &AppState, file: String) -> AppResult<()> {
    let dir = state.paths.blocks();
    let path = templates::blocks::block_path(&dir, &file)?;
    if std::fs::symlink_metadata(&path).is_err() {
        return Err(AppError::not_found("Block file not found").with_detail(file));
    }
    tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|e| {
        AppError::internal(format!("Could not open {}", tw_core::words::FILE_MANAGER)).with_detail(e.to_string())
    })
}

pub async fn render(state: &AppState, request: BlockRenderRequest) -> AppResult<BlockRender> {
    let lang = document_lang(&request.file)?;
    let session = state.write.get(state, request.project_id)?;
    let (doc, _rev) = session.text(&request.file).await?;
    let cursor = str_utf16_to_byte(&doc, request.cursor)
        .ok_or_else(|| AppError::invalid("The cursor is outside the document."))?;
    let dir = state.paths.blocks();
    let Some((_file, block)) = templates::blocks::find(&dir, &request.block_id) else {
        return Err(AppError::not_found("Block not found"));
    };
    templates::blocks::render_block(&block, lang, &doc[..cursor], &doc[cursor..])
}

#[cfg(test)]
mod tests;
