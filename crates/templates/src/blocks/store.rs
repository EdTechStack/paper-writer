//! Block files: `<data>/blocks/<slug>.toml`, listing, saving, deleting,
//! restoring and importing. Files are user data: atomic writes, portable names,
//! and a file that can't be read is never overwritten or deleted.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Deserialize;
use tw_core::names;
use tw_core::{AppError, AppResult};

use super::select::{
    canonicalize_markup_markers, is_plain_text, normalize_plain_text, validate_latex_block, validate_typst_block,
};
use super::{
    Block, BlockClash, BlockDraft, BlockEntry, BlockField, BlockImportItem, BlockImportOutcome, BlockSaveOutcome,
    BlockSaveRequest, BlockSyntax, MAX_FILE_BYTES, SCHEMA,
};

/// Maximum block name length (characters).
const NAME_MAX: usize = 200;
/// Maximum language tag length (BCP 47 tags are short).
const LANGUAGE_MAX: usize = 35;

#[derive(Debug, Deserialize)]
struct RawBlockFile {
    schema: i64,
    id: String,
    name: String,
    syntax: BlockSyntax,
    language: String,
    text: String,
    #[serde(default)]
    fields: Vec<RawField>,
    #[serde(with = "tw_core::tomldate::datetime")]
    created: DateTime<Utc>,
    #[serde(with = "tw_core::tomldate::datetime")]
    updated: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct RawField {
    name: String,
    #[serde(default)]
    default: Option<String>,
}

enum ParsedFile {
    Block(Block),
    Damaged(String),
    Newer { schema: u32, name: Option<String> },
}

fn parse_file(bytes: &[u8]) -> ParsedFile {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return ParsedFile::Damaged("This file isn't readable text.".into()),
    };
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => return ParsedFile::Damaged(format!("This file isn't valid TOML: {e}")),
    };
    let schema = table.get("schema").and_then(toml::Value::as_integer);
    match schema {
        Some(s) if s > i64::from(SCHEMA) => {
            return ParsedFile::Newer {
                schema: s as u32,
                name: table.get("name").and_then(toml::Value::as_str).map(str::to_string),
            };
        }
        Some(s) if s == i64::from(SCHEMA) => {}
        _ => return ParsedFile::Damaged("This file has no usable schema version.".into()),
    }
    let raw: RawBlockFile = match toml::from_str(text) {
        Ok(r) => r,
        Err(e) => return ParsedFile::Damaged(format!("This file isn't a block: {e}")),
    };
    match validate_raw(raw) {
        Ok(block) => ParsedFile::Block(block),
        Err(reason) => ParsedFile::Damaged(reason),
    }
}

fn validate_raw(raw: RawBlockFile) -> Result<Block, String> {
    let _ = raw.schema;
    if ulid::Ulid::from_string(&raw.id).is_err() {
        return Err("This file has no valid block id.".into());
    }
    let name = raw.name.trim().to_string();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err("This file has no valid name.".into());
    }
    let language = raw.language.trim().to_string();
    if !valid_language(&language) {
        return Err("This file has no valid language.".into());
    }
    let text = raw.text.replace("\r\n", "\n").replace('\r', "\n").trim().to_string();
    if text.is_empty() {
        return Err("This file has no text.".into());
    }
    if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        return Err("This file has control characters in its text.".into());
    }
    let mut fields = Vec::new();
    let mut seen = HashSet::new();
    for f in raw.fields {
        let Some(name) = super::field_name(&f.name) else {
            return Err(format!("This file has an invalid field name: {:?}.", f.name));
        };
        if !seen.insert(name.clone()) {
            return Err(format!("This file lists the field {name:?} twice."));
        }
        let default = f.default.and_then(|d| {
            let d = d.trim().to_string();
            (!d.is_empty()).then_some(d)
        });
        fields.push(BlockField { name, default });
    }
    Ok(Block {
        id: raw.id,
        name,
        syntax: raw.syntax,
        language,
        text,
        fields,
        created: raw.created,
        updated: raw.updated,
    })
}

