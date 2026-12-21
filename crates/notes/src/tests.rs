//! Note file format tests (frontmatter round-trip, overview §5.2).

use chrono::{DateTime, Utc};
use library::{ManuscriptAnchor, TextQuote};

use crate::model::*;

const SAMPLE: &str = r#"+++
id = "01JC8ZQ4R7N2B5K9X3M6P1T0AA"
title = "Sequence vs. token retrieval"
kind = "paper"                # paper | idea | supervisor | general
paper = "abernathy2020selecting"
page = 4
pinned = true
tags = []
created = 2026-11-05T10:00:00Z
updated = 2026-11-07T12:00:00Z
mood = "curious"
[[links]]
file = "chapters/03-retrieval.typ"
quote = { exact = "the whole output", prefix = "commits to one passage for\n", suffix = ", Tessera" }
line_hint = 24
+++
Lattice-Sequence commits to one retrieved passage… @abernathy2020selecting … [[Tessera reflection tokens]]
- [x] Add Table 3.1 comparing granularity
"#;

fn utc(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

#[test]
fn parses_the_overview_example() {
    let n = NoteFile::parse(SAMPLE).unwrap();
    assert_eq!(n.meta.id, "01JC8ZQ4R7N2B5K9X3M6P1T0AA");
    assert_eq!(n.meta.kind, NoteKind::Paper);
    assert_eq!(n.meta.paper.as_deref(), Some("abernathy2020selecting"));
    assert_eq!(n.meta.page, Some(4));
    assert!(n.meta.pinned);
    assert_eq!(n.meta.created, utc("2026-11-05T10:00:00Z"));
    assert_eq!(
        n.meta.links,
        vec![ManuscriptAnchor {
            file: "chapters/03-retrieval.typ".into(),
            quote: TextQuote {
                exact: "the whole output".into(),
                prefix: "commits to one passage for\n".into(),
                suffix: ", Tessera".into()
            },
            line_hint: 24,
        }]
    );
    assert_eq!(n.meta.extra.get("mood").and_then(|v| v.as_str()), Some("curious"));
    assert!(n.body.starts_with("Lattice-Sequence commits"));
    assert!(n.body.ends_with("granularity\n"));
}

#[test]
fn round_trips() {
    let n = NoteFile::parse(SAMPLE).unwrap();
    let text = n.to_text();
    let again = NoteFile::parse(&text).unwrap();
    assert_eq!(again, n);
    // Serialization is stable (writing an unchanged note changes nothing).
    assert_eq!(again.to_text(), text);
    // Unknown keys survive.
    assert!(text.contains("mood = \"curious\""), "{text}");
}

#[test]
fn minimal_notes_and_edge_cases() {
    let n = NoteFile {
        meta: NoteMeta {
            id: "01JC8ZQ4R7N2B5K9X3M6P1T0AB".into(),
            title: "Idea: \"quoted\" +++ title".into(),
            kind: NoteKind::General,
            paper: None,
            page: None,
            highlight: None,
            pinned: false,
            tags: vec!["rag".into()],
            created: utc("2026-11-05T10:00:00Z"),
            updated: utc("2026-11-05T10:00:00Z"),
            links: vec![],
            headline: None,
            relevance: library::Relevance::None,
            questions: Vec::new(),
            extra: toml::Table::new(),
        },
        // A body that itself contains a fence line and no trailing newline.
        body: "first\n+++\nsecond".into(),
    };
    let text = n.to_text();
    assert!(!text.contains("pinned"), "defaults are omitted: {text}");
    assert_eq!(NoteFile::parse(&text).unwrap(), n);
    // CRLF + BOM.
    let crlf = format!("\u{feff}{}", text.replace('\n', "\r\n"));
    let parsed = NoteFile::parse(&crlf).unwrap();
    assert_eq!(parsed.meta, n.meta);
    // Empty body.
    let empty = NoteFile { body: String::new(), ..n.clone() };
    assert_eq!(NoteFile::parse(&empty.to_text()).unwrap(), empty);
}

#[test]
fn rejects_broken_files() {
    assert_eq!(NoteFile::parse("# just markdown"), Err(ParseError::NoFrontmatter));
    assert_eq!(NoteFile::parse("+++\ntitle = \"x\"\n"), Err(ParseError::Unterminated));
    assert!(matches!(NoteFile::parse("+++\ntitle = \n+++\n"), Err(ParseError::Toml(_))));
}

#[test]
fn file_names() {
    assert_eq!(slugify("Sequence vs. token retrieval"), "sequence-vs-token-retrieval");
    assert_eq!(slugify("???"), "note");
    assert!(slugify(&"long words ".repeat(20)).len() <= 60);
    assert_eq!(NoteFile::id_from_file_name("01JC8ZQ4R7N2B5K9X3M6P1T0AA-seq.md"), Some("01JC8ZQ4R7N2B5K9X3M6P1T0AA"));
    assert_eq!(NoteFile::id_from_file_name("my-note.md"), None);
}

#[test]
fn paper_note_frontmatter_round_trips() {
    let note = NoteFile {
        meta: NoteMeta {
            id: new_id(),
            title: "Abernathy et al. 2020".into(),
            kind: NoteKind::Paper,
            paper: Some("abernathy2020selecting".into()),
            page: None,
            highlight: None,
            pinned: false,
            tags: Vec::new(),
            created: utc("2026-11-05T08:00:00Z"),
            updated: utc("2026-11-05T08:00:00Z"),
            links: Vec::new(),
            headline: Some("RAG — what I take from it".into()),
            relevance: library::Relevance::Core,
            questions: vec![
                library::Question { text: "Does Lattice-Token help?".into(), done: false },
                library::Question { text: "Compare with Tessera".into(), done: true },
            ],
            extra: toml::Table::new(),
        },
        body: "Combines a retriever with a generator.\n".into(),
    };
    let text = note.to_text();
    assert_eq!(NoteFile::parse(&text).unwrap(), note);
    let pn = PaperNote::from_note(&note);
    assert_eq!(pn.headline.as_deref(), Some("RAG — what I take from it"));
    assert_eq!(pn.relevance, library::Relevance::Core);
    assert_eq!(pn.questions.len(), 2);
    assert_eq!(pn.summary.as_deref(), Some("Combines a retriever with a generator.\n"));
    assert_eq!(PaperNote::rel_path("abernathy2020selecting"), "notes/papers/abernathy2020selecting.md");
    assert!(!pn.is_empty());
    assert!(PaperNote::default().is_empty());
}
