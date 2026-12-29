use proptest::prelude::*;

use super::*;

fn cat(text: &str, tokens: &[Token]) -> String {
    tokens.iter().map(|t| &text[t.range.clone()]).collect()
}

#[test]
fn tokenizer_is_lossless_on_examples() {
    for text in [
        "",
        "Hello world",
        "\\section{Intro}\\label{sec:intro}\n",
        "$x + \\frac{a}{b}$ and \\[y\\]",
        "\\begin{verbatim}\n\\section{no}\n\\end{verbatim}",
        "\\verb|a\\b{c}| after",
        "% comment with \\section{x}\nnext",
        "\\begin{verbatim}unterminated",
        "unbalanced { group [ and $ math",
        "M\\\"uller stra\\ss e \\'e",
    ] {
        let tokens = tokenize(text);
        assert_eq!(cat(text, &tokens), text, "text {text:?}");
        let mut end = 0;
        for token in &tokens {
            assert_eq!(token.range.start, end, "gap or overlap in {text:?}");
            assert!(text.is_char_boundary(token.range.start));
            assert!(text.is_char_boundary(token.range.end));
            end = token.range.end;
        }
        assert_eq!(end, text.len());
    }
}

proptest! {
    #[test]
    fn tokenizer_is_lossless_for_arbitrary_text(s in "\\PC{0,300}") {
        let tokens = tokenize(&s);
        let joined: String = tokens.iter().map(|t| &s[t.range.clone()]).collect();
        prop_assert_eq!(joined, s.clone());
        let mut end = 0;
        for token in &tokens {
            prop_assert_eq!(token.range.start, end);
            prop_assert!(token.range.start <= token.range.end);
            prop_assert!(token.range.end <= s.len());
            end = token.range.end;
        }
        prop_assert_eq!(end, s.len());
        let _ = parse(&s);
    }
}

#[test]
fn headings_parse_star_optional_and_label() {
    let text = "\\chapter*[Short]{A \\textbf{Bold} Title}\\label{ch:x}\n\\section{Next}\n";
    let hs = headings(text);
    assert_eq!(hs.len(), 2);
    assert_eq!(hs[0].level, 1);
    assert!(hs[0].starred);
    assert_eq!(hs[0].text, "A Bold Title");
    assert_eq!(hs[0].label.as_deref(), Some("ch:x"));
    assert!(text[hs[0].range.clone()].starts_with("\\chapter*"));
    assert_eq!(hs[1].level, 2);
    assert!(!hs[1].starred);
    assert_eq!(hs[1].label, None);
    assert_eq!(hs[1].text, "Next");
}

#[test]
fn citations_cover_natbib_and_biblatex_forms() {
    let text = "\\citep*[see][p.~4]{a, b} \\autocite{c} \\Citet{d} \\citeyearpar{e} \\cites{f}{g}";
    let cites = scan_citations(text);
    let keys: Vec<_> = cites.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["a", "b", "c", "d", "e", "f", "g"]);
    assert_eq!(cites[0].command, "citep*");
    assert_eq!(&text[cites[1].key_range.clone()], "b");
    assert_eq!(cites[0].line, 1);
    let renamed = apply_edits(text, &rename_citations(text, "a", "new"));
    assert!(renamed.contains("{new, b}"));
}

#[test]
fn references_and_labels() {
    let text = "\\label{sec:a}\nSee \\ref{sec:a}, \\eqref{eq:x}, \\cref{fig:1,fig:2} and \\pageref{sec:a}.";
    let refs = references(text);
    let keys: Vec<_> = refs.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["sec:a", "eq:x", "fig:1", "fig:2", "sec:a"]);
    assert_eq!(refs[2].command, "cref");
    assert_eq!(&text[refs[1].range.clone()], "eq:x");
    let labels = labels(text);
    assert_eq!(labels[0].name, "sec:a");
    assert_eq!(&text[labels[0].range.clone()], "\\label{sec:a}");
}

#[test]
fn includes_and_edits_round_trip() {
    let main =
        "\\documentclass{book}\n\\begin{document}\n\\include{chapters/01}\n\\input{chapters/02.tex}\n\\end{document}\n";
    let incs = includes(main);
    assert_eq!(incs.len(), 2);
    assert_eq!(incs[0].kind, IncludeKind::Include);
    assert_eq!(incs[1].kind, IncludeKind::Input);

    let added = apply_edits(main, &add_include(main, "chapters/03", Some("chapters/01")));
    assert_eq!(
        added,
        "\\documentclass{book}\n\\begin{document}\n\\include{chapters/01}\n\\include{chapters/03}\n\\input{chapters/02.tex}\n\\end{document}\n"
    );
    assert_eq!(includes(&added).len(), 3);

    let removed = apply_edits(&added, &remove_include(&added, "chapters/03"));
    assert_eq!(removed, main);

    let renamed = apply_edits(main, &rename_include(main, "chapters/02.tex", "chapters/02b.tex"));
    assert!(renamed.contains("\\input{chapters/02b.tex}"));
    assert_eq!(
        includes(&apply_edits(&renamed, &rename_include(&renamed, "chapters/02b.tex", "chapters/02.tex"))),
        includes(main)
    );

    let reordered = apply_edits(main, &reorder_includes(main, &["chapters/02.tex", "chapters/01"]));
    let paths: Vec<_> = includes(&reordered).into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["chapters/02.tex", "chapters/01"]);
}