fn valid_language(tag: &str) -> bool {
    !tag.is_empty()
        && tag.chars().count() <= LANGUAGE_MAX
        && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

fn basic_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn text_value(text: &str) -> String {
    let literal_ok = text.contains('\n')
        && !text.contains("'''")
        && !text.contains('\r')
        && !text.ends_with('\'')
        && !text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t'));
    if literal_ok { format!("'''\n{text}'''") } else { basic_string(text) }
}

fn timestamp(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

/// The on-disk TOML of a block (overview §5.1).
pub fn to_toml(block: &Block) -> String {
    let mut out = String::new();
    out.push_str(&format!("schema = {SCHEMA}\n"));
    out.push_str(&format!("id = {}\n", basic_string(&block.id)));
    out.push_str(&format!("name = {}\n", basic_string(&block.name)));
    out.push_str(&format!("syntax = {}\n", basic_string(block.syntax.as_str())));
    out.push_str(&format!("language = {}\n", basic_string(&block.language)));
    out.push_str(&format!("created = {}\n", timestamp(block.created)));
    out.push_str(&format!("updated = {}\n", timestamp(block.updated)));
    out.push_str(&format!("text = {}\n", text_value(&block.text)));
    for f in &block.fields {
        out.push_str("\n[[fields]]\n");
        out.push_str(&format!("name = {}\n", basic_string(&f.name)));
        if let Some(default) = &f.default {
            out.push_str(&format!("default = {}\n", basic_string(default)));
        }
    }
    out
}

/// Make a portable file stem from a block name: lowercase, letters/digits,
/// single hyphens, at most 48 characters, never a Windows device name.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    let mut count = 0usize;
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            if count >= 48 {
                break;
            }
            out.push(c);
            count += 1;
            dash = false;
        } else if !out.is_empty() && !dash && count < 48 {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let base = if trimmed.is_empty() { "block".to_string() } else { trimmed };
    let portable = names::portable_slug(base);
    // `portable_slug` handles reserved device names; a leading dot is not a name here.
    if portable.starts_with('.') || portable.is_empty() { "block".to_string() } else { portable }
}

fn occupied(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn free_file(dir: &Path, base: &str) -> String {
    for n in 1u32.. {
        let candidate = if n == 1 { format!("{base}.toml") } else { format!("{base}-{n}.toml") };
        if !occupied(&dir.join(&candidate)) {
            return candidate;
        }
    }
    unreachable!("an unused file name always exists")
}

fn plain_file_name(file: &str) -> bool {
    !file.is_empty()
        && file.ends_with(".toml")
        && !file.starts_with('.')
        && !file.contains(['/', '\\', '\0'])
        && file != ".."
        && file == file.trim()
}

/// Absolute path of one file in the blocks folder, after checking the name.
pub fn block_path(dir: &Path, file: &str) -> AppResult<PathBuf> {
    if !plain_file_name(file) {
        return Err(AppError::invalid("That isn't a block file name").with_detail(file.to_string()));
    }
    Ok(dir.join(file))
}

/// All entries of the blocks folder, sorted: blocks by name, then damaged and
/// newer files by file name. A missing folder is an empty list.
pub fn list(dir: &Path) -> Vec<BlockEntry> {
    let Ok(read) = fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<String> = read.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    files.sort();
    let mut blocks: Vec<(String, Block)> = Vec::new();
    let mut damaged: Vec<BlockEntry> = Vec::new();
    let mut newer: Vec<BlockEntry> = Vec::new();
    let mut ids: HashMap<String, String> = HashMap::new();
    for file in files {
        if file.starts_with('.') || !file.ends_with(".toml") {
            continue;
        }
        let path = dir.join(&file);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                damaged.push(BlockEntry::Damaged { file, reason: format!("Could not read this file: {e}") });
                continue;
            }
        };
        if meta.file_type().is_symlink() {
            damaged.push(BlockEntry::Damaged { file, reason: "This is a link. Blocks don't follow links.".into() });
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        if meta.len() > MAX_FILE_BYTES {
            damaged
                .push(BlockEntry::Damaged { file, reason: "This file is too large to be a block (over 1 MB).".into() });
            continue;
        }
        let bytes = match fs::read(&path) {
            Ok(b) if b.len() as u64 <= MAX_FILE_BYTES => b,
            Ok(_) => {
                damaged.push(BlockEntry::Damaged {
                    file,
                    reason: "This file is too large to be a block (over 1 MB).".into(),
                });
                continue;
            }
            Err(e) => {
                damaged.push(BlockEntry::Damaged { file, reason: format!("Could not read this file: {e}") });
                continue;
            }
        };
        match parse_file(&bytes) {
            ParsedFile::Block(block) => {
                if let Some(first) = ids.get(&block.id) {
                    damaged.push(BlockEntry::Damaged {
                        file,
                        reason: format!("Another file ({first}) already uses this block's id."),
                    });
                } else {
                    ids.insert(block.id.clone(), file.clone());
                    blocks.push((file, block));
                }
            }
            ParsedFile::Damaged(reason) => damaged.push(BlockEntry::Damaged { file, reason }),
            ParsedFile::Newer { schema, name } => newer.push(BlockEntry::Newer { file, schema, name }),
        }
    }
    blocks.sort_by(|a, b| {
        a.1.name
            .to_lowercase()
            .cmp(&b.1.name.to_lowercase())
            .then_with(|| a.1.id.cmp(&b.1.id))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut out: Vec<BlockEntry> = blocks.into_iter().map(|(file, block)| BlockEntry::Block { file, block }).collect();
    out.extend(damaged);
    out.extend(newer);
    out
}

fn valid_blocks(dir: &Path) -> Vec<(String, Block)> {
    list(dir)
        .into_iter()
        .filter_map(|e| match e {
            BlockEntry::Block { file, block } => Some((file, block)),
            _ => None,
        })
        .collect()
}

/// The canonical block with this id, if any.
pub fn find(dir: &Path, id: &str) -> Option<(String, Block)> {
    valid_blocks(dir).into_iter().find(|(_, b)| b.id == id)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn unique_name(base: &str, blocks: &[(String, Block)], skip_id: Option<&str>) -> String {
    for n in 2u32.. {
        let candidate = format!("{base} ({n})");
        let taken = blocks.iter().any(|(_, b)| skip_id != Some(b.id.as_str()) && same_name(&b.name, &candidate));
        if !taken {
            return candidate;
        }
    }
    unreachable!("a free name always exists")
}

struct Normalized {
    name: String,
    syntax: BlockSyntax,
    language: String,
    text: String,
    fields: Vec<BlockField>,
}

fn syntax_name(syntax: BlockSyntax) -> &'static str {
    match syntax {
        BlockSyntax::Plain => "plain text",
        BlockSyntax::Typst => "Typst source",
        BlockSyntax::Latex => "LaTeX source",
    }
}

fn normalize_draft(draft: BlockDraft) -> AppResult<Normalized> {
    let name = draft.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::invalid("Give the block a name."));
    }
    if name.chars().count() > NAME_MAX {
        return Err(AppError::invalid("This block name is too long."));
    }
    if name.chars().any(char::is_control) {
        return Err(AppError::invalid("A block name can't contain control characters."));
    }
    let language = draft.language.trim().to_string();
    if !valid_language(&language) {
        return Err(AppError::invalid("Choose a language for the block.").with_detail(language));
    }
    let mut text = draft.text.replace("\r\n", "\n").replace('\r', "\n").trim().to_string();
    if text.is_empty() {
        return Err(AppError::invalid("The block has no text."));
    }
    if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
        return Err(AppError::invalid("The block text contains control characters."));
    }
    let syntax = draft.syntax;
    match syntax {
        BlockSyntax::Plain => {
            // Typed straight quotes and shorthands are normal prose: store what
            // the reader sees, in the block's language.
            text = normalize_plain_text(&text, &language).trim().to_string();
            if !is_plain_text(&text) {
                return Err(AppError::invalid(
                    "This text uses markup. Save it for its own language instead of as plain text.",
                ));
            }
        }
        BlockSyntax::Typst => {
            text = canonicalize_markup_markers(BlockSyntax::Typst, &text);
            validate_typst_block(&text).map_err(AppError::invalid)?;
        }
        BlockSyntax::Latex => {
            text = canonicalize_markup_markers(BlockSyntax::Latex, &text);
            validate_latex_block(&text).map_err(AppError::invalid)?;
        }
    }
    // Validate every supplied field, then keep exactly the fields that occur in
    // the text, in their order, with the supplied starting text.
    let mut defaults: HashMap<String, Option<String>> = HashMap::new();
    for f in &draft.fields {
        let Some(raw_name) = super::field_name(&f.name) else {
            return Err(AppError::invalid(format!("That isn't a valid field name: {:?}.", f.name)));
        };
        // Plain text names get the same typography as the plain text itself
        // (`Employee's role` in text and field list must still match).
        let field_name =
            if syntax == BlockSyntax::Plain { normalize_plain_text(&raw_name, &language) } else { raw_name };
        let default = f.default.as_ref().and_then(|d| {
            let mut d = d.trim().to_string();
            if syntax == BlockSyntax::Plain {
                d = normalize_plain_text(&d, &language);
            }
            (!d.is_empty()).then_some(d)
        });
        if let Some(d) = &default {
            let checked = match syntax {
                BlockSyntax::Plain => Ok(()),
                BlockSyntax::Typst => validate_typst_block(d),
                BlockSyntax::Latex => validate_latex_block(d),
            };
            if let Err(reason) = checked {
                return Err(AppError::invalid(format!(
                    "The starting text of field “{field_name}” isn't complete {}.",
                    syntax_name(syntax)
                ))
                .with_detail(reason));
            }
        }
        defaults.entry(field_name).or_insert(default);
    }
    let fields = super::fields_in_text(syntax, &text)
        .into_iter()
        .map(|f| BlockField { default: defaults.get(&f.name).cloned().flatten(), name: f.name })
        .collect();
    Ok(Normalized { name, syntax, language, text, fields })
}

