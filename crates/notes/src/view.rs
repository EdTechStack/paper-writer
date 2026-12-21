//! Notes IPC view types (07A, 07B, 03B, 03D, 00H), returned by `commands/notes.rs`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tw_core::ProjectId;

use crate::model::NoteKind;
use library::view::UsageDto;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum NotesFilter {
    #[default]
    All,
    OnPapers,
    Ideas,
    Supervisor,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NotesQuery {
    pub filter: NotesFilter,
    /// Live search (07B); matched ranges come back in the items.
    pub search: Option<String>,
    /// 03B "This chapter": notes linked to this file **or** about papers cited in it.
    pub chapter: Option<String>,
    /// Notes about one paper (reader, inspector).
    pub paper: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NotesPage {
    /// Ordered: pinned, then by `updated` (newest first); the UI groups by `bucket`.
    pub items: Vec<NoteListItem>,
    pub counts: NotesCounts,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NotesCounts {
    pub all: u32,
    pub on_papers: u32,
    pub ideas: u32,
    pub supervisor: u32,
    /// "31 linked to papers".
    pub linked_to_papers: u32,
    /// 03B "This chapter 12" (when `chapter` was given).
    pub this_chapter: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum NoteBucket {
    Pinned,
    ThisWeek,
    Earlier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteListItem {
    pub project_id: ProjectId,
    pub id: String,
    pub title: String,
    pub kind: NoteKind,
    pub pinned: bool,
    pub bucket: NoteBucket,
    pub updated: DateTime<Utc>,
    /// Two-line excerpt (plain text, markdown stripped).
    pub excerpt: String,
    pub paper: Option<NotePaper>,
    /// First manuscript anchor: "Ch 3" chip / 03B "Line 24" link.
    pub anchor: Option<UsageDto>,
    /// 07B: matched ranges `[start, end)` (UTF-16) in `title` / `excerpt`.
    pub title_matches: Vec<[u32; 2]>,
    pub excerpt_matches: Vec<[u32; 2]>,
    /// All Notes (00H): project name.
    pub project_title: Option<String>,
}

/// The paper a note is about (07A list line, 03B card meta "@abernathy2020selecting · p. 4").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NotePaper {
    pub citekey: String,
    pub title: String,
    /// "Abernathy et al. 2020".
    pub short: String,
    pub page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteDetail {
    pub item: NoteListItem,
    /// Project-relative path of the `.md` file.
    pub path: String,
    pub body: String,
    pub tags: Vec<String>,
    pub created: DateTime<Utc>,
    /// Manuscript anchors, resolved ("Ch 3 · §3.1, line 42"; `lost` → relink button).
    pub links: Vec<UsageDto>,
    /// LINKED FROM: other notes linking here + manuscript anchors.
    pub backlinks: Vec<Backlink>,
    /// Highlight quoted by this note, for "✓ Highlight on p. 4 · matches the PDF" (03D).
    pub highlight: Option<QuotedHighlight>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Backlink {
    Note {
        id: String,
        title: String,
    },
    /// `03-retrieval.typ:42` in mono accent.
    Manuscript {
        file: String,
        line: u32,
        offset: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct QuotedHighlight {
    pub citekey: String,
    pub highlight_id: String,
    pub page: u32,
    /// The quote in the note equals the highlight text (normalized whitespace).
    pub matches_pdf: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NewNote {
    pub title: String,
    pub kind: NoteKind,
    pub paper: Option<String>,
    pub page: Option<u32>,
    /// Highlight this note quotes / annotates.
    pub highlight: Option<String>,
    pub body: String,
    /// Link to the manuscript at a position (UTF-16 offset in `file`).
    pub link: Option<NoteLinkInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteLinkInput {
    pub file: String,
    /// UTF-16 offset of the start of the quoted text.
    pub offset: u32,
    /// Quoted text (`exact` of the selector); empty = the word/line at `offset`.
    pub exact: String,
}

/// Field-level patch; `None` = unchanged.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteMetaPatch {
    pub title: Option<String>,
    pub pinned: Option<bool>,
    pub kind: Option<NoteKind>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteSaved {
    pub id: String,
    pub updated: DateTime<Utc>,
}

/// `[[` autocomplete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct NoteTitle {
    pub id: String,
    pub title: String,
}
