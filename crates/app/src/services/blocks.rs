//! Blocks service (Issue 12): thin bridge between IPC commands and the
//! `templates::blocks` domain logic. Owns the in-memory undo tokens for delete
//! and emits `blocks://changed`.

use tw_core::{AppError, AppResult};

use crate::state::AppState;
use templates::blocks::{
    Block, BlockCheck, BlockCheckRequest, BlockDeleted, BlockEntry, BlockImportItem, BlockRender, BlockRenderRequest,
    BlockSaveOutcome, BlockSaveRequest,
};

pub async fn list(_state: &AppState) -> AppResult<Vec<BlockEntry>> {
    Ok(Vec::new())
}

pub async fn check(_state: &AppState, _request: BlockCheckRequest) -> AppResult<BlockCheck> {
    Err(AppError::internal("Blocks are not ready yet"))
}

pub async fn save(_state: &AppState, _request: BlockSaveRequest) -> AppResult<BlockSaveOutcome> {
    Err(AppError::internal("Blocks are not ready yet"))
}

pub async fn delete(_state: &AppState, _id: String) -> AppResult<BlockDeleted> {
    Err(AppError::internal("Blocks are not ready yet"))
}

pub async fn undo_delete(_state: &AppState, _token: String) -> AppResult<Block> {
    Err(AppError::internal("Blocks are not ready yet"))
}

pub async fn import(_state: &AppState, _paths: Vec<String>) -> AppResult<Vec<BlockImportItem>> {
    Ok(Vec::new())
}

pub async fn reveal(_state: &AppState, _file: String) -> AppResult<()> {
    Err(AppError::internal("Blocks are not ready yet"))
}

pub async fn render(_state: &AppState, _request: BlockRenderRequest) -> AppResult<BlockRender> {
    Err(AppError::internal("Blocks are not ready yet"))
}
