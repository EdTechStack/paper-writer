//! Reusable blocks (Issue 12): format, listing, checks, rendering, import and
//! delete. Blocks live on this computer in `<data>/blocks/<slug>.toml`; they
//! belong to no project.
//!
//! All rules stay here in Rust: completeness, plain-text detection, escaping,
//! fields and rendering. The UI only shows, selects and inserts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tw_core::ProjectId;

pub mod render;
pub mod select;
pub mod store;

pub use render::render_block;
pub use select::{
    Marker, canonicalize_markup_markers, check_bytes, complete_range, fields_for_markers, is_plain_text, markers,
    needs, normalize_plain_text, validate_latex_block, validate_typst_block,
};
pub use store::{RemovedBlock, block_path, find, import, list, restore_block, save, slugify, take_for_delete, to_toml};

/// Current file format version. A file with a higher number is never touched.
pub const SCHEMA: u32 = 1;
/// Block files larger than this are listed as damaged and never read whole.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Longest field name, in characters.
pub const FIELD_NAME_MAX: usize = 80;

/// Language of a block's text. Plain blocks work in Typst and LaTeX; the other
/// two only in their own engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum BlockSyntax {
    Plain,
    Typst,
    Latex,
}

impl BlockSyntax {
    pub fn as_str(self) -> &'static str {
        match self {
            BlockSyntax::Plain => "plain",
            BlockSyntax::Typst => "typst",
            BlockSyntax::Latex => "latex",
        }
    }
}

/// A field definition: its visible name and an optional starting text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockField {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

/// One saved block (the contents of `<data>/blocks/<slug>.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Block {
    pub id: String,
    pub name: String,
    pub syntax: BlockSyntax,
    /// Free BCP 47 tag (`en`, `de-AT`, …).
    pub language: String,
    /// The block text as the reader sees it for plain blocks; source otherwise.
    pub text: String,
    #[serde(default)]
    pub fields: Vec<BlockField>,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
}

/// What `blocks_list` returns: blocks and the files that can't be shown as
/// blocks, each as its own entry so one bad file never hides the others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BlockEntry {
    Block {
        file: String,
        block: Block,
    },
    /// Unreadable, too large, a link, a duplicate id, or invalid content.
    Damaged {
        file: String,
        reason: String,
    },
    /// `schema` is newer than [`SCHEMA`]; the file is left alone.
    Newer {
        file: String,
        schema: u32,
        name: Option<String>,
    },
}

/// UTF-16 range in an open document (CodeMirror units).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockRange {
    pub from: u32,
    pub to: u32,
}

/// One field marker in block text, with UTF-16 offsets (IPC units).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockMarker {
    pub name: String,
    pub from: u32,
    pub to: u32,
}

/// What a block needs from the target project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockNeeds {
    /// Cited paper keys.
    pub citations: Vec<String>,
    /// Image paths.
    pub images: Vec<String>,
    /// Label references (`fig:x`, `tab:y`).
    pub labels: Vec<String>,
    /// Commands or functions the target project has to define.
    pub commands: Vec<String>,
}

/// `blocks_check`: a selection in an open document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockCheckRequest {
    pub project_id: ProjectId,
    /// Project-relative path of the open document.
    pub file: String,
    /// Selection start in UTF-16 code units.
    pub from: u32,
    /// Selection end in UTF-16 code units.
    pub to: u32,
}

/// Result of `blocks_check`. When `complete` is false the selection cuts a
/// command, bracket or environment; `range` then is the smallest complete range
/// around it and all other fields describe that range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockCheck {
    pub complete: bool,
    /// UTF-16 range to save (the selection itself when complete).
    pub range: BlockRange,
    pub syntax: BlockSyntax,
    pub text: String,
    pub suggested_name: String,
    pub needs: BlockNeeds,
    /// Field markers in `text`, in order, without defaults.
    pub fields: Vec<BlockField>,
}

/// The editable contents of a block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockDraft {
    pub name: String,
    pub syntax: BlockSyntax,
    pub language: String,
    pub text: String,
    #[serde(default)]
    pub fields: Vec<BlockField>,
}

