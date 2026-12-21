//! Re-place highlights in a different PDF version by their text quote (§8).
//! The file's content is never trusted: a highlight whose text cannot be found keeps
//! its note and page but is flagged `not_found` (the Reader shows "Not found in this PDF").
//! Area highlights have no text and are always flagged; nothing is ever dropped.

use std::path::Path;

use pdf::{FindHit, PdfEngine, Rect};
use tw_core::AppResult;

use crate::model::{Highlight, HighlightKind, PaperFile, QuoteAnchor};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reanchored {
    pub placed: u32,
    pub not_found: u32,
}

/// Rewrite page + rects of every highlight of `paper` from `pdf`.
pub fn reanchor(paper: &mut PaperFile, pdf: &Path) -> AppResult<Reanchored> {
    let engine = PdfEngine::global();
    let pages = engine.full_text(pdf)?;
    let mut out = Reanchored::default();
    for h in &mut paper.highlights {
        if h.kind == HighlightKind::Area || h.text.trim().is_empty() {
            h.not_found = true;
            h.rects.clear();
            out.not_found += 1;
            continue;
        }
        let hits = engine.find(pdf, &h.text)?;
        match best_hit(h, &hits, &pages) {
            Some(hit) => {
                h.page = hit.page;
                h.rects = hit.rects.iter().map(|r| [r.x0, r.y0, r.x1, r.y1]).collect();
                h.not_found = false;
                out.placed += 1;
            }
            None => {
                h.not_found = true;
                h.rects.clear();
                out.not_found += 1;
            }
        }
    }
    Ok(out)
}

/// The hit whose surrounding text best matches the stored quote anchor.
fn best_hit<'a>(h: &Highlight, hits: &'a [FindHit], pages: &[String]) -> Option<&'a FindHit> {
    let needle = norm(&h.text);
    if needle.is_empty() {
        return None;
    }
    let mut best: Option<(i32, &FindHit)> = None;
    for hit in hits {
        let Some(page) = pages.get(hit.page as usize) else { continue };
        let text = norm(page);
        let hit_index = hits.iter().filter(|x| x.page == hit.page).position(|x| std::ptr::eq(x, hit)).unwrap_or(0);
        let Some(pos) = nth_match(&text, &needle, hit_index) else { continue };
        let score = anchor_score(&text, pos, needle.len(), h.anchor.as_ref());
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, hit));
        }
    }
    best.map(|(_, hit)| hit)
}

fn anchor_score(text: &str, pos: usize, len: usize, anchor: Option<&QuoteAnchor>) -> i32 {
    let Some(a) = anchor else { return 0 };
    let before = &text[..pos];
    let after = &text[pos + len..];
    let prefix = norm(&a.prefix);
    let suffix = norm(&a.suffix);
    // `norm` trims the separating space the page text still has at the boundary.
    let p = !prefix.is_empty() && before.trim_end().ends_with(prefix.as_str());
    let s = !suffix.is_empty() && after.trim_start().starts_with(suffix.as_str());
    i32::from(p) + i32::from(s)
}

/// `index`-th occurrence of `needle` in `text` (byte offset).
fn nth_match(text: &str, needle: &str, index: usize) -> Option<usize> {
    text.match_indices(needle).nth(index).map(|(i, _)| i)
}

/// Lowercase + collapse whitespace after the same folding `PdfEngine::find` uses
/// (ligatures, soft hyphens, odd spaces); `full_text` already joins line hyphens.
fn norm(s: &str) -> String {
    pdf::normalize_text(s).split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Copy of the rect mapping used by `pdf::Rect` (kept here so tests can build expectations).
pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect { x0, y0, x1, y1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{HighlightColor, PaperFile};
    use chrono::Utc;

    fn fixture() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf/tests/fixtures/text.pdf")
    }

    fn pdfium() -> bool {
        PdfEngine::global().library_path().is_some()
    }

    fn paper(text: &str, anchor: QuoteAnchor) -> PaperFile {
        let mut p = PaperFile::new("a2020", Utc::now());
        p.highlights.push(Highlight {
            id: "h1".into(),
            color: HighlightColor::Yellow,
            kind: HighlightKind::Text,
            page: 0,
            created: Utc::now(),
            edited: None,
            text: text.into(),
            rects: vec![[1.0, 2.0, 3.0, 4.0]],
            anchor: Some(anchor),
            section: None,
            note: Some("keep me".into()),
            used_in: Vec::new(),
            not_found: false,
        });
        p
    }

    #[test]
    fn places_by_text_and_rewrites_page_and_rects() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping");
            return;
        }
        let mut p = paper("We combine retrieval with generation", QuoteAnchor::default());
        let r = reanchor(&mut p, &fixture()).unwrap();
        assert_eq!(r, Reanchored { placed: 1, not_found: 0 });
        let h = &p.highlights[0];
        assert!(!h.not_found);
        assert_eq!(h.page, 0);
        assert!(!h.rects.is_empty());
        assert!(h.rects.iter().all(|q| q[0] < q[2] && q[1] < q[3]));
        assert_eq!(h.note.as_deref(), Some("keep me"));
    }

    #[test]
    fn keeps_unfindable_highlight_with_its_note_and_flag() {
        if !pdfium() {
            eprintln!("PDFium not found: skipping");
            return;
        }
        let mut p = paper("a sentence that is not in this PDF", QuoteAnchor::default());
        let r = reanchor(&mut p, &fixture()).unwrap();
        assert_eq!(r, Reanchored { placed: 0, not_found: 1 });
        let h = &p.highlights[0];
        assert!(h.not_found);
        assert!(h.rects.is_empty());
        assert_eq!(h.note.as_deref(), Some("keep me"));
        assert_eq!(h.text, "a sentence that is not in this PDF");
    }

    #[test]
    fn folded_characters_and_spaced_anchors_still_place_the_quote() {
        let mut p = paper("efficient retrieval", QuoteAnchor::default());
        let h = &mut p.highlights[0];
        h.anchor = Some(QuoteAnchor { prefix: "an ".into(), suffix: " pipeline".into() });
        let pages = vec!["An e\u{FB03}cient retrieval pipeline.".to_string()];
        let hits = vec![FindHit { page: 0, rects: Vec::new(), context: String::new() }];
        let hit = best_hit(h, &hits, &pages).expect("ligature must fold like PdfEngine::find");
        assert_eq!(hit.page, 0);
        // Both boundaries match after trimming the separating space.
        let text = norm(&pages[0]);
        let pos = nth_match(&text, &norm(&h.text), 0).unwrap();
        assert_eq!(anchor_score(&text, pos, norm(&h.text).len(), h.anchor.as_ref()), 2);
    }

    #[test]
    fn area_highlights_are_kept_not_found() {
        let mut p = paper("", QuoteAnchor::default());
        p.highlights[0].kind = HighlightKind::Area;
        let r = reanchor(&mut p, &fixture()).unwrap();
        assert_eq!(r, Reanchored { placed: 0, not_found: 1 });
        assert!(p.highlights[0].not_found);
        assert!(p.highlights[0].rects.is_empty());
    }

    #[test]
    fn anchor_disambiguates_repeated_text() {
        // "retrieval" occurs several times on page 0; the prefix picks the title.
        let mut p = paper(
            "Retrieval",
            QuoteAnchor { prefix: "Selecting Evidence before Writing Grounded Answers".into(), suffix: String::new() },
        );
        if !pdfium() {
            eprintln!("PDFium not found: skipping");
            return;
        }
        let r = reanchor(&mut p, &fixture()).unwrap();
        assert_eq!(r.placed, 1);
        assert!(!p.highlights[0].not_found);
    }
}