fn create_block(draft: &Normalized, id: String, created: DateTime<Utc>, updated: DateTime<Utc>) -> Block {
    Block {
        id,
        name: draft.name.clone(),
        syntax: draft.syntax,
        language: draft.language.clone(),
        text: draft.text.clone(),
        fields: draft.fields.clone(),
        created,
        updated,
    }
}

#[cfg(test)]
thread_local! {
    static FAIL_NEXT_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn fail_next_write() {
    FAIL_NEXT_WRITE.with(|f| f.set(true));
}

fn write_block(dir: &Path, file: &str, block: &Block) -> AppResult<()> {
    #[cfg(test)]
    if FAIL_NEXT_WRITE.with(|f| f.replace(false)) {
        return Err(AppError::new(tw_core::ErrorKind::Io, "Simulated write failure"));
    }
    let path = block_path(dir, file)?;
    tw_core::fsutil::write_atomic(&path, to_toml(block).as_bytes())?;
    Ok(())
}

fn remove_regular_block_file(dir: &Path, file: &str) -> AppResult<()> {
    let path = block_path(dir, file)?;
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(AppError::invalid("This block file can't be changed safely.").with_detail(file.to_string()));
    }
    fs::remove_file(&path)?;
    Ok(())
}

/// Create, edit, replace or keep both. Never overwrites a file that isn't a
/// readable block with the same id.
pub fn save(dir: &Path, request: BlockSaveRequest, now: DateTime<Utc>) -> AppResult<BlockSaveOutcome> {
    let draft = normalize_draft(request.draft)?;
    let blocks = valid_blocks(dir);

    if let Some(edit_id) = request.id.as_deref() {
        let Some((file, existing)) = blocks.iter().find(|(_, b)| b.id == edit_id).cloned() else {
            return Err(AppError::not_found("Block not found"));
        };
        let other = blocks
            .iter()
            .find(|(_, b)| b.id != edit_id && same_name(&b.name, &draft.name))
            .map(|(f, b)| (f.clone(), b.clone()));
        let mut name = draft.name.clone();
        let mut replace_other = None;
        if let Some((other_file, other_block)) = &other {
            match request.on_clash {
                None => {
                    return Ok(BlockSaveOutcome::NameTaken { existing: other_block.clone(), file: other_file.clone() });
                }
                Some(BlockClash::KeepBoth) => {
                    name = unique_name(&draft.name, &blocks, Some(edit_id));
                }
                Some(BlockClash::Replace) => {
                    // Write the edited block first; the other file goes only after that succeeded.
                    replace_other = Some(other_file.clone());
                }
            }
        }
        let mut named = draft;
        named.name = name;
        let block = Block {
            id: existing.id.clone(),
            name: named.name.clone(),
            syntax: named.syntax,
            language: named.language,
            text: named.text,
            fields: named.fields,
            created: existing.created,
            updated: now,
        };
        write_block(dir, &file, &block)?;
        if let Some(other_file) = replace_other {
            remove_regular_block_file(dir, &other_file)?;
        }
        return Ok(BlockSaveOutcome::Saved { block, file });
    }

    let existing_same = blocks.iter().find(|(_, b)| same_name(&b.name, &draft.name)).cloned();
    if let Some((other_file, other_block)) = existing_same {
        match request.on_clash {
            None => {
                return Ok(BlockSaveOutcome::NameTaken { existing: other_block, file: other_file });
            }
            Some(BlockClash::Replace) => {
                let block = Block {
                    id: other_block.id.clone(),
                    name: draft.name.clone(),
                    syntax: draft.syntax,
                    language: draft.language,
                    text: draft.text,
                    fields: draft.fields,
                    created: other_block.created,
                    updated: now,
                };
                write_block(dir, &other_file, &block)?;
                return Ok(BlockSaveOutcome::Saved { block, file: other_file });
            }
            Some(BlockClash::KeepBoth) => {
                let mut draft = draft;
                draft.name = unique_name(&draft.name, &blocks, None);
                let file = free_file(dir, &slugify(&draft.name));
                let block = create_block(&draft, ulid::Ulid::new().to_string(), now, now);
                write_block(dir, &file, &block)?;
                return Ok(BlockSaveOutcome::Saved { block, file });
            }
        }
    }

    let file = free_file(dir, &slugify(&draft.name));
    let block = create_block(&draft, ulid::Ulid::new().to_string(), now, now);
    write_block(dir, &file, &block)?;
    Ok(BlockSaveOutcome::Saved { block, file })
}

