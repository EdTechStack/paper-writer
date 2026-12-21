//! Import IPC types (contract; `commands/import.rs` returns these).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::view::PaperRow;

/// A pending import row (01B: spinner + "Fetching metadata…" + filename mono + shimmer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PendingImport {
    /// Stable id of the item within its batch.
    pub id: String,
    pub batch_id: String,
    /// File name, DOI or arXiv id as given.
    pub label: String,
    pub state: PendingState,
    /// "Already in library", "Couldn't download · Retry", …
    pub message: Option<String>,
    /// Set once the paper was written (row becomes a normal "NEW" row).
    pub citekey: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum PendingState {
    Queued,
    /// "Fetching metadata…"
    Fetching,
    /// "Offline · will retry" (after 10 s without network).
    Offline,
    Done,
    Duplicate,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ImportBatch {
    pub batch_id: String,
    pub items: Vec<PendingImport>,
}

/// `import://progress` payload (≤ 1 per frame per batch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ImportProgress {
    pub project_id: String,
    pub batch_id: String,
    pub done: u32,
    pub total: u32,
    pub eta_secs: Option<u32>,
    /// Items whose state changed since the last event.
    pub items: Vec<PendingImport>,
    /// Batch finished (summary toast: "Imported 212 papers · 2 duplicates").
    pub finished: bool,
    pub summary: Option<String>,
}

/// 01C live lookup status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum LookupStatus {
    /// "✓ Found on arXiv" / "✓ Found on Crossref".
    Found,
    /// "No match: add manually".
    NotFound,
    /// Not a DOI/arXiv/title yet (too short).
    Invalid,
    Offline,
    /// Already in this library (`candidate.citekey` = the existing key).
    Duplicate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum MetadataSource {
    Arxiv,
    Crossref,
    SemanticScholar,
    Pdf,
    Bibtex,
    Zotero,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LookupResult {
    pub query: String,
    pub status: LookupStatus,
    pub candidate: Option<LookupCandidate>,
}

/// 01C result card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LookupCandidate {
    pub source: MetadataSource,
    pub title: String,
    /// "Dunsmore, Selwyn, Ulverston, et al."
    pub authors_short: String,
    pub venue: Option<String>,
    pub year: Option<i32>,
    /// Proposed cite key (editable with the pencil).
    pub citekey: String,
    /// "PDF found (open access) · 26 pages".
    pub pdf: Option<PdfAvailability>,
    /// Thumbnail once the PDF was fetched (`twthumb://…`), else `None` (placeholder).
    pub thumb_url: Option<String>,
    pub bibtex_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PdfAvailability {
    pub open_access: bool,
    pub pages: Option<u32>,
}

/// 01C "Add Paper".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct AddPaperRequest {
    /// The text in the big field (DOI, arXiv URL/id, doi.org URL, title).
    pub query: String,
    /// Edited key; `None` = the proposed one.
    pub citekey: Option<String>,
    pub collection: Option<String>,
    /// "Add to To Read".
    pub to_read: bool,
}

/// Bulk sources (01C footer, 01F Zotero sheet, onboarding step 7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ImportSource {
    /// Zotero data directory (`~/Zotero`); `None` = auto-detect.
    Zotero {
        path: Option<PathBuf>,
    },
    Bibtex {
        path: PathBuf,
    },
    /// Folder of PDFs (recursive).
    Folder {
        path: PathBuf,
    },
}

/// Preview before importing (01F: "214 items · 197 PDFs · 6 collections"; step 7 card meta).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ImportScan {
    pub source: ImportSource,
    /// Resolved path ("~/Zotero/zotero.sqlite").
    pub display_path: String,
    pub items: u32,
    pub pdfs: u32,
    pub collections: Vec<ScannedCollection>,
    /// Better BibTeX keys found (Zotero).
    pub better_bibtex: bool,
    /// Zotero 7 annotations found.
    pub annotations: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ScannedCollection {
    pub id: String,
    /// Sub-collections are indented with two spaces per level.
    pub name: String,
    /// Items in the collection and its sub-collections.
    pub count: u32,
    /// Scan-local indices of those items, so the UI can count the union of a selection
    /// ("Import 202 papers"). Additive contract change (slice `import`).
    pub items: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ImportOptions {
    /// Zotero collection ids to import; empty = everything.
    pub collections: Vec<String>,
    /// "Import collections as collections".
    pub import_collections: bool,
    /// "Import PDF annotations as highlights" (Zotero 7, stretch).
    pub import_annotations: bool,
}

/// Result of `import_add` (01C).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct AddedPaper {
    pub row: PaperRow,
    /// PDF download / metadata still running in the background.
    pub pending: Option<PendingImport>,
}
