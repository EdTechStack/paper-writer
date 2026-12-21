//! Issue 4 §8 demo states: twelve papers whose PDF file stays on "the other Mac",
//! and one paper replaced by a different PDF version (02E). Everything is derived
//! from the seeded library, so the UI never hard-codes these states.

use library::HighlightColor;

use super::DemoLibrary;

/// Papers whose `library/pdf/<sha>.pdf` is intentionally absent (01J: "12 PDFs not on this Mac").
pub const MISSING: &[&str] = &[
    "dagnino2023fewshot",
    "dahlgren2020tokenlevel",
    "bellweather2020hidden",
    "iversen2019rethinking",
    "jarvis2020learning",
    "jessup2019maintaining",
    "kestrel2017uncertainty",
    "kirkland2018sharded",
    "larkspur2017passage",
    "lindqvist2019selecting",
    "marlow2021study",
    "merriweather2018supporting",
];

/// The 02E paper: its recorded PDF was replaced by another version.
pub const DIFFERENT_VERSION: &str = "everhart2023lookahead";

/// 02E "Not found in this PDF" card text (the quote no longer exists in the new version).
pub const NOT_FOUND_TEXT: &str = "their answers still cannot be traced to a source";

pub fn apply(lib: &mut DemoLibrary) {
    lib.missing_pdfs = MISSING.iter().map(|k| (*k).to_string()).collect();
    if let Some(retro) = lib.papers.iter_mut().find(|p| p.citekey == DIFFERENT_VERSION) {
        different_version(retro);
    }
}

/// 02E: a different PDF version; one quote in the new text layer is gone.
fn different_version(p: &mut library::PaperFile) {
    if let Some(a) = p.primary_pdf_mut() {
        a.version_changed = true;
    }
    // 02E looks at page 4: the fixture's changed highlights sit there.
    for h in p.highlights.iter_mut().take(3) {
        h.page = 3;
    }
    if let Some(h) = p.highlights.first_mut() {
        h.text = NOT_FOUND_TEXT.into();
        h.color = HighlightColor::Pink;
        h.rects.clear();
        h.note = Some("Motivation sentence for the intro.".into());
        h.section = Some("§2 Methods".into());
        h.not_found = true;
    }
    if let Some(h) = p.highlights.get_mut(1) {
        h.note = Some("Retriever = Dune, frozen index — cf. Ballard 2020".into());
    }
    if let Some(h) = p.highlights.get_mut(2) {
        h.note = Some("This is the variant I compare against in §3.1".into());
    }
}
