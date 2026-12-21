//! Insta snapshots of diffmark output (the corpus is shared with the engine's compile
//! test, `crates/typst-engine/tests/diffmark.rs`).

use typst_tools::diffmark::{ChangeKind, IMPORT_LINE, mark};

include!("diffmark_cases.rs.in");

#[test]
fn corpus_has_at_least_15_cases() {
    assert!(CASES.len() >= 15);
}

#[test]
fn marked_sources() {
    for (name, base, target) in CASES {
        let m = mark(base, target, 1);
        let kinds: Vec<String> = m.changes.iter().map(|c| format!("{}:{:?}@{}", c.n, c.kind, c.line)).collect();
        let body = m.source.strip_prefix(IMPORT_LINE).unwrap_or(&m.source);
        insta::assert_snapshot!(*name, format!("changes: {}\n---\n{body}", kinds.join(", ")));
    }
}

#[test]
fn unchanged_file_is_untouched() {
    let src = "= A\n\nSome text.\n";
    let m = mark(src, src, 1);
    assert_eq!(m.source, src);
    assert!(m.changes.is_empty());
}

#[test]
fn numbering_starts_at_first() {
    let m = mark("a b c\n", "a x c\n", 7);
    assert_eq!(m.changes.first().map(|c| c.n), Some(7));
    assert!(m.source.contains("<tw-change-7>"));
}

#[test]
fn whitespace_only_changes_are_not_marked() {
    let m = mark("Some text here.\n", "Some  text\nhere.\n", 1);
    assert!(m.changes.is_empty(), "{}", m.source);
}

#[test]
fn table_added_is_one_changed_block() {
    let (_, base, target) = CASES.iter().find(|c| c.0 == "table_added").unwrap();
    let m = mark(base, target, 1);
    assert_eq!(m.changes.len(), 1);
    assert_eq!(m.changes[0].kind, ChangeKind::Changed);
    assert!(m.source.contains("#tw-changed[#metadata(1)<tw-change-1>#figure("));
    assert!(m.source.contains(") <tab:granularity>]\n"));
}