/// A block file read just before moving it to the Trash; the bytes are enough
/// to restore the same file under the same name.
#[derive(Debug, Clone)]
pub struct RemovedBlock {
    pub file: String,
    pub bytes: Vec<u8>,
    pub block: Block,
}

/// Read the block with this id for delete. Only canonical, readable block files
/// are returned (never damaged, newer, duplicate or linked files).
pub fn take_for_delete(dir: &Path, id: &str) -> AppResult<RemovedBlock> {
    let Some((file, block)) = find(dir, id) else {
        return Err(AppError::not_found("Block not found"));
    };
    let path = block_path(dir, &file)?;
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(AppError::invalid("This block file can't be moved to the Trash safely."));
    }
    let bytes = fs::read(&path)?;
    Ok(RemovedBlock { file, bytes, block })
}

/// Write a deleted file back under the same name. Refuses to overwrite a file
/// that appeared in the meantime.
pub fn restore_block(dir: &Path, file: &str, bytes: &[u8]) -> AppResult<Block> {
    let path = block_path(dir, file)?;
    if occupied(&path) {
        return Err(AppError::conflict("A block file with this name already exists.").with_detail(file.to_string()));
    }
    tw_core::fsutil::write_atomic(&path, bytes)?;
    match parse_file(bytes) {
        ParsedFile::Block(block) => Ok(block),
        ParsedFile::Damaged(reason) => {
            Err(AppError::internal("The restored block file could not be read.").with_detail(reason))
        }
        ParsedFile::Newer { .. } => Err(AppError::internal("The restored block file has a newer schema.")),
    }
}

