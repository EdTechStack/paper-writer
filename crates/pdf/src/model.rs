//! IPC-facing PDF types (`specta::Type`; exported through the reader commands).

use serde::{Deserialize, Serialize};

/// Rectangle in page points, top-left origin (`x0 < x1`, `y0 < y1`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Page size in points (after rotation).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PageSize {
    pub w: f32,
    pub h: f32,
}

/// What import and the reader need to know about a PDF.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PdfInfo {
    pub page_count: u32,
    pub pages: Vec<PageSize>,
    /// Info dict / XMP.
    pub meta_title: Option<String>,
    pub meta_author: Option<String>,
    /// From info/XMP or the text of pages 1–2 (`detect_doi`).
    pub doi: Option<String>,
    /// `9912.10000` (version stripped) or legacy `cs/0112017`.
    pub arxiv: Option<String>,
    /// Largest-font text block on page 1.
    pub title_candidate: Option<String>,
    /// Text of pages 1–2 (normalized), for resolvers and the title match.
    pub first_pages_text: String,
    /// `false` for scanned PDFs ("This PDF has no text layer. Highlights are area-only.").
    pub has_text: bool,
    /// Bookmarks (sections for "§2 Methods"); empty when the PDF has none.
    pub outline: Vec<PdfSection>,
    /// Printed page labels (`/PageLabels`), one per page, when they differ from 1, 2, 3….
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_labels: Option<Vec<String>>,
}

/// A section from the outline/bookmarks or the font-size heuristic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PdfSection {
    /// "§2 Methods" style label as shown in margin notes.
    pub title: String,
    pub level: u32,
    pub page: u32,
    /// Top of the heading on the page (pt).
    pub y: f32,
}

/// Text layer of one page: `{ w, h, lines: [{ y0, y1, words: [[x0, x1, "text"]] }] }`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TextLayer {
    pub page: u32,
    pub w: f32,
    pub h: f32,
    pub lines: Vec<TextLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TextLine {
    pub y0: f32,
    pub y1: f32,
    pub words: Vec<TextWord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct TextWord {
    pub x0: f32,
    pub x1: f32,
    pub text: String,
}

/// One ⌘F match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct FindHit {
    pub page: u32,
    pub rects: Vec<Rect>,
    /// Some context around the match for the find bar.
    pub context: String,
}
