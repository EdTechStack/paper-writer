//! Issue 12 IPC: reusable blocks. Thin commands over `services::blocks`; all
//! rules live in `templates::blocks`.

use tauri::State;
use templates::blocks::{
    Block, BlockCheck, BlockCheckRequest, BlockDeleted, BlockEntry, BlockImportItem, BlockMarker, BlockRender,
    BlockRenderRequest, BlockSaveOutcome, BlockSaveRequest, BlockSyntax,
};
use tw_core::AppResult;

use crate::services::blocks as svc;
use crate::state::AppState;

/// Saved blocks plus damaged and newer-schema files, each as an entry.
#[tauri::command]
#[specta::specta]
pub async fn blocks_list(state: State<'_, AppState>) -> AppResult<Vec<BlockEntry>> {
    svc::list(&state).await
}

/// Field markers in block text for a syntax, with UTF-16 ranges. Math, code
/// and raw text hold no fields; the save sheet asks this rule before it turns
/// words into a field.
#[tauri::command]
#[specta::specta]
pub async fn blocks_text_markers(syntax: BlockSyntax, text: String) -> AppResult<Vec<BlockMarker>> {
    Ok(svc::text_markers(syntax, &text))
}

/// Check the selection in the open document: complete range, syntax, text,
/// suggested name, needs and fields.
#[tauri::command]
#[specta::specta]
pub async fn blocks_check(state: State<'_, AppState>, request: BlockCheckRequest) -> AppResult<BlockCheck> {
    svc::check(&state, request).await
}

/// Create, edit by id, replace or keep both. Returns `NameTaken` when the name
/// is taken and no clash choice was given.
#[tauri::command]
#[specta::specta]
pub async fn blocks_save(state: State<'_, AppState>, request: BlockSaveRequest) -> AppResult<BlockSaveOutcome> {
    svc::save(&state, request).await
}

/// Move a block file to the Trash. Undo with `blocks_undo_delete`.
#[tauri::command]
#[specta::specta]
pub async fn blocks_delete(state: State<'_, AppState>, id: String) -> AppResult<BlockDeleted> {
    svc::delete(&state, id).await
}

/// Restore the file deleted with the matching token, under the same name.
#[tauri::command]
#[specta::specta]
pub async fn blocks_undo_delete(state: State<'_, AppState>, token: String) -> AppResult<Block> {
    svc::undo_delete(&state, token).await
}

/// Import block files from other folders: good ones are copied, damaged ones
/// reported, newer ones copied untouched.
#[tauri::command]
#[specta::specta]
pub async fn blocks_import(state: State<'_, AppState>, paths: Vec<String>) -> AppResult<Vec<BlockImportItem>> {
    svc::import(&state, paths).await
}

/// "Show in Finder": reveal one file of the blocks folder.
#[tauri::command]
#[specta::specta]
pub async fn blocks_reveal(state: State<'_, AppState>, file: String) -> AppResult<()> {
    svc::reveal(&state, file).await
}

/// Render a block for the open target document at the cursor: parts already
/// escaped, fields with defaults, and `Inline` or `OwnLines`.
#[tauri::command]
#[specta::specta]
pub async fn blocks_render(state: State<'_, AppState>, request: BlockRenderRequest) -> AppResult<BlockRender> {
    svc::render(&state, request).await
}
