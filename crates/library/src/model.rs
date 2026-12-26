//! `library/papers/<citekey>.toml` (overview §5.2; authoritative schema). Extend, never
//! rename. Unknown keys round-trip through `extra`; unknown BibTeX fields through
//! `bibtex_extra`.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tw_core::names;

pub const PAPER_SCHEMA: u32 = 1;
const PAPERS_DIR: &str = "library/papers/";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperFile {
    pub schema: u32,
    pub citekey: String,
    pub title: String,
    #[serde(default)]
    pub authors: Vec<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<String>,
    /// BibTeX entry type (`article`, `inproceedings`, `misc`, …).
    #[serde(default = "default_entry_type")]
    pub entry_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arxiv: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// BibTeX `pages` ("4452--4467").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<String>,
    #[serde(default, rename = "abstract", skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    /// Collection ids (`thesis.toml [[collections]]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub collections: Vec<String>,
    #[serde(with = "tw_core::tomldate::datetime")]
    pub added: DateTime<Utc>,
    /// Metadata could not be confirmed (no resolver match): shown as "Check details".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_review: bool,
    /// Any other BibTeX fields, preserved round-trip (`publisher`, `volume`, …).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bibtex_extra: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub reading: Reading,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<Highlight>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

fn default_entry_type() -> String {
    "article".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Author {
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<String>,
}

/// A PDF in `library/pdf/<sha>.pdf` (content-addressed, sha256 first 16 hex).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub sha: String,
    /// "arXiv v4", "camera-ready".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub pages: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub primary: bool,
    /// Printed label of the first numbered PDF page ("4452", "iv"); pages before
    /// `first_page_pdf` have no printed number. `None` = derive from the PDF labels,
    /// the entry's `pages` or the PDF page number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_page: Option<String>,
    /// 1-based PDF page where `first_page` starts (`None` = 1); cover sheets before it
    /// have no printed number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_page_pdf: Option<u32>,
    /// Where the PDF was downloaded from, so a missing file can be fetched again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Original file name ("9912.11370v1.pdf").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// The file was replaced by a different version (§8): the Reader explains that
    /// highlights were placed by their text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub version_changed: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum ReadingState {
    #[default]
    Unread,
    InProgress,
    Done,
}

/// `[reading]`. Pages are 0-based in the file and over IPC ("page 4 of 19" shows `page + 1`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    #[serde(default)]
    pub state: ReadingState,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub max_page: u32,
    #[serde(default)]
    pub percent: u32,
    #[serde(default, with = "tw_core::tomldate::opt_datetime", skip_serializing_if = "Option::is_none")]
    pub last_opened: Option<DateTime<Utc>>,
    #[serde(default)]
    pub seconds_read: u64,
    /// "Up next" order (To Read queue), lower first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_position: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum Relevance {
    Core,
    Supporting,
    Background,
    #[default]
    None,
}

impl Relevance {
    /// `Relevance::None` (serde skip helper for the note frontmatter).
    pub fn is_none(&self) -> bool {
        *self == Relevance::None
    }
}

/// One open question of the 02A "Paper note" panel. The note itself lives in
/// `notes/papers/<citekey>.md` (`crates/notes`); these value types stay here because the
/// reader/library IPC ([`crate::view::PaperNoteDto`]) uses them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Question {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum HighlightColor {
    #[default]
    Yellow,
    Green,
    Blue,
    Pink,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum HighlightKind {
    /// Text selection (rects follow the lines).
    #[default]
    Text,
    /// Rectangular area (figure/equation, 02A Area tool); one rect, no text.
    Area,
    /// Section note (Comment tool / ⌥-drag): bracket left of the paragraph + a note.
    Section,
}

/// `[[highlights]]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    /// ULID.
    pub id: String,
    #[serde(default)]
    pub color: HighlightColor,
    #[serde(default, skip_serializing_if = "is_text")]
    pub kind: HighlightKind,
    pub page: u32,
    #[serde(with = "tw_core::tomldate::datetime")]
    pub created: DateTime<Utc>,
    #[serde(default, with = "tw_core::tomldate::opt_datetime", skip_serializing_if = "Option::is_none")]
    pub edited: Option<DateTime<Utc>>,
    #[serde(default)]
    pub text: String,
    /// `[x0, y0, x1, y1]` in page points, top-left origin (see `pdf` crate docs).
    #[serde(default)]
    pub rects: Vec<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<QuoteAnchor>,
    /// "§2 Methods".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Where this highlight was quoted in the manuscript ("Used in Ch 3 · §3.1").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub used_in: Vec<ManuscriptAnchor>,
    /// Re-placing this highlight in a different PDF version failed: it stays listed
    /// with "Not found in this PDF" (never dropped).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_found: bool,
}

impl Highlight {
    /// The stored form as an opaque string, so a deleted highlight can be put back
    /// unchanged (same id, quote anchor and "Used in" links) by undo.
    pub fn to_snapshot(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }

    pub fn from_snapshot(text: &str) -> Result<Highlight, toml::de::Error> {
        toml::from_str(text)
    }
}

fn is_text(k: &HighlightKind) -> bool {
    *k == HighlightKind::Text
}

/// Text-quote selector context inside the PDF text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuoteAnchor {
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
}

/// A place in the manuscript, stored as a text-quote selector + line hint
/// (overview §5.2: never bare line numbers). Shared with notes (`[[links]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ManuscriptAnchor {
    /// Project-relative `.typ` path.
    pub file: String,
    pub quote: TextQuote,
    /// 1-based line where the quote was last found.
    #[serde(default)]
    pub line_hint: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct TextQuote {
    pub exact: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub suffix: String,
}

impl PaperFile {
    /// Project-relative path of the paper file.
    pub fn rel_path(citekey: &str) -> String {
        format!("{PAPERS_DIR}{}.toml", names::key_to_stem(citekey))
    }

    /// The cite key of a paper file's project-relative path (`None` for any other file).
    pub fn citekey_of(path: &str) -> Option<String> {
        let stem = path.strip_prefix(PAPERS_DIR)?.strip_suffix(".toml")?;
        (!stem.contains('/')).then(|| names::stem_to_key(stem))
    }

    /// Primary attachment (the one marked primary, else the first).
    pub fn primary_pdf(&self) -> Option<&Attachment> {
        self.attachments.iter().find(|a| a.primary).or_else(|| self.attachments.first())
    }

    pub fn primary_pdf_mut(&mut self) -> Option<&mut Attachment> {
        let i = self.attachments.iter().position(|a| a.primary).or(if self.attachments.is_empty() {
            None
        } else {
            Some(0)
        })?;
        self.attachments.get_mut(i)
    }

    pub fn parse(text: &str) -> Result<PaperFile, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }
}

/// Project-relative path of a stored PDF.
pub fn pdf_rel_path(sha16: &str) -> String {
    format!("library/pdf/{sha16}.pdf")
}
