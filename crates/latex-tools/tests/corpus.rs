//! Corpus snapshots, texcount agreement and broken-input hardening.

use std::fmt::Write as _;
use std::path::PathBuf;

use latex_tools::headings;
use latex_tools::ide::{self, ProjectIndex};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/latex-tools")
}

fn fixtures() -> Vec<(&'static str, String)> {
    [
        "acl.tex",
        "ieee.tex",
        "memoir-thesis.tex",
        "koma-thesis.tex",
        "overleaf-export.tex",
        "article-tutorial.tex",
        "broken.tex",
    ]
    .into_iter()
    .map(|name| (name, std::fs::read_to_string(fixture_dir().join(name)).expect("fixture")))
    .collect()
}

fn render(name: &str, text: &str) -> String {
    let mut out = String::new();
    let tokens = latex_tools::token::tokenize(text);
    let tree = latex_tools::token::parse(text);
    writeln!(out, "file: {name}").unwrap();
    writeln!(out, "bytes: {} tokens: {} unclosed: {}", text.len(), tokens.len(), tree.errors.len()).unwrap();

    writeln!(out, "\n## headings").unwrap();
    for h in headings(text) {
        writeln!(out, "- L{} star={} label={:?} text={:?} range={:?}", h.level, h.starred, h.label, h.text, h.range)
            .unwrap();
    }

    writeln!(out, "\n## citations").unwrap();
    for c in latex_tools::scan_citations(text) {
        writeln!(out, "- {} line={} command={} range={:?}", c.key, c.line, c.command, c.key_range).unwrap();
    }

    writeln!(out, "\n## labels").unwrap();
    for l in latex_tools::labels(text) {
        writeln!(out, "- {} range={:?}", l.name, l.range).unwrap();
    }

    writeln!(out, "\n## references").unwrap();
    for r in latex_tools::references(text) {
        writeln!(out, "- {} command={} range={:?}", r.key, r.command, r.range).unwrap();
    }

    writeln!(out, "\n## includes").unwrap();
    for i in latex_tools::includes(text) {
        writeln!(out, "- {:?} range={:?}", i.path, i.range).unwrap();
    }

    writeln!(out, "\n## words\n{}", latex_tools::count_words(text)).unwrap();
    out
}

#[test]
fn corpus_snapshots() {
    for (name, text) in fixtures() {
        let stem = name.trim_end_matches(".tex");
        insta::assert_snapshot!(format!("corpus_{stem}"), render(name, &text));
    }
}

#[test]
fn word_counts_within_two_percent_of_texcount() {
    let expected = std::fs::read_to_string(fixture_dir().join("wordcounts.tsv")).expect("wordcounts.tsv");
    let mut checked = 0;
    for line in expected.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, words) = line.split_once('\t').expect("tab-separated");
        let expected: u32 = words.trim().parse().expect("number");
        let text = std::fs::read_to_string(fixture_dir().join(name)).expect("fixture");
        let actual = latex_tools::count_words(&text);
        let tolerance = (expected as f64 * 0.02).max(1.0);
        assert!(
            (actual as f64 - expected as f64).abs() <= tolerance,
            "{name}: our {actual} vs texcount {expected} (tolerance {tolerance})"
        );
        checked += 1;
    }
    assert!(checked >= 6, "checked {checked} fixtures");
}

#[test]
fn random_truncations_never_panic() {
    let index = ProjectIndex::default();
    for (_, text) in fixtures() {
        let boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..300 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let cut = boundaries[(state as usize) % boundaries.len()];
            let slice = &text[..cut];
            let _ = latex_tools::headings(slice);
            let _ = latex_tools::count_words(slice);
            let _ = latex_tools::scan_citations(slice);
            let _ = latex_tools::rename_citations(slice, "a", "b");
            let _ = latex_tools::labels(slice);
            let _ = latex_tools::references(slice);
            let _ = latex_tools::includes(slice);
            let _ = latex_tools::add_include(slice, "chapters/x", None);
            let _ = latex_tools::remove_include(slice, "chapters/x");
            let _ = latex_tools::rename_include(slice, "a", "b");
            let _ = latex_tools::reorder_includes(slice, &["a", "b"]);
            let _ = latex_tools::rename_first_heading(slice, "T");
            let _ = latex_tools::plain_text(slice);
            let _ = latex_tools::escape_text(slice);
            let _ = latex_tools::prose_runs(slice);
            let _ = latex_tools::magic_comments(slice);
            let _ = latex_tools::packages(slice);
            let _ = latex_tools::defined_commands(slice);
            let _ = latex_tools::token::tokenize(slice);
            let _ = latex_tools::token::parse(slice);
            let _ = ide::complete(&index, "main.tex", slice, slice.len());
            let _ = ide::tooltip(&index, "main.tex", slice, slice.len());
            let _ = ide::definition(&index, "main.tex", slice, slice.len());
            let _ = ide::is_prose_at(slice, slice.len());
        }
    }
}
