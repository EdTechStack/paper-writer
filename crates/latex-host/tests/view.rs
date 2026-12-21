//! PDF output of the latex-view slice: page hashes, page text, document info.

mod common;

use common::Fixture;
use engine_host::Response;
use engine_host::protocol::MarkerKind;
use latex_host::{build, view};

fn document_info(fixture: &Fixture) -> engine_host::DocumentInfo {
    match view::document_info(Some(&fixture.pdf())) {
        Response::DocumentInfo(info) => info,
        other => panic!("unexpected response: {other:?}"),
    }
}

#[test]
fn page_hashes_are_content_hashes() {
    let fixture = Fixture::new();
    let before = build::page_meta(&fixture.pdf());
    assert_eq!(before.len(), 3);

    // Same PDF under another name: identical hashes.
    let copy = fixture.build().join("copy.pdf");
    std::fs::copy(fixture.pdf(), &copy).unwrap();
    assert_eq!(build::page_meta(&copy), before);

    // A rebuild that changed text on the last page only keeps pages 1 and 2 warm.
    let changed = build::page_meta(&fixture.changed_pdf());
    assert_eq!(changed.len(), before.len());
    assert_eq!(changed[0].hash, before[0].hash, "page 1 unchanged");
    assert_eq!(changed[1].hash, before[1].hash, "page 2 unchanged");
    assert_ne!(changed[2].hash, before[2].hash, "page 3 changed");
}

#[test]
fn render_pages_returns_png_with_the_content_hash() {
    let fixture = Fixture::new();
    let hashes = build::page_meta(&fixture.pdf());
    let response = view::render_pages(Some(&fixture.pdf()), &[1], &engine_host::RenderFormat::Png { scale: 2.0 });
    let Response::Rendered(pages) = response else { panic!("rendered") };
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].page, 1);
    assert_eq!(pages[0].hash, hashes[1].hash);
    assert!(matches!(pages[0].format, engine_host::protocol::RenderedFormat::Png));
    assert!(pages[0].bytes.starts_with(&[0x89, b'P', b'N', b'G']));
}

#[test]
fn page_text_uses_the_page_hash() {
    let fixture = Fixture::new();
    let hashes = build::page_meta(&fixture.pdf());
    let response = view::page_text(Some(&fixture.pdf()), 1);
    let Response::PageText(text) = response else { panic!("page text") };
    assert_eq!(text.hash, hashes[1].hash);
    assert!(!text.runs.is_empty());
    assert!(text.runs.iter().any(|r| r.text.contains("Introduction")), "{:?}", text.runs);
    assert!(text.runs.iter().all(|r| r.line < 200));
}

#[test]
fn page_text_runs_are_whole_lines_whose_words_touch() {
    let fixture = Fixture::new();
    let Response::PageText(text) = view::page_text(Some(&fixture.pdf()), 1) else { panic!("page text") };
    // One run per line, so the selection layer has no gaps between words.
    let mut lines: Vec<u32> = text.runs.iter().map(|r| r.line).collect();
    lines.dedup();
    assert_eq!(lines.len(), text.runs.len());
    let run = text.runs.iter().find(|r| r.text.split(' ').count() > 3).expect("a line of several words");
    assert_eq!(run.char_x.len(), run.text.chars().count());
    assert!(run.char_x.windows(2).all(|w| w[0] <= w[1]), "{:?}", run.char_x);
    // The space after a word starts where the word ends, before the next word.
    let space = run.text.chars().position(|c| c == ' ').unwrap();
    assert!(run.char_x[space] > run.char_x[space - 1] && run.char_x[space] < run.char_x[space + 1]);
    assert!(*run.char_x.last().unwrap() as f64 <= run.width_pt);
}

#[test]
fn document_info_reads_citations_markers_and_words() {
    let fixture = Fixture::new();
    let info = document_info(&fixture);
    assert_eq!(info.page_count, 3);
    assert_eq!(info.cited_keys, ["fenwick2009weighted", "abernathy2020selecting"]);
    assert!(info.body_words > 20, "body words {}", info.body_words);
    assert_eq!(info.front_matter_pages, 1, "front matter ends on page 2");
    assert_eq!(info.back_matter_page, Some(2));

    let field = info.markers.iter().find(|m| m.key == "title").expect("title marker");
    assert_eq!(field.kind, MarkerKind::Field);
    assert_eq!(field.page, 0);
    assert!(field.y_pt > 0.0);

    let part = info.markers.iter().find(|m| m.key == "appendix").expect("appendix marker");
    assert_eq!(part.kind, MarkerKind::Part);
    assert_eq!(part.page, 2);
    assert!(part.width_pt > 500.0 && part.height_pt > 700.0);
}

#[test]
fn labels_get_pages_from_the_aux() {
    let fixture = Fixture::new();
    let info = document_info(&fixture);
    let labels: std::collections::HashMap<_, _> = info.labels.iter().map(|l| (l.name.as_str(), l)).collect();
    assert_eq!(labels["sec:intro"].page, Some(1));
    assert_eq!(labels["sec:intro"].kind, "heading");
    assert_eq!(labels["fig:pipeline"].page, Some(1));
    assert_eq!(labels["fig:pipeline"].kind, "figure");
}

#[test]
fn outline_comes_from_the_included_files() {
    let fixture = Fixture::new();
    let info = document_info(&fixture);
    let titles: Vec<&str> = info.headings.iter().map(|h| h.text.as_str()).collect();
    assert_eq!(titles, ["Introduction", "Method", "Scoring", "Conclusion", "Appendix"]);
    assert_eq!(info.headings[1].page, 1, "Method is on page 2");
    assert_eq!(info.headings[1].span.as_ref().map(|s| s.path.as_str()), Some("chapters/body.tex"));
    assert_eq!(info.headings[2].number.as_deref(), Some("2.1"));
}