/// What to do when another block already has the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum BlockClash {
    /// Overwrite the other block (it keeps its id and creation time).
    Replace,
    /// Save this block under a free name (`Name (2)`).
    KeepBoth,
}

/// `blocks_save`: create, edit by id, replace or keep both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockSaveRequest {
    pub draft: BlockDraft,
    /// Edit this block in place. `None` creates a new block.
    #[serde(default)]
    pub id: Option<String>,
    /// Required when the name is taken by another block.
    #[serde(default)]
    pub on_clash: Option<BlockClash>,
}

/// Result of `blocks_save`. `NameTaken` is returned (not an error) when the
/// name is taken and `on_clash` was not given.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BlockSaveOutcome {
    Saved { block: Block, file: String },
    NameTaken { existing: Block, file: String },
}

/// Result of `blocks_delete`: the file went to the Trash and can be restored
/// with `blocks_undo_delete(token)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockDeleted {
    pub token: String,
    pub id: String,
    pub name: String,
    pub file: String,
}

/// Outcome of importing one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BlockImportOutcome {
    Imported {
        file: String,
        block: Block,
    },
    /// A block with this id is already here; the existing one stays.
    Duplicate {
        existing_file: String,
        existing_name: String,
    },
    /// Copied untouched and listed as `Newer`.
    Newer {
        file: String,
        schema: u32,
    },
    /// Not copied: the file is unreadable or not a block.
    Damaged {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BlockImportItem {
    pub source: String,
    pub outcome: BlockImportOutcome,
}

/// How a block goes into the target document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum BlockPlacement {
    /// A single paragraph inside the cursor's paragraph: put it at the cursor.
    Inline,
    /// Several paragraphs, a heading or other block content: blank lines around.
    OwnLines,
}

/// One ready piece of a rendered block. Literal text and `text` of a field are
/// already escaped for the target engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum BlockPart {
    Text {
        text: String,
    },
    /// `name` is trimmed; `default` is the raw starting text; `text` is what to
    /// insert (`escape(default)`, or the visible `⟦name⟧` marker without one).
    Field {
        name: String,
        default: Option<String>,
        text: String,
    },
}

/// `blocks_render`: a block and the open target document at the cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockRenderRequest {
    pub block_id: String,
    pub project_id: ProjectId,
    /// Project-relative path of the target document.
    pub file: String,
    /// Cursor in the target document, UTF-16 code units.
    pub cursor: u32,
}

/// Ready text for insertion plus where it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct BlockRender {
    pub placement: BlockPlacement,
    pub parts: Vec<BlockPart>,
    /// All parts joined as literal text (`⟦Name⟧` for fields without default).
    pub text: String,
}

/// Trim and validate a field name: non-empty, no `⟦⟧{}`, no line breaks or
/// control characters, at most [`FIELD_NAME_MAX`] characters.
pub(crate) fn field_name(raw: &str) -> Option<String> {
    if raw.contains(['⟦', '⟧', '{', '}', '\n', '\r']) || raw.chars().any(char::is_control) {
        return None;
    }
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > FIELD_NAME_MAX {
        return None;
    }
    Some(name.to_string())
}

/// Field names used in `text` for a syntax, in first-appearance order.
pub fn fields_in_text(syntax: BlockSyntax, text: &str) -> Vec<BlockField> {
    fields_for_markers(syntax, text)
}

/// Every field marker in `text` for `syntax`, with UTF-16 ranges in source
/// order. The same rule saving and rendering use: math, code and raw text
/// never hold a field.
pub fn markers_utf16(syntax: BlockSyntax, text: &str) -> Vec<BlockMarker> {
    markers(syntax, text)
        .into_iter()
        .map(|m| BlockMarker {
            name: m.name,
            from: text[..m.range.start].encode_utf16().count() as u32,
            to: text[..m.range.end].encode_utf16().count() as u32,
        })
        .collect()
}

#[cfg(test)]
mod tests;
