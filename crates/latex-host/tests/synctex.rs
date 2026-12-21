//! SyncTeX click ↔ cursor mapping on the committed seminar fixture.

mod common;

use std::path::Path;

use common::Fixture;
use latex_host::synctex::SyncTex;

fn line_of(path: &Path, needle: &str) -> u32 {
    let text = std::fs::read_to_string(path).expect("source");
    text.lines()
        .position(|line| line.contains(needle))
        .map(|i| i as u32 + 1)
        .unwrap_or_else(|| panic!("{needle} not in {}", path.display()))
}

#[test]
fn click_on_a_heading_maps_to_its_source_line() {
    let fixture = Fixture::new();
    assert!(fixture.pdf().is_file(), "pdf missing: {}", fixture.pdf().display());
    let gz = fixture.pdf().with_extension("synctex.gz");
    assert!(gz.is_file(), "synctex missing: {}", gz.display());
    let synctex = SyncTex::load(&fixture.pdf()).expect("synctex");
    // Page 2 (0-based 1), first line "1 Introduction": baseline 651.258 bp from
    // the bottom of a letter page, i.e. ≈ 141 bp from the top; x ≈ 126 bp.
    let hit = synctex.click(1, 130.0, 136.0, fixture.path()).expect("click hit");
    assert_eq!(hit.path, "main.tex");
    let expected = line_of(&fixture.path().join("main.tex"), "\\section{Introduction}");
    assert!(hit.line.abs_diff(expected) <= 1, "line {} vs {expected}", hit.line);
}

#[test]
fn cursor_returns_the_box_on_the_right_page() {
    let fixture = Fixture::new();
    let gz = fixture.pdf().with_extension("synctex.gz");
    assert!(gz.is_file(), "synctex missing: {}", gz.display());
    let synctex = SyncTex::load(&fixture.pdf()).expect("synctex");
    let line = line_of(&fixture.path().join("chapters/body.tex"), "\\section{Method}");
    let boxes = synctex.cursor("chapters/body.tex", line, 0, fixture.path());
    assert_eq!(boxes.len(), 1, "{boxes:?}");
    assert_eq!(boxes[0].page, 1, "Method is on page 2 of the PDF");
    assert!(boxes[0].bottom_pt > boxes[0].top_pt);

    let line = line_of(&fixture.path().join("chapters/body.tex"), "\\subsection{Scoring}");
    let boxes = synctex.cursor("chapters/body.tex", line, 1, fixture.path());
    assert_eq!(boxes.first().map(|b| b.page), Some(1), "{boxes:?}");
}