fn source_file_stem(path: &Path) -> String {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("block").to_string()
}

fn import_one(dir: &Path, source: &str) -> BlockImportItem {
    let outcome = import_outcome(dir, Path::new(source));
    BlockImportItem { source: source.to_string(), outcome }
}

fn import_outcome(dir: &Path, source: &Path) -> BlockImportOutcome {
    let meta = match fs::metadata(source) {
        Ok(m) => m,
        Err(e) => return BlockImportOutcome::Damaged { reason: format!("Could not read this file: {e}") },
    };
    if !meta.is_file() {
        return BlockImportOutcome::Damaged { reason: "This isn't a file.".into() };
    }
    if meta.len() > MAX_FILE_BYTES {
        return BlockImportOutcome::Damaged { reason: "This file is too large to be a block (over 1 MB).".into() };
    }
    let bytes = match fs::read(source) {
        Ok(b) if b.len() as u64 <= MAX_FILE_BYTES => b,
        Ok(_) => {
            return BlockImportOutcome::Damaged { reason: "This file is too large to be a block (over 1 MB).".into() };
        }
        Err(e) => return BlockImportOutcome::Damaged { reason: format!("Could not read this file: {e}") },
    };
    let _ = fs::create_dir_all(dir);
    match parse_file(&bytes) {
        ParsedFile::Damaged(reason) => BlockImportOutcome::Damaged { reason },
        ParsedFile::Newer { schema, name } => {
            let base = slugify(name.as_deref().unwrap_or(&source_file_stem(source)));
            let file = free_file(dir, &base);
            match tw_core::fsutil::write_atomic(&dir.join(&file), &bytes) {
                Ok(()) => BlockImportOutcome::Newer { file, schema },
                Err(e) => BlockImportOutcome::Damaged { reason: format!("Could not copy this file: {e}") },
            }
        }
        ParsedFile::Block(block) => {
            if let Some((existing_file, existing)) = find(dir, &block.id) {
                return BlockImportOutcome::Duplicate { existing_file, existing_name: existing.name };
            }
            let base = slugify(&block.name);
            let file = free_file(dir, &base);
            match write_block(dir, &file, &block) {
                Ok(()) => BlockImportOutcome::Imported { file, block },
                Err(e) => BlockImportOutcome::Damaged { reason: format!("Could not copy this file: {e}") },
            }
        }
    }
}

/// Import block files from other folders. Never overwrites anything in `dir`.
pub fn import(dir: &Path, sources: &[String]) -> Vec<BlockImportItem> {
    sources.iter().map(|s| import_one(dir, s)).collect()
}

