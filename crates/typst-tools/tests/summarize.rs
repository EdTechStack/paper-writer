//! Version title rules (Issue 4 §1.2) as one snapshot table, plus stats texts.

use std::collections::HashMap;

use typst_tools::summarize::{FileChange, MAX_TITLE, Stats, chapter_numbers, file_stats, summarize, word_delta};

const MAIN: &str = "#import \"template.typ\": thesis, config\n#show: thesis.with(..config)\n\n\
#include \"chapters/01-introduction.typ\"\n#include \"chapters/02-background.typ\"\n\
#include \"chapters/03-retrieval.typ\"\n#include \"chapters/04-evaluation.typ\"\n";

const CH3: &str = "= Retrieval Strategies <ch:retrieval>\n\n\
Large language models store knowledge implicitly @abernathy2020selecting.\n\n\
== Sequence- vs. token-level retrieval\n\n\
While Lattice-Sequence commits to one passage for the whole output @abernathy2020selecting.\n\n\
== Critique and filtering\n\n\
Retrieving is only half of the problem.\n";

const TABLE: &str =
    "#figure(\n  table(columns: 2, [a], [b]),\n  caption: [Retrieval granularity by model.],\n) <tab:granularity>\n\n";

const TEMPLATE: &str = "#let config = (\n  title: \"When to Retrieve\",\n  front-matter: (\n    toc: true,\n    list-of-tables: false,\n  ),\n  parts-before: (\"abstract\", \"toc\"),\n  parts-after: (\"bibliography\",),\n)\n";

fn ch(path: &'static str, base: Option<&'static str>, target: Option<&'static str>) -> FileChange<'static> {
    FileChange { path, base, target }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[test]
fn title_rules_table() {
    let chapters = chapter_numbers(MAIN, "");
    let with_table = leak(CH3.replace(
        "While Lattice-Sequence",
        &format!("{TABLE}Tessera retrieves on demand, segment by segment. While Lattice-Sequence"),
    ));
    let revised = leak(CH3.replace(
        "While Lattice-Sequence commits to one passage for the whole output",
        "Retrieval-augmented models differ in the granularity at which they consult the retriever, and Lattice-Sequence commits to one passage for the whole generated output",
    ));
    let cited = leak(
        CH3.replace("half of the problem.", "half of the problem @corrigan2024segmentlevel @everhart2023lookahead."),
    );
    let long_section = leak(CH3.replace(
        "== Critique and filtering\n\nRetrieving is only half of the problem.",
        "== A very long section title about critique, filtering and reflection tokens\n\nRetrieving is only half of the problem, and much more text follows here to dominate.",
    ));
    let rows: Vec<(&str, Vec<FileChange>)> = vec![
        ("new table in a section", vec![ch("chapters/03-retrieval.typ", Some(CH3), Some(with_table))]),
        ("edits in one section", vec![ch("chapters/03-retrieval.typ", Some(CH3), Some(revised))]),
        ("long section title", vec![ch("chapters/03-retrieval.typ", Some(CH3), Some(long_section))]),
        (
            "new chapter file",
            vec![ch("chapters/04-evaluation.typ", None, Some("= Evaluation <ch:eval>\n\nWe evaluate on NQ.\n"))],
        ),
        ("citations only", vec![ch("chapters/03-retrieval.typ", Some(CH3), Some(cited))]),
        (
            "front matter only",
            vec![ch(
                "template.typ",
                Some(TEMPLATE),
                Some(leak(TEMPLATE.replace("When to Retrieve", "When to Retrieve: Adaptive"))),
            )],
        ),
        (
            "document parts only",
            vec![ch(
                "template.typ",
                Some(TEMPLATE),
                Some(leak(TEMPLATE.replace("list-of-tables: false", "list-of-tables: true"))),
            )],
        ),
        (
            "fallback two chapters",
            vec![
                ch("chapters/01-introduction.typ", Some("= Intro\n\nOld.\n"), Some("= Intro\n\nNew.\n")),
                ch("chapters/02-background.typ", Some("= Bg\n\nOld.\n"), Some("= Bg\n\nNew.\n")),
            ],
        ),
        ("fallback other file", vec![ch("refs.bib", Some("@a{x}"), Some("@a{y}"))]),
        ("nothing", vec![ch("chapters/03-retrieval.typ", Some(CH3), Some(CH3))]),
    ];
    let mut table = String::new();
    for (name, changes) in rows {
        let s = summarize(&changes, &chapters);
        assert!(s.title.chars().count() <= MAX_TITLE, "{name}: {}", s.title);
        table.push_str(&format!(
            "{name:<24} | {:<48} | +{} −{} | {}\n",
            s.title,
            s.stats.words_added,
            s.stats.words_removed,
            s.stats.blocks_text()
        ));
    }
    insta::assert_snapshot!(table);
}

#[test]
fn word_delta_counts_moved_words() {
    assert_eq!(word_delta("one two three", "one two three"), (0, 0));
    assert_eq!(word_delta("one two three", "one three four"), (1, 1));
    // Code, labels and citations are not prose.
    assert_eq!(word_delta("Text @key.", "Text @key #let x = 1 <lab>."), (0, 0));
}

#[test]
fn file_stats_blocks() {
    let base = "Intro @a.\n";
    let target = "Intro @a @b @c.\n\n#figure(table(columns: 1, [x]), caption: [T]) <tab:t>\n\n$ x = 1 $\n";
    let s = file_stats("ch.typ", Some(base), Some(target));
    assert_eq!((s.tables_added, s.citations_added, s.equations_added), (1, 2, 1));
    assert_eq!(s.blocks_text(), "1 table · 1 equation · 2 citations added");
    let back = file_stats("ch.typ", Some(target), Some(base));
    assert_eq!(back.blocks_text(), "1 table · 1 equation · 2 citations removed");
    assert_eq!(file_stats("refs.bib", Some("a"), Some("b")), Stats::default());
}

#[test]
fn pill_and_compared_texts() {
    let s = Stats { words_added: 412, words_removed: 36, tables_added: 1, citations_added: 2, ..Default::default() };
    assert_eq!(s.blocks_text(), "1 table · 2 citations added");
    // 05B: base = now (v24), target = v23 → the reverse change.
    let back =
        Stats { words_added: 36, words_removed: 412, tables_removed: 1, citations_removed: 2, ..Default::default() };
    assert_eq!(back.compared_text(), "−412 words · −1 table · −2 citations");
    assert_eq!(Stats::default().compared_text(), "No differences in the text");
}

#[test]
fn chapter_numbers_follow_include_order() {
    let c: HashMap<String, u32> = chapter_numbers(MAIN, "");
    assert_eq!(c.get("chapters/03-retrieval.typ"), Some(&3));
    assert_eq!(c.len(), 4);
}
