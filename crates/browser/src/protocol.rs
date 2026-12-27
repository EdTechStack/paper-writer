//! Messages between the extension's panel and the helper. `extension/src/protocol.ts` is
//! generated from these types.
//!
//! Each request has a number (`seq`) and each answer names it (`re`). A `save` gets several
//! `item` answers; the last one has the phase `done`, `failed` or `waiting`.

use serde::{Deserialize, Serialize};
use specta::Type;

pub const PROTOCOL: u32 = 1;
/// One PDF piece, before base64. Larger messages hang in Search.
pub const MAX_PIECE: usize = 256 * 1024;
pub const MAX_PDF: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserId {
    Chrome,
    Edge,
    Search,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Request {
    pub protocol: u32,
    pub seq: u32,
    pub body: RequestBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum RequestBody {
    /// Said again until it is answered.
    Hello {
        browser: Option<BrowserId>,
        extension_version: String,
    },
    /// Piece `n` (from 0) of the PDF for `item`, base64. Piece 0 starts over.
    Piece {
        item: String,
        n: u32,
        data: String,
    },
    /// Save the paper, or add what came later (PDF, BibTeX) to the same `item`.
    Save(Box<SaveRequest>),
    /// The last known state of an item (the panel was closed and opened again).
    Status {
        item: String,
    },
    Undo {
        item: String,
    },
    Move {
        item: String,
        project: String,
    },
    /// Bring the app to the front (start it if needed) and show the paper.
    Show {
        item: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct SaveRequest {
    /// ULID made by the panel. The same one for everything that belongs to one paper.
    pub item: String,
    /// `None` = the project opened last.
    pub project: Option<String>,
    pub page: Option<PagePaper>,
    /// What the user pasted: BibTeX, a DOI, an arXiv id or a title.
    pub pasted: Option<String>,
    /// Set when all pieces of a PDF were sent before.
    pub pdf: Option<PagePdf>,
}

/// What the page says about its paper.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
pub struct PagePaper {
    pub url: String,
    pub title: Option<String>,
    /// As written on the page ("Vaswani, Ashish" or "Ashish Vaswani").
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    pub venue: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct PagePdf {
    /// A name to show; never used as a path.
    pub file_name: Option<String>,
    pub source_url: Option<String>,
    pub bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct Reply {
    pub re: u32,
    pub body: ReplyBody,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ReplyBody {
    Hello(HelloReply),
    /// A piece arrived.
    Ok,
    Item(ItemState),
    Error {
        code: ErrorCode,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct HelloReply {
    /// Another number than the panel's: "Restart your browser to finish the update".
    pub protocol: u32,
    pub app_version: String,
    /// Version of the extension this app brings. Another one than the running: reload once.
    pub extension_version: String,
    pub app_running: bool,
    pub projects: Vec<PanelProject>,
    /// The project opened last.
    pub project: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct PanelProject {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    /// The message is broken, too large or out of order.
    BadMessage,
    NotAPdf,
    TooLarge,
    UnknownItem,
    UnknownProject,
    /// Another protocol number.
    WrongVersion,
    Internal,
}

/// Everything the panel shows about one paper; also the content of `results/<item>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct ItemState {
    pub item: String,
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    pub project: Option<PanelProject>,
    pub citekey: Option<String>,
    pub title: Option<String>,
    /// "Vaswani, Shazeer, Parmar, et al."
    pub authors_short: Option<String>,
    pub year: Option<i32>,
    pub entry: Part,
    pub pdf: Part,
    /// One plain sentence when there is something to say ("Check details").
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// The app is closed or offline: the paper is kept and added later.
    Waiting,
    Working,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Added,
    AlreadyThere,
    /// The paper was there without a PDF and has one now.
    PdfAdded,
    Undone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Pending,
    Ok,
    Missing,
}

impl ItemState {
    /// A new item nothing is known about yet.
    pub fn new(item: impl Into<String>, phase: Phase) -> Self {
        ItemState {
            item: item.into(),
            phase,
            outcome: None,
            project: None,
            citekey: None,
            title: None,
            authors_short: None,
            year: None,
            entry: Part::Pending,
            pdf: Part::Pending,
            message: None,
        }
    }
}
