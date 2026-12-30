//! Import pipeline (Issue 3 §2; owner: slice `import`): ingest → extract (`pdf`) →
//! resolve metadata (`resolvers`: Crossref, arXiv, Semantic Scholar, Unpaywall; one
//! `reqwest` client, 8 s timeout, 2 retries, max 2 per host, `Retry-After`, 30-day
//! response cache in `cache/http`) → open-access PDF → write via `LibraryService`.
//! Sources: dropped/chosen PDFs and folders, pasted DOI/arXiv/BibTeX, `.bib` files,
//! Zotero (`zotero.sqlite` + Better BibTeX). Offline items are retried automatically.

use std::path::PathBuf;

use chrono::{DateTime, Utc};

use crate::model::{HighlightColor, HighlightKind, PaperFile};

pub mod arxiv;
pub mod bibtex_file;
pub mod browser;
pub mod crossref;
pub mod http;
pub mod meta;
pub mod parse;
pub mod pipeline;
pub mod resolve;
pub mod semantic_scholar;
pub mod types;
pub mod unpaywall;
pub mod zotero;

pub use types::*;

/// A paper with metadata from its source (BibTeX, Zotero): written as-is (no resolving),
/// keys kept, PDFs attached (first = primary).
#[derive(Debug, Clone, Default)]
pub struct ImportedPaper {
    /// Pending-row label (cite key, title).
    pub label: String,
    /// `citekey` empty = generate with the user's pattern.
    pub paper: PaperFile,
    pub pdfs: Vec<PathBuf>,
    /// Source collection ids (Zotero collection ids as strings).
    pub collections: Vec<String>,
    /// Zotero 7 annotations on `pdfs[annotation.pdf]`.
    pub annotations: Vec<SourceAnnotation>,
}

impl Default for PaperFile {
    fn default() -> Self {
        PaperFile::new("", DateTime::<Utc>::UNIX_EPOCH)
    }
}

/// An annotation from another app; rects in PDF user space (bottom-left origin) until
/// the PDF's page heights are known.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceAnnotation {
    pub pdf: usize,
    pub kind: HighlightKind,
    pub color: HighlightColor,
    pub page: u32,
    pub text: String,
    pub note: Option<String>,
    /// `[x0, y0, x1, y1]`, PDF user space.
    pub rects: Vec<[f32; 4]>,
    pub created: DateTime<Utc>,
}

impl SourceAnnotation {
    /// Our highlight (top-left origin) for a page `height` points tall.
    pub fn to_highlight(&self, height: f32) -> crate::model::Highlight {
        let rects = self
            .rects
            .iter()
            .map(|r| {
                let (x0, x1) = (r[0].min(r[2]), r[0].max(r[2]));
                let (y0, y1) = (r[1].min(r[3]), r[1].max(r[3]));
                [x0, height - y1, x1, height - y0]
            })
            .collect();
        crate::model::Highlight {
            id: ulid::Ulid::new().to_string(),
            color: self.color,
            kind: self.kind,
            page: self.page,
            created: self.created,
            edited: None,
            text: self.text.clone(),
            rects,
            anchor: None,
            section: None,
            note: self.note.clone(),
            used_in: Vec::new(),
            not_found: false,
        }
    }
}

/// Nearest of our four highlight colors to a `#rrggbb` color (Zotero's palette).
pub fn nearest_color(hex: &str) -> HighlightColor {
    let h = hex.trim().trim_start_matches('#');
    let Ok(v) = u32::from_str_radix(h.get(..6).unwrap_or(""), 16) else { return HighlightColor::Yellow };
    let (r, g, b) = (((v >> 16) & 255) as i32, ((v >> 8) & 255) as i32, (v & 255) as i32);
    let palette = [
        (HighlightColor::Yellow, (255, 212, 59)),
        (HighlightColor::Green, (92, 200, 130)),
        (HighlightColor::Blue, (127, 163, 242)),
        (HighlightColor::Pink, (240, 110, 170)),
    ];
    // Grays (Zotero's gray) and oranges read best as yellow.
    if (r - g).abs() < 16 && (g - b).abs() < 16 {
        return HighlightColor::Yellow;
    }
    palette
        .iter()
        .min_by_key(|(_, (pr, pg, pb))| (r - pr).pow(2) + (g - pg).pow(2) + (b - pb).pow(2))
        .map(|(c, _)| *c)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zotero_colors() {
        let cases = [
            ("#ffd400", HighlightColor::Yellow),
            ("#ff6666", HighlightColor::Pink),
            ("#5fb236", HighlightColor::Green),
            ("#2ea8e5", HighlightColor::Blue),
            ("#a28ae5", HighlightColor::Blue),
            ("#e56eee", HighlightColor::Pink),
            ("#f19837", HighlightColor::Yellow),
            ("#aaaaaa", HighlightColor::Yellow),
            ("bogus", HighlightColor::Yellow),
        ];
        for (hex, want) in cases {
            assert_eq!(nearest_color(hex), want, "{hex}");
        }
    }

    #[test]
    fn flips_rects_to_top_left() {
        let a = SourceAnnotation {
            pdf: 0,
            kind: HighlightKind::Text,
            color: HighlightColor::Yellow,
            page: 0,
            text: "x".into(),
            note: None,
            rects: vec![[72.0, 690.0, 300.0, 702.0]],
            created: DateTime::<Utc>::UNIX_EPOCH,
        };
        assert_eq!(a.to_highlight(792.0).rects, vec![[72.0, 90.0, 300.0, 102.0]]);
    }
}