#[test]
fn add_include_without_anchor_goes_before_end_document() {
    let main = "\\begin{document}\nText.\n\\end{document}\n";
    let out = apply_edits(main, &add_include(main, "chapters/01", None));
    assert_eq!(out, "\\begin{document}\nText.\n\\include{chapters/01}\n\\end{document}\n");
}

#[test]
fn add_include_follows_the_anchors_command() {
    let main = "\\begin{document}\n\\input{chapters/01.tex}\n\\end{document}\n";
    let out = apply_edits(main, &add_include(main, "chapters/02", Some("chapters/01.tex")));
    assert_eq!(out, "\\begin{document}\n\\input{chapters/01.tex}\n\\input{chapters/02}\n\\end{document}\n");
    assert_eq!(include_kind(&out), Some(IncludeKind::Input));

    // Explicit style wins (e.g. the template's `[latex] include` before any chapter).
    let empty = "\\begin{document}\n\\end{document}\n";
    let out = apply_edits(empty, &add_include_as(empty, "chapters/01", None, IncludeKind::Input));
    assert_eq!(out, "\\begin{document}\n\\input{chapters/01}\n\\end{document}\n");
}

#[test]
fn rename_first_heading_keeps_label() {
    let text = "\\chapter{Old}\\label{ch:x}\n";
    let out = apply_edits(text, &rename_first_heading(text, "New & Safe"));
    assert_eq!(out, "\\chapter{New \\& Safe}\\label{ch:x}\n");
}

#[test]
fn word_count_skips_non_prose() {
    assert_eq!(count_words("Hello world"), 2);
    assert_eq!(count_words("\\documentclass{article}\\begin{document}Hello $x+y$ world.\\end{document}"), 2);
    assert_eq!(count_words("\\begin{document}\\label{x} See \\cite{k} and \\ref{y}.\\end{document}"), 2);
    assert_eq!(
        count_words("\\begin{document}\\begin{tabular}{ll}a & b\\\\ c & d\\end{tabular} Text.\\end{document}"),
        1
    );
    assert_eq!(count_words("\\begin{document}\\begin{verbatim}not words\\end{verbatim}Words.\\end{document}"), 1);
    assert_eq!(count_words("\\begin{document}Titel\\end{document}"), 1);
    assert_eq!(count_words("\\begin{document}Stra\\ss e \\ldots\\end{document}"), 2);
}

#[test]
fn plain_text_strips_and_decodes() {
    assert_eq!(
        plain_text("A \\textbf{bold} \\emph{take} on $x^2$ \\#1 -- done"),
        "A bold take on x^2 #1 \u{2013} done"
    );
    assert_eq!(plain_text("M\\\"uller and stra\\ss e"), "Müller and straße");
    assert_eq!(plain_text("\\'e \\`a \\^o \\c{c}"), "é à ô ç");
    assert_eq!(plain_text("\\LaTeX{} is \\TeX"), "LaTeX is TeX");
    assert_eq!(plain_text("A  lot\n of\tspace"), "A lot of space");
}

#[test]
fn escape_specials() {
    assert_eq!(
        escape_text("a&b%c$d#e_f{g}h~i^j\\k"),
        "a\\&b\\%c\\$d\\#e\\_f\\{g\\}h\\textasciitilde{}i\\textasciicircum{}j\\textbackslash{}k"
    );
}

#[test]
fn magic_comments_and_main_files() {
    let text = "% !TEX root = main.tex\n% !TeX program = lualatex\n\\documentclass{book}\n\\begin{document}\n";
    let magic = magic_comments(text);
    assert_eq!(magic.root.as_deref(), Some("main.tex"));
    assert_eq!(magic.program.as_deref(), Some("lualatex"));
    assert!(is_main_file(text));
    assert!(!is_main_file("\\section{x}"));
    let files = [("main.tex", text), ("chapter.tex", "\\section{x}\n")];
    assert_eq!(main_file_candidates(&files), ["main.tex"]);
}

#[test]
fn packages_and_defined_commands() {
    let text = "\\usepackage[utf8]{inputenc}\n\\RequirePackage{amsmath, amssymb}\n\\newcommand{\\vect}[1]{\\mathbf{#1}}\n\\DeclareMathOperator{\\argmax}{arg\\,max}\n\\def\\twmode{final}\n";
    assert_eq!(packages(text), ["inputenc", "amsmath", "amssymb"]);
    let defs = defined_commands(text);
    let names: Vec<_> = defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["vect", "argmax", "twmode"]);
}

