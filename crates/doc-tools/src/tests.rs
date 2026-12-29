use super::*;

const TYPST: &str = "\
= Intro <ch:intro>
== Method

Hello @smith2020 world, see #cite(<jones2021>).
<fig:one>
#figure(image(\"a.png\"), caption: [A caption])

#include \"chapters/a.typ\"
#include \"chapters/b.typ\"
";

#[test]
fn classifies_paths() {
    assert_eq!(Lang::of_path("chapters/01.typ"), Some(Lang::Typst));
    assert_eq!(Lang::of_path("main.tex"), Some(Lang::Latex));
    assert_eq!(Lang::of_path("settings.sty"), Some(Lang::Latex));
    assert_eq!(Lang::of_path("thesis.cls"), Some(Lang::Latex));
    assert_eq!(Lang::of_path("refs.bib"), None);
    assert!(Lang::is_prose_path("main.typ"));
    assert!(Lang::is_prose_path("main.tex"));
    assert!(!Lang::is_prose_path("settings.sty"));
    assert!(!Lang::is_prose_path("thesis.cls"));
    assert_eq!(Lang::Typst.extension(), "typ");
    assert_eq!(Lang::Latex.extension(), "tex");
}

#[test]
fn typst_headings() {
    let hs = headings(Lang::Typst, TYPST);
    assert_eq!(hs[0].level, 1);
    assert_eq!(hs[0].text, "Intro");
    assert_eq!(hs[0].label.as_deref(), Some("ch:intro"));
    assert_eq!(hs[0].line, 0);
    assert!(!hs[0].starred);
    assert_eq!(hs[1].level, 2);
    assert_eq!(hs[1].text, "Method");
}

#[test]
fn typst_count_words() {
    // Markup prose only: headings count, cites/labels/raw commands do not.
    assert_eq!(count_words(Lang::Typst, TYPST), 7);
}

#[test]
fn typst_citations_and_rename() {
    let cites = scan_citations(Lang::Typst, TYPST);
    let keys: Vec<&str> = cites.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["smith2020", "jones2021"]);
    assert_eq!(cites[0].line, 4);
    assert_eq!(cites.iter().map(|c| c.page_range.clone()).collect::<Vec<_>>(), [None, None]);
    let edits = rename_citations(Lang::Typst, TYPST, "smith2020", "smith2024");
    assert_eq!(edits.len(), 1);
    assert!(apply_edits(TYPST, &edits).contains("@smith2024"));
}

#[test]
fn typst_labels_and_references() {
    let labels = self::labels(Lang::Typst, TYPST);
    assert!(labels.iter().any(|l| l.name == "fig:one"), "{labels:?}");
    let refs = references(Lang::Typst, TYPST);
    let keys: Vec<&str> = refs.iter().map(|r| r.key.as_str()).collect();
    assert!(keys.contains(&"jones2021"), "{keys:?}");
}

#[test]
fn typst_include_edits() {
    let inc = includes(Lang::Typst, TYPST);
    let paths: Vec<&str> = inc.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, ["chapters/a.typ", "chapters/b.typ"]);

    let added = add_include(Lang::Typst, TYPST, "chapters/c.typ", Some("chapters/b.typ"), IncludeKind::Include);
    let text = apply_edits(TYPST, &added);
    let paths: Vec<String> = includes(Lang::Typst, &text).into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["chapters/a.typ", "chapters/b.typ", "chapters/c.typ"]);

    let removed = remove_include(Lang::Typst, TYPST, "chapters/a.typ");
    let text = apply_edits(TYPST, &removed);
    assert_eq!(includes(Lang::Typst, &text).len(), 1);

    let renamed = rename_include(Lang::Typst, TYPST, "chapters/a.typ", "chapters/alpha.typ");
    let text = apply_edits(TYPST, &renamed);
    assert!(text.contains("chapters/alpha.typ"));

    let reordered = reorder_includes(Lang::Typst, TYPST, &["chapters/b.typ", "chapters/a.typ"]);
    let text = apply_edits(TYPST, &reordered);
    let paths: Vec<String> = includes(Lang::Typst, &text).into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["chapters/b.typ", "chapters/a.typ"]);
}

#[test]
fn typst_heading_rename_text_escape_prose() {
    let edits = rename_first_heading(Lang::Typst, TYPST, "Introduction", 1);
    let text = apply_edits(TYPST, &edits);
    assert!(text.starts_with("= Introduction <ch:intro>"), "{text}");

    assert_eq!(plain_text(Lang::Typst, "*Hello* _world_"), "Hello world");
    assert_eq!(escape_text(Lang::Typst, "a*b"), "a\\*b");

    let runs = prose_runs(Lang::Typst, "Hello *brave* world");
    let words: Vec<&str> = runs.iter().map(|r| &"Hello *brave* world"[r.clone()]).collect();
    assert!(words.iter().any(|w| w.contains("Hello")), "{words:?}");
    assert!(words.iter().any(|w| w.contains("brave")), "{words:?}");
}