#[cfg(test)]
fn read_file(dir: &Path, file: &str) -> Vec<u8> {
    fs::read(dir.join(file)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("blocks");
        (t, dir)
    }

    fn draft(name: &str, syntax: BlockSyntax, text: &str) -> BlockDraft {
        BlockDraft { name: name.into(), syntax, language: "en".into(), text: text.into(), fields: vec![] }
    }

    fn req(draft: BlockDraft) -> BlockSaveRequest {
        BlockSaveRequest { draft, id: None, on_clash: None }
    }

    fn now() -> DateTime<Utc> {
        "2026-12-26T10:00:00Z".parse().unwrap()
    }

    fn saved(out: BlockSaveOutcome) -> (Block, String) {
        match out {
            BlockSaveOutcome::Saved { block, file } => (block, file),
            other => panic!("expected Saved, got {other:?}"),
        }
    }

    #[test]
    fn toml_round_trip_and_readable_format() {
        let (t, dir) = tmp();
        let b = Block {
            id: ulid::Ulid::from_string("01JC8ZK6Q3MZ2T5YH0A1B2C3D3").unwrap().to_string(),
            name: "Experience certificate".into(),
            syntax: BlockSyntax::Plain,
            language: "en".into(),
            text: "This is to certify that ⟦Name⟧ served as ⟦Designation⟧.\n\nSecond paragraph.".into(),
            fields: vec![
                BlockField { name: "Name".into(), default: None },
                BlockField { name: "Designation".into(), default: Some("Assistant Teacher".into()) },
            ],
            created: now(),
            updated: now(),
        };
        let text = to_toml(&b);
        assert!(text.contains("schema = 1\n"));
        assert!(text.contains("text = '''\n"));
        assert!(text.contains("[[fields]]\n"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("x.toml"), &text).unwrap();
        let entries = list(&dir);
        assert_eq!(entries.len(), 1);
        match &entries[0] {
            BlockEntry::Block { block, file } => {
                assert_eq!(file, "x.toml");
                assert_eq!(block, &b);
            }
            other => panic!("unexpected {other:?}"),
        }
        let _ = t;
    }

    #[test]
    fn save_new_edit_and_name_clash() {
        let (_t, dir) = tmp();
        let (first, first_file) =
            saved(save(&dir, req(draft("Author bio", BlockSyntax::Plain, "First text.")), now()).unwrap());
        assert_eq!(first_file, "author-bio.toml");

        // Same name without a choice → NameTaken, no new file.
        let outcome = save(&dir, req(draft("author bio", BlockSyntax::Plain, "Other.")), now()).unwrap();
        match outcome {
            BlockSaveOutcome::NameTaken { existing, file } => {
                assert_eq!(existing.id, first.id);
                assert_eq!(file, first_file);
            }
            other => panic!("expected NameTaken, got {other:?}"),
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

        // Keep both → new id and " (2)" name.
        let keep = BlockSaveRequest {
            draft: draft("Author bio", BlockSyntax::Plain, "Other."),
            id: None,
            on_clash: Some(BlockClash::KeepBoth),
        };
        let (second, second_file) = saved(save(&dir, keep, now()).unwrap());
        assert_eq!(second.name, "Author bio (2)");
        assert_ne!(second.id, first.id);
        assert_ne!(second_file, first_file);

        // Replace → same id and file, text updated.
        let replace = BlockSaveRequest {
            draft: draft("Author bio", BlockSyntax::Plain, "Replaced."),
            id: None,
            on_clash: Some(BlockClash::Replace),
        };
        let later: DateTime<Utc> = "2026-12-27T10:00:00Z".parse().unwrap();
        let (replaced, replaced_file) = saved(save(&dir, replace, later).unwrap());
        assert_eq!(replaced.id, first.id);
        assert_eq!(replaced_file, first_file);
        assert_eq!(replaced.text, "Replaced.");
        assert_eq!(replaced.created, first.created);
        assert_eq!(replaced.updated, later);

        // Edit by id keeps id and file, changes name.
        let edit = BlockSaveRequest {
            draft: draft("Short bio", BlockSyntax::Plain, "Edited."),
            id: Some(replaced.id.clone()),
            on_clash: None,
        };
        let (edited, edited_file) = saved(save(&dir, edit, now()).unwrap());
        assert_eq!(edited.id, replaced.id);
        assert_eq!(edited_file, replaced_file);
        assert_eq!(edited.name, "Short bio");
        assert_eq!(edited.created, replaced.created);
    }

    #[test]
    fn edit_with_clash_replace_and_keep_both() {
        let (_t, dir) = tmp();
        let (a, _) = saved(save(&dir, req(draft("Alpha", BlockSyntax::Plain, "A.")), now()).unwrap());
        let (b, b_file) = saved(save(&dir, req(draft("Beta", BlockSyntax::Plain, "B.")), now()).unwrap());

        // Edit A to "Beta" without a choice.
        let edit = BlockSaveRequest {
            draft: draft("Beta", BlockSyntax::Plain, "A2."),
            id: Some(a.id.clone()),
            on_clash: None,
        };
        match save(&dir, edit.clone(), now()).unwrap() {
            BlockSaveOutcome::NameTaken { existing, .. } => assert_eq!(existing.id, b.id),
            other => panic!("expected NameTaken, got {other:?}"),
        }
        // Keep both: A becomes "Beta (2)", B untouched.
        let keep = BlockSaveRequest { on_clash: Some(BlockClash::KeepBoth), ..edit.clone() };
        let (kept, _) = saved(save(&dir, keep, now()).unwrap());
        assert_eq!(kept.id, a.id);
        assert_eq!(kept.name, "Beta (2)");
        assert!(find(&dir, &b.id).is_some());

        // Replace: A takes "Beta", B is gone.
        let replace = BlockSaveRequest { on_clash: Some(BlockClash::Replace), ..edit };
        let (won, _) = saved(save(&dir, replace, now()).unwrap());
        assert_eq!(won.name, "Beta");
        assert!(find(&dir, &b.id).is_none());
        assert!(!dir.join(&b_file).exists());
    }

    #[test]
    fn failed_write_during_replace_leaves_both_blocks() {
        let (_t, dir) = tmp();
        let (a, a_file) = saved(save(&dir, req(draft("Alpha", BlockSyntax::Plain, "A.")), now()).unwrap());
        let (_b, b_file) = saved(save(&dir, req(draft("Beta", BlockSyntax::Plain, "B.")), now()).unwrap());
        let a_before = read_file(&dir, &a_file);
        let b_before = read_file(&dir, &b_file);
        let edit = BlockSaveRequest {
            draft: draft("Beta", BlockSyntax::Plain, "A2."),
            id: Some(a.id.clone()),
            on_clash: Some(BlockClash::Replace),
        };
        fail_next_write();
        assert!(save(&dir, edit, now()).is_err(), "simulated write failure");
        assert_eq!(read_file(&dir, &a_file), a_before, "edited block is unchanged");
        assert_eq!(read_file(&dir, &b_file), b_before, "other block was not removed before the write");
        assert!(find(&dir, &a.id).is_some());
        assert_eq!(list(&dir).iter().filter(|e| matches!(e, BlockEntry::Block { .. })).count(), 2);
    }

    #[test]
    fn damaged_newer_large_and_200_files() {
        let (_t, dir) = tmp();
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("bad.toml"), "this is not toml [").unwrap();
        fs::write(dir.join("newer.toml"), "schema = 99\nname = \"Future block\"\nid = \"x\"\n").unwrap();
        fs::write(dir.join("huge.toml"), vec![b'x'; MAX_FILE_BYTES as usize + 1]).unwrap();
        let damaged_before = fs::read(dir.join("bad.toml")).unwrap();
        let newer_before = fs::read(dir.join("newer.toml")).unwrap();
        let huge_before = fs::read(dir.join("huge.toml")).unwrap();
        for i in 0..200 {
            let b = draft(&format!("Block {i:03}"), BlockSyntax::Plain, &format!("Text number {i}."));
            saved(save(&dir, req(b), now()).unwrap());
        }
        let entries = list(&dir);
        let blocks: Vec<_> = entries.iter().filter(|e| matches!(e, BlockEntry::Block { .. })).collect();
        assert_eq!(blocks.len(), 200);
        assert!(entries.iter().any(|e| matches!(e, BlockEntry::Damaged { file, .. } if file == "bad.toml")));
        assert!(entries.iter().any(|e| matches!(e, BlockEntry::Newer { file, schema: 99, name: Some(n) } if file == "newer.toml" && n.contains("Future"))));
        assert!(entries.iter().any(|e| matches!(e, BlockEntry::Damaged { file, .. } if file == "huge.toml")));

        // Saving a block with a clashing slug never overwrites a damaged file.
        let (_, file) = saved(save(&dir, req(draft("Bad", BlockSyntax::Plain, "Good text.")), now()).unwrap());
        assert_ne!(file, "bad.toml");
        assert_eq!(fs::read(dir.join("bad.toml")).unwrap(), damaged_before);
        assert_eq!(fs::read(dir.join("newer.toml")).unwrap(), newer_before);
        assert_eq!(fs::read(dir.join("huge.toml")).unwrap(), huge_before);
    }

    #[test]
    fn duplicate_ids_symlinks_and_windows_names() {
        let (_t, dir) = tmp();
        let (block, file) = saved(save(&dir, req(draft("Alpha", BlockSyntax::Plain, "A.")), now()).unwrap());
        // Same id in another file: listed as damaged, never overwritten.
        fs::copy(dir.join(&file), dir.join("copy.toml")).unwrap();
        let entries = list(&dir);
        let blocks: Vec<_> = entries.iter().filter(|e| matches!(e, BlockEntry::Block { .. })).collect();
        assert_eq!(blocks.len(), 1);
        assert!(entries.iter().any(
            |e| matches!(e, BlockEntry::Damaged { file, reason } if file == "copy.toml" && reason.contains("id"))
        ));
        let copy_before = read_file(&dir, "copy.toml");

        // Symlink to a file outside: listed as damaged and never followed.
        let outside = _t.path().join("outside.toml");
        fs::write(&outside, to_toml(&block)).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, dir.join("link.toml")).unwrap();
        #[cfg(unix)]
        {
            let entries = list(&dir);
            assert!(entries.iter().any(|e| matches!(e, BlockEntry::Damaged { file, .. } if file == "link.toml")));
        }

        // Windows device names become safe file names.
        let (_, aux_file) = saved(save(&dir, req(draft("CON", BlockSyntax::Plain, "Reserved.")), now()).unwrap());
        assert_ne!(aux_file.to_lowercase(), "con.toml");
        assert!(names::check_portable(&aux_file).is_ok(), "{aux_file}");

        // Deleting the canonical block leaves the duplicate file alone; it
        // becomes the canonical file only afterwards.
        let removed = take_for_delete(&dir, &block.id).unwrap();
        assert_eq!(removed.file, file);
        fs::remove_file(dir.join(&removed.file)).unwrap();
        assert_eq!(read_file(&dir, "copy.toml"), copy_before);
        let (now_file, now_block) = find(&dir, &block.id).unwrap();
        assert_eq!((now_file.as_str(), now_block), ("copy.toml", block.clone()));
    }

    #[test]
    fn restore_writes_the_same_file() {
        let (_t, dir) = tmp();
        let (block, file) = saved(save(&dir, req(draft("Alpha", BlockSyntax::Plain, "A.")), now()).unwrap());
        let before = read_file(&dir, &file);
        let removed = take_for_delete(&dir, &block.id).unwrap();
        fs::remove_file(dir.join(&removed.file)).unwrap();
        assert!(find(&dir, &block.id).is_none());
        let restored = restore_block(&dir, &removed.file, &removed.bytes).unwrap();
        assert_eq!(restored, block);
        assert_eq!(read_file(&dir, &file), before);
        assert_eq!(removed.file, file);
        // A second restore doesn't overwrite the file that is back.
        assert!(restore_block(&dir, &removed.file, &removed.bytes).is_err());
    }

    #[test]
    fn import_good_damaged_and_newer_files() {
        let (t, dir) = tmp();
        let other = t.path().join("other");
        fs::create_dir_all(&other).unwrap();
        let good_block = draft("Imported bio", BlockSyntax::Plain, "Hello from another computer.");
        // Write a good file through a first blocks folder.
        let source_dir = t.path().join("source");
        let (good, _) = saved(save(&source_dir, req(good_block), now()).unwrap());
        let good_path = source_dir.join("imported-bio.toml");
        let damaged_path = other.join("damaged.toml");
        fs::write(&damaged_path, "schema = 1\nbut-not-a-block = true\n").unwrap();
        let newer_path = other.join("future.toml");
        fs::write(&newer_path, "schema = 2\nname = \"From the future\"\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D9\"\n")
            .unwrap();

        let items = import(
            &dir,
            &[
                good_path.to_string_lossy().into(),
                damaged_path.to_string_lossy().into(),
                newer_path.to_string_lossy().into(),
            ],
        );
        assert_eq!(items.len(), 3);
        match &items[0].outcome {
            BlockImportOutcome::Imported { block, file } => {
                assert_eq!(block, &good);
                assert_eq!(file, "imported-bio.toml");
            }
            other => panic!("expected Imported, got {other:?}"),
        }
        assert!(matches!(&items[1].outcome, BlockImportOutcome::Damaged { .. }));
        match &items[2].outcome {
            BlockImportOutcome::Newer { file, schema: 2 } => {
                assert_eq!(fs::read(dir.join(file)).unwrap(), fs::read(&newer_path).unwrap());
            }
            other => panic!("expected Newer, got {other:?}"),
        }
        assert!(!dir.join("damaged.toml").exists());
        let entries = list(&dir);
        assert_eq!(entries.iter().filter(|e| matches!(e, BlockEntry::Block { .. })).count(), 1);
        assert!(
            entries
                .iter()
                .any(|e| matches!(e, BlockEntry::Newer { file, schema: 2, .. } if file == "from-the-future.toml"))
        );

        // Importing the same good file again is a duplicate, not a second copy.
        let again = import(&dir, &[good_path.to_string_lossy().into()]);
        assert!(matches!(again[0].outcome, BlockImportOutcome::Duplicate { .. }));
    }
}