#[test]
fn prose_runs_keep_accents_but_skip_math_and_args() {
    let text = "\\begin{document}Hello M\\\"uller, see \\cite{k} and $x+y$. \\emph{Good}.\\end{document}";
    let runs = prose_runs(text);
    let joined: Vec<&str> = runs.iter().map(|r| &text[r.clone()]).collect();
    assert!(joined.iter().any(|r| r.contains("M\\\"uller")));
    assert!(joined.iter().any(|r| r.contains("Good")));
    assert!(!joined.iter().any(|r| r.contains("cite")));
    assert!(!joined.iter().any(|r| r.contains("x+y")));
}

#[test]
fn ide_completes_commands_labels_cites_files_packages_and_environments() {
    let index = ide::ProjectIndex {
        files: vec![("main.tex".into(), "\\label{sec:intro}\\newcommand{\\vect}{x}\\input{chapters/01}".into())],
        cite_keys: vec![("abernathy2020selecting".into(), "Abernathy 2020 · RAG".into())],
        packages: vec!["amsmath".into(), "siunitx".into()],
        assets: vec!["figures/plot.png".into()],
    };
    let text = "\\sec";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("commands");
    assert!(c.items.iter().any(|i| i.label == "\\section"));
    assert_eq!(c.from, 0);

    let text = "See \\ref{sec:";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("labels");
    assert_eq!(c.items[0].apply, "sec:intro");
    assert_eq!(c.from, text.len() - "sec:".len());

    let text = "\\autocite{aber";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("cites");
    assert_eq!(c.items[0].apply, "abernathy2020selecting");

    let text = "\\input{ma";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("files");
    assert!(c.items.iter().any(|i| i.apply.ends_with("main.tex")));

    let text = "\\usepackage{siu";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("packages");
    assert_eq!(c.items[0].apply, "siunitx");

    let text = "\\begin{equ";
    let c = ide::complete(&index, "main.tex", text, text.len()).expect("environments");
    assert!(c.items.iter().any(|i| i.label == "equation"));
}

#[test]
fn ide_tooltip_and_definition() {
    let chapter = "\\chapter{Intro}\\label{ch:intro}\n";
    let index = ide::ProjectIndex {
        files: vec![
            ("main.tex".into(), "\\input{chapters/intro}\n".into()),
            ("chapters/intro.tex".into(), chapter.into()),
        ],
        cite_keys: vec![("abernathy2020selecting".into(), "Abernathy 2020 · RAG".into())],
        packages: vec![],
        assets: vec![],
    };
    let text = "\\chapter{Here}\\ref{ch:intro}";
    let offset = text.find("ch:intro").unwrap();
    let hover = ide::tooltip(&index, "main.tex", text, offset).unwrap();
    assert!(hover.contains("Intro"));
    let loc = ide::definition(&index, "main.tex", text, offset).unwrap();
    assert_eq!(loc.path, "chapters/intro.tex");
    assert_eq!(&chapter[loc.range.clone()], "\\label{ch:intro}");

    let include = "\\input{chapters/intro}";
    let loc = ide::definition(&index, "main.tex", include, 8).unwrap();
    assert_eq!(loc.path, "chapters/intro.tex");

    let macro_text = "\\vect{x}";
    let index = ide::ProjectIndex {
        files: vec![("defs.tex".into(), "\\newcommand{\\vect}[1]{\\mathbf{#1}}".into())],
        ..Default::default()
    };
    let loc = ide::definition(&index, "main.tex", macro_text, 2).unwrap();
    assert_eq!(loc.path, "defs.tex");
}

#[test]
fn ide_prose_detection() {
    assert!(ide::is_prose_at("Hello @", 6));
    assert!(!ide::is_prose_at("Hello % @", 8));
    assert!(!ide::is_prose_at("$x @ y$", 4));
    assert!(!ide::is_prose_at("\\alpha@", 7));
    assert!(!ide::is_prose_at("\\begin{verbatim}@\\end{verbatim}", 18));
    assert!(!ide::is_prose_at("\\makeatletter @ \\makeatother", 16));
}

#[test]
fn broken_input_never_panics() {
    let text = include_str!("../../../fixtures/latex-tools/broken.tex");
    let _ = headings(text);
    let _ = count_words(text);
    let _ = scan_citations(text);
    let _ = labels(text);
    let _ = references(text);
    let _ = includes(text);
    let _ = prose_runs(text);
    let _ = plain_text(text);
    let _ = packages(text);
    let _ = defined_commands(text);
    let _ = tokenize(text);
    let _ = parse(text);
}

#[test]
fn scan_citations_returns_postnote_page_range() {
    let src = "See \\autocite[see][p. 4]{khan2018,jones} and \\citep[pp. 4--5]{other} but \\cite{plain}.";
    let cites = scan_citations(src);
    let got: Vec<(&str, Option<&str>)> =
        cites.iter().map(|c| (c.key.as_str(), c.page_range.as_ref().map(|r| &src[r.clone()]))).collect();
    assert_eq!(
        got,
        vec![("khan2018", Some("p. 4")), ("jones", Some("p. 4")), ("other", Some("pp. 4--5")), ("plain", None),]
    );
}