// LaTeX facade tests stay ignored until the parallel `latex-tools` slice lands;
// the orchestrator un-ignores them at merge.

const LATEX: &str = "\
\\documentclass{article}
\\begin{document}
\\section{Intro}\\label{sec:intro}
See \\ref{fig:x} and \\autocite{smith2020,jones2021}.
\\begin{figure}\\caption{A figure}\\label{fig:x}\\end{figure}
\\input{chapters/a}
\\include{chapters/b}
\\end{document}
";

#[test]
fn top_heading_level_follows_the_document_class() {
    assert_eq!(top_heading_level(Lang::Typst, "= Intro\n"), 1);
    assert_eq!(top_heading_level(Lang::Latex, LATEX), 2);
    assert_eq!(top_heading_level(Lang::Latex, "\\documentclass[11pt,a4paper]{article}\n"), 2);
    assert_eq!(top_heading_level(Lang::Latex, "\\documentclass{scrreprt}\n"), 1);
    assert_eq!(top_heading_level(Lang::Latex, "\\documentclass{scrartcl}\n"), 2);
    assert_eq!(top_heading_level(Lang::Latex, "no class here"), 1);
}

#[test]
fn latex_headings_and_words() {
    let hs = headings(Lang::Latex, LATEX);
    assert_eq!(hs[0].level, 2);
    assert_eq!(hs[0].text, "Intro");
    assert_eq!(hs[0].label.as_deref(), Some("sec:intro"));
    assert!(count_words(Lang::Latex, LATEX) > 0);
}

#[test]
fn latex_citations_labels_references() {
    let cites = scan_citations(Lang::Latex, LATEX);
    let keys: Vec<&str> = cites.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["smith2020", "jones2021"]);
    let labels = self::labels(Lang::Latex, LATEX);
    assert!(labels.iter().any(|l| l.name == "fig:x"));
    let refs = references(Lang::Latex, LATEX);
    assert!(refs.iter().any(|r| r.key == "fig:x"));

    let edits = rename_citations(Lang::Latex, LATEX, "smith2020", "smith2024");
    assert!(apply_edits(LATEX, &edits).contains("smith2024"));
}

#[test]
fn latex_include_edits() {
    let paths: Vec<String> = includes(Lang::Latex, LATEX).into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["chapters/a", "chapters/b"]);
    let added =
        add_include(Lang::Latex, LATEX, "chapters/c", Some("chapters/b"), include_kind(Lang::Latex, LATEX).unwrap());
    let text = apply_edits(LATEX, &added);
    assert!(includes(Lang::Latex, &text).iter().any(|i| i.path == "chapters/c"));
    let removed = remove_include(Lang::Latex, LATEX, "chapters/a");
    assert!(!apply_edits(LATEX, &removed).contains("chapters/a"));
    let renamed = rename_include(Lang::Latex, LATEX, "chapters/a", "chapters/alpha");
    assert!(apply_edits(LATEX, &renamed).contains("chapters/alpha"));
    let reordered = reorder_includes(Lang::Latex, LATEX, &["chapters/b", "chapters/a"]);
    let paths: Vec<String> =
        includes(Lang::Latex, &apply_edits(LATEX, &reordered)).into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["chapters/b", "chapters/a"]);
}

#[test]
fn latex_heading_rename_text_escape_prose() {
    let edits = rename_first_heading(Lang::Latex, LATEX, "Introduction", 1);
    assert!(apply_edits(LATEX, &edits).contains("\\section{Introduction}"));
    assert_eq!(plain_text(Lang::Latex, "Hello \\emph{world}"), "Hello world");
    assert_eq!(escape_text(Lang::Latex, "50% & more"), "50\\% \\& more");
    let runs = prose_runs(Lang::Latex, LATEX);
    assert!(!runs.is_empty());
}

mod placeholders_tests;

#[test]
fn escape_text_keeps_fragments_and_uses_block_rule_for_paragraphs() {
    assert_eq!(escape_text(Lang::Typst, " fragment "), " fragment ");
    assert_eq!(escape_text(Lang::Typst, "- a"), "- a");
    assert_eq!(escape_text(Lang::Typst, "- a\n\n= b"), "\\- a\n\n\\= b");
    assert_eq!(escape_block_text(Lang::Typst, "- a"), "\\- a");
    assert_eq!(escape_block_text(Lang::Latex, "- a"), "- a");
}
