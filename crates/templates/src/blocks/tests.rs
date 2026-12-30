//! Issue 12 §1–§3 tests: checks, plain text, fields, rendering, escaping.

use chrono::{DateTime, Utc};
use doc_tools::Lang;
use typst_syntax::SyntaxKind;

use super::*;

fn now() -> DateTime<Utc> {
    "2026-12-26T10:00:00Z".parse().unwrap()
}

fn block(syntax: BlockSyntax, text: &str, fields: Vec<BlockField>) -> Block {
    Block {
        id: ulid::Ulid::new().to_string(),
        name: "Test block".into(),
        syntax,
        language: "en".into(),
        text: text.into(),
        fields,
        created: now(),
        updated: now(),
    }
}

fn check(lang: Lang, doc: &str, from: usize, to: usize) -> BlockCheck {
    check_bytes(lang, "en", doc, from, to).unwrap()
}

fn check_lang(lang: Lang, language: &str, doc: &str, from: usize, to: usize) -> BlockCheck {
    check_bytes(lang, language, doc, from, to).unwrap()
}

fn select(doc: &str, needle: &str) -> (usize, usize) {
    let at = doc.find(needle).unwrap_or_else(|| panic!("needle {needle:?} not in {doc:?}"));
    (at, at + needle.len())
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn typst_only_plain_nodes(src: &str) -> bool {
    fn walk(node: &typst_syntax::LinkedNode) -> bool {
        match node.kind() {
            SyntaxKind::Markup
            | SyntaxKind::Text
            | SyntaxKind::Space
            | SyntaxKind::Parbreak
            | SyntaxKind::Linebreak
            | SyntaxKind::Escape
            | SyntaxKind::SmartQuote => node.children().all(|c| walk(&c)),
            _ => false,
        }
    }
    let root = typst_syntax::parse(src);
    walk(&typst_syntax::LinkedNode::new(&root))
}

// ── Acceptance round trips ──────────────────────────────────────────────────

#[test]
fn plain_symbols_render_escaped_and_the_same_in_both_engines() {
    let text = "50 % of #1, a_b & $5";
    assert!(is_plain_text(text), "symbols are plain as typed");
    let b = block(BlockSyntax::Plain, text, vec![]);
    let typst = render_block(&b, Lang::Typst, "x ", " y").unwrap();
    let latex = render_block(&b, Lang::Latex, "x ", " y").unwrap();
    assert_eq!(typst.text, "50 % of \\#1, a\\_b & \\$5");
    assert_eq!(latex.text, "50 \\% of \\#1, a\\_b \\& \\$5");
    assert!(typst.parts.iter().all(|p| matches!(p, BlockPart::Text { .. })));
    assert_eq!(collapse(&typst_tools::plain_text(&typst_syntax::parse(&typst.text))), text);
    assert_eq!(collapse(&latex_tools::tex_to_plain(&latex.text).unwrap()), text);
}

#[test]
fn typst_formula_survives_save_and_insert_unchanged() {
    let text = "$E = m c^2$";
    let b = block(BlockSyntax::Typst, text, vec![]);
    let r = render_block(&b, Lang::Typst, "", "").unwrap();
    assert_eq!(r.text, text);
    // The formula is markup for Typst's own syntax.
    let doc = "Before $E = m c^2$ after";
    let (from, to) = select(doc, "$E = m c^2$");
    let c = check(Lang::Typst, doc, from, to);
    assert_eq!(c.syntax, BlockSyntax::Typst);
    assert_eq!(c.text, text);
}

#[test]
fn latex_math_survives_save_and_insert_unchanged() {
    let text = "${x}$";
    let b = block(BlockSyntax::Latex, text, vec![]);
    let r = render_block(&b, Lang::Latex, "", "").unwrap();
    assert_eq!(r.text, text);
    let c = check(Lang::Latex, "Before ${x}$ after", 7, 13);
    assert_eq!(c.syntax, BlockSyntax::Latex);
    assert_eq!(c.text, text);
}

#[test]
fn marker_inside_math_is_never_a_field() {
    for syntax in [BlockSyntax::Typst, BlockSyntax::Latex] {
        let text = "$⟦x⟧$";
        let b = block(syntax, text, vec![]);
        assert!(markers(syntax, text).is_empty());
        let target = if syntax == BlockSyntax::Typst { Lang::Typst } else { Lang::Latex };
        let r = render_block(&b, target, "", "").unwrap();
        assert_eq!(r.parts, vec![BlockPart::Text { text: text.into() }]);
        assert_eq!(r.text, text);
        assert_eq!(fields_in_text(syntax, text), vec![]);
    }
    let doc = "a $⟦x⟧$ b";
    let (from, to) = select(doc, "$⟦x⟧$");
    let check_typst = check(Lang::Typst, doc, from, to);
    assert!(check_typst.fields.is_empty());
    let check_latex = check(Lang::Latex, doc, from, to);
    assert!(check_latex.fields.is_empty());
}

// ── Plain detection, paragraphs and line starts ─────────────────────────────

#[test]
fn plain_text_with_several_paragraphs_and_line_starts() {
    let text = "- not a list\n\n= not a heading\n\n1. not an enum\n\n+ not a bullet\n\n/ not a term\n\nSecond paragraph: “smart quotes”, café — naïve.";
    assert!(is_plain_text(text), "plain text must pass the round-trip check");
    let escaped = typst_tools::escape_markup_blocks(text);
    assert_eq!(
        escaped,
        "\\- not a list\n\n\\= not a heading\n\n1\\. not an enum\n\n\\+ not a bullet\n\n\\/ not a term\n\nSecond paragraph: “smart quotes”, café — naïve."
    );
    assert!(typst_only_plain_nodes(&escaped), "{escaped}");
    assert!(typst_tools::headings(&escaped).is_empty());
    assert_eq!(collapse(&typst_tools::plain_text(&typst_syntax::parse(&escaped))), collapse(text));

    let b = block(BlockSyntax::Plain, text, vec![]);
    let typst = render_block(&b, Lang::Typst, "Keep ", " around").unwrap();
    assert_eq!(typst.text, escaped);
    assert_eq!(typst.placement, BlockPlacement::OwnLines, "several paragraphs get their own lines");
    let latex = render_block(&b, Lang::Latex, "Keep ", " around").unwrap();
    assert_eq!(latex.text, text);
    assert_eq!(collapse(&latex_tools::tex_to_plain(&latex.text).unwrap()), collapse(text));
}

#[test]
fn plain_text_keeps_smart_quotes_dashes_and_accents() {
    for text in [
        "Lena’s “smart” text — with an en dash – and accents: café, naïve, Übung.",
        "Lena's apostrophe is fine.",
        "50 % & #1 _ {x} ~ ^ \\ done.",
    ] {
        assert!(is_plain_text(text), "should be plain: {text}");
    }
    for text in [
        "ASCII \"double\" quotes differ",
        "a -- b becomes an en dash",
        "a --- b becomes an em dash",
        "``quoted'' is a LaTeX ligature",
        "`backtick` starts code in Typst",
    ] {
        assert!(!is_plain_text(text), "should not be plain: {text}");
    }
}

#[test]
fn selection_check_decodes_escaped_plain_text_from_both_engines() {
    let typst = r"Start 50 \% of \#1, a\_b \& \$5 end";
    let (from, to) = select(typst, r"50 \% of \#1, a\_b \& \$5");
    let c = check(Lang::Typst, typst, from, to);
    assert!(c.complete);
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "50 % of #1, a_b & $5");

    let latex = r"Start 50 \% of \#1, a\_b \& \$5 end";
    let (from, to) = select(latex, r"50 \% of \#1, a\_b \& \$5");
    let c = check(Lang::Latex, latex, from, to);
    assert!(c.complete);
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "50 % of #1, a_b & $5");

    // Markup stays in the source language.
    let doc = "Hello *bold* world.";
    let (from, to) = select(doc, "*bold*");
    let c = check(Lang::Typst, doc, from, to);
    assert_eq!(c.syntax, BlockSyntax::Typst);
    assert_eq!(c.text, "*bold*");
    let doc = r"Hello \textbf{bold} world.";
    let (from, to) = select(doc, r"\textbf{bold}");
    let c = check(Lang::Latex, doc, from, to);
    assert_eq!(c.syntax, BlockSyntax::Latex);
    assert_eq!(c.text, r"\textbf{bold}");
}

// ── Completeness ────────────────────────────────────────────────────────────

#[test]
fn half_a_typst_command_bracket_or_environment_is_refused_and_extended() {
    let doc = "Before #emph[hello world] after.";
    let (from, to) = select(doc, "emph[hel");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "#emph[hello world]");
    assert_eq!(&doc[from..to], "emph[hel");
    // The reported range covers the whole command.
    assert_eq!(&doc[range_bytes(doc, c.range)], "#emph[hello world]");

    let doc = "Before #emph[hello world] after.";
    let (from, to) = select(doc, "llo wor");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "text inside the content block is complete on its own");
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "llo wor");

    let doc = "Before $x^2 + y$ after.";
    let (from, to) = select(doc, "x^2 +");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "$x^2 + y$");
}

fn range_bytes(doc: &str, range: BlockRange) -> std::ops::Range<usize> {
    let to_byte = |u16_offset: u32| -> usize {
        let mut units = 0u32;
        for (i, c) in doc.char_indices() {
            if units >= u16_offset {
                return i;
            }
            units += c.len_utf16() as u32;
        }
        doc.len()
    };
    to_byte(range.from)..to_byte(range.to)
}

#[test]
fn half_a_latex_command_bracket_or_environment_is_refused_and_extended() {
    let doc = r"Before \textbf{hello world} after.";
    let (from, to) = select(doc, "hello");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "text inside a text argument is complete on its own");
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "hello");
    let (from, to) = select(doc, "{hello");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete, "crossing the brace edge extends to the whole command");
    assert_eq!(c.text, r"\textbf{hello world}");

    let doc = r"Before \textbf{hello} after.";
    let (from, to) = select(doc, r"extbf{hel");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, r"\textbf{hello}");

    let doc = r"\begin{itemize}\item One\item Two\end{itemize}";
    let (from, to) = select(doc, r"\begin{itemize}\item One");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, doc);
    let (from, to) = select(doc, "Two");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "text inside an environment body is complete on its own");
    assert_eq!(c.text, "Two");

    let doc = "Before $x + y$ after.";
    let (from, to) = select(doc, "x +");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "$x + y$");
}

// ── Fields and rendering ────────────────────────────────────────────────────

#[test]
fn certificate_parts_fields_defaults_and_duplicate_names() {
    let text = "This is to certify that ⟦Name⟧ served as ⟦Designation⟧ from ⟦Service period⟧. ⟦Name⟧ was praised.";
    let b = block(
        BlockSyntax::Plain,
        text,
        vec![
            BlockField { name: "Name".into(), default: None },
            BlockField { name: "Designation".into(), default: Some("Assistant Teacher".into()) },
            BlockField { name: "Service period".into(), default: None },
        ],
    );
    let r = render_block(&b, Lang::Typst, "", "").unwrap();
    let fields: Vec<_> = r
        .parts
        .iter()
        .filter_map(|p| match p {
            BlockPart::Field { name, default, text } => Some((name.as_str(), default.as_deref(), text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        fields,
        vec![
            ("Name", None, "⟦Name⟧"),
            ("Designation", Some("Assistant Teacher"), "Assistant Teacher"),
            ("Service period", None, "⟦Service period⟧"),
            ("Name", None, "⟦Name⟧"),
        ]
    );
    assert_eq!(
        r.text,
        "This is to certify that ⟦Name⟧ served as Assistant Teacher from ⟦Service period⟧. ⟦Name⟧ was praised."
    );
    assert_eq!(
        fields_in_text(BlockSyntax::Plain, text).iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
        ["Name", "Designation", "Service period"]
    );
}

#[test]
fn field_names_are_trimmed_validated_and_limited() {
    assert_eq!(super::field_name("  Service period "), Some("Service period".into()));
    for bad in ["", "   ", "a{b}", "a}b", "a⟦b", "a⟧b", "a\nb", "line\rbreak"] {
        assert_eq!(super::field_name(bad), None, "{bad:?}");
    }
    let long = "x".repeat(FIELD_NAME_MAX + 1);
    assert_eq!(super::field_name(&long), None);
    // Markers with trimmed names are found, invalid ones are not.
    let text = "⟦ Name ⟧ ⟦Bad{name}⟧ ⟦Ok⟧";
    let found = markers(BlockSyntax::Plain, text);
    assert_eq!(found.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Name", "Ok"]);
}

#[test]
fn defaults_are_escaped_in_both_engines() {
    let b = block(
        BlockSyntax::Plain,
        "Value: ⟦A⟧",
        vec![BlockField { name: "A".into(), default: Some("50% & #1".into()) }],
    );
    let typst = render_block(&b, Lang::Typst, "", "").unwrap();
    assert_eq!(typst.text, "Value: 50% & \\#1");
    let latex = render_block(&b, Lang::Latex, "", "").unwrap();
    assert_eq!(latex.text, "Value: 50\\% \\& \\#1");
}

#[test]
fn typst_and_latex_blocks_keep_markup_and_insert_defaults_as_source() {
    let b = block(
        BlockSyntax::Typst,
        "= Heading\n\nSee ⟦Name⟧.",
        vec![BlockField { name: "Name".into(), default: Some("*Lena*".into()) }],
    );
    let r = render_block(&b, Lang::Typst, "", "").unwrap();
    assert_eq!(r.text, "= Heading\n\nSee *Lena*.");
    assert_eq!(r.placement, BlockPlacement::OwnLines);
    assert!(render_block(&b, Lang::Latex, "", "").is_err(), "Typst block only goes into Typst");

    let b = block(
        BlockSyntax::Latex,
        r"\section{Intro} \textbf{⟦Name⟧}",
        vec![BlockField { name: "Name".into(), default: Some(r"100\%".into()) }],
    );
    let r = render_block(&b, Lang::Latex, "", "").unwrap();
    assert_eq!(r.text, r"\section{Intro} \textbf{100\%}");
    assert_eq!(r.placement, BlockPlacement::OwnLines);
}

#[test]
fn placement_is_inline_for_one_paragraph_and_own_lines_for_blocks() {
    let single = block(BlockSyntax::Plain, "One paragraph.", vec![]);
    let inline = render_block(&single, Lang::Typst, "Before ", " after.").unwrap();
    assert_eq!(inline.placement, BlockPlacement::Inline);
    let empty = render_block(&single, Lang::Typst, "", "").unwrap();
    assert_eq!(empty.placement, BlockPlacement::Inline);
    let blank_line = render_block(&single, Lang::Typst, "Para one.\n\n", "\n\nPara two.").unwrap();
    assert_eq!(blank_line.placement, BlockPlacement::OwnLines);

    let multi = block(BlockSyntax::Plain, "One.\n\nTwo.", vec![]);
    let r = render_block(&multi, Lang::Typst, "Before ", " after.").unwrap();
    assert_eq!(r.placement, BlockPlacement::OwnLines);
    assert_eq!(r.text, "One.\n\nTwo.");

    let heading = block(BlockSyntax::Typst, "= Heading", vec![]);
    assert_eq!(render_block(&heading, Lang::Typst, "Before ", " after.").unwrap().placement, BlockPlacement::OwnLines);
    let inline_math = block(BlockSyntax::Typst, "Value $x$ here.", vec![]);
    assert_eq!(
        render_block(&inline_math, Lang::Typst, "Before ", " after.").unwrap().placement,
        BlockPlacement::Inline
    );
    let display_math = block(BlockSyntax::Typst, "$ x = y $", vec![]);
    assert_eq!(render_block(&display_math, Lang::Typst, "", "").unwrap().placement, BlockPlacement::OwnLines);
    let list = block(BlockSyntax::Typst, "- one\n- two", vec![]);
    assert_eq!(render_block(&list, Lang::Typst, "", "").unwrap().placement, BlockPlacement::OwnLines);

    let latex_heading = block(BlockSyntax::Latex, r"\section{Intro}", vec![]);
    assert_eq!(render_block(&latex_heading, Lang::Latex, "", "").unwrap().placement, BlockPlacement::OwnLines);
    let latex_itemize = block(BlockSyntax::Latex, r"\begin{itemize}\item One\end{itemize}", vec![]);
    assert_eq!(render_block(&latex_itemize, Lang::Latex, "", "").unwrap().placement, BlockPlacement::OwnLines);
    let latex_inline = block(BlockSyntax::Latex, r"Value $x$ here.", vec![]);
    assert_eq!(
        render_block(&latex_inline, Lang::Latex, "Before ", " after.").unwrap().placement,
        BlockPlacement::Inline
    );
}

#[test]
fn save_refuses_broken_and_non_plain_text() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("blocks");
    let req = |syntax, text: &str| BlockSaveRequest {
        draft: BlockDraft { name: "Thing".into(), syntax, language: "en".into(), text: text.into(), fields: vec![] },
        id: None,
        on_clash: None,
    };
    for bad in [
        req(BlockSyntax::Typst, "Hello *open"),
        req(BlockSyntax::Typst, "Hello #emph[open"),
        req(BlockSyntax::Latex, r"\textbf{open"),
        req(BlockSyntax::Latex, "$x + y"),
        req(BlockSyntax::Latex, r"\begin{itemize}\item one"),
    ] {
        assert!(save(&dir, bad, now()).is_err(), "must refuse to save a broken block");
    }
    assert!(list(&dir).is_empty());
}

// ── Check: name, fields, needs ──────────────────────────────────────────────

#[test]
fn check_suggests_first_words_fields_and_needs() {
    let doc = r"See @smith2020 and @fig:plot, #cite(<jones2021>). \# \# \#";
    let (from, to) = select(doc, r"See @smith2020 and @fig:plot, #cite(<jones2021>).");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.suggested_name.starts_with("See"), "{:?}", c.suggested_name);
    assert_eq!(c.needs.citations, ["smith2020", "jones2021"]);
    assert_eq!(c.needs.labels, ["fig:plot"]);

    let doc = r#"#image("figures/a.png") #mycommand[x]"#;
    let c = check(Lang::Typst, doc, 0, doc.len());
    assert_eq!(c.needs.images, ["figures/a.png"]);
    assert_eq!(c.needs.commands, ["mycommand"]);
    assert_eq!(c.syntax, BlockSyntax::Typst);

    let doc = r"See \citep{smith2020} and \ref{fig:plot}. \includegraphics[width=1cm]{figures/a.png} \mycommand{x}";
    let c = check(Lang::Latex, doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Latex);
    assert_eq!(c.needs.citations, ["smith2020"]);
    assert_eq!(c.needs.labels, ["fig:plot"]);
    assert_eq!(c.needs.images, ["figures/a.png"]);
    assert_eq!(c.needs.commands, ["mycommand"]);

    let doc = "This is to certify that ⟦Name⟧ served as ⟦Designation⟧.";
    let c = check(Lang::Typst, doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.suggested_name, "This is to certify that");
    assert_eq!(c.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Name", "Designation"]);
}

#[test]
fn check_uses_utf16_ranges_for_non_bmp_text() {
    let doc = "😀 Hello *world*";
    // 😀 is two UTF-16 code units; select "Hello" after it.
    let c = check_bytes(Lang::Typst, "en", doc, 5, 10).unwrap();
    assert!(c.complete);
    assert_eq!(c.text, "Hello");
    assert_eq!((c.range.from, c.range.to), (3, 8));
    let (from, to) = select(doc, "world");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "a word inside bold is complete on its own");
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "world");
    assert_eq!((c.range.from, c.range.to), (10, 15));
}

#[test]
fn straight_quotes_and_shorthands_become_plain_text() {
    let doc = "Lena is a master's student with \"quoted\" words, -- en, --- em, ... dots, ~ space.";
    let c = check(Lang::Typst, doc, 0, doc.len());
    assert!(c.complete);
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "Lena is a master’s student with “quoted” words, – en, — em, … dots, \u{a0} space.");
    assert!(is_plain_text(&c.text));

    let c = check_lang(Lang::Typst, "de", doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "Lena is a master’s student with „quoted“ words, – en, — em, … dots, \u{a0} space.");

    let doc = r"A master's ``quote'' with -- en, --- em, ... dots, \ldots{} and \dots{} and ~ space and `single'.";
    let c = check_lang(Lang::Latex, "en", doc, 0, doc.len());
    assert!(c.complete);
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "A master’s “quote” with – en, — em, … dots, … and … and \u{a0} space and ‘single’.");
    assert!(is_plain_text(&c.text));

    let c = check_lang(Lang::Latex, "de", doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert!(c.text.contains("„quote“"), "{}", c.text);
    assert!(c.text.contains("‚single‘"), "{}", c.text);
    assert!(c.text.contains("A master’s"), "{}", c.text);
}

#[test]
fn saving_plain_normalizes_quotes_and_shorthands_in_the_block_language() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("blocks");
    let save_plain = |name: &str, language: &str, text: &str| {
        let req = BlockSaveRequest {
            draft: BlockDraft {
                name: name.into(),
                syntax: BlockSyntax::Plain,
                language: language.into(),
                text: text.into(),
                fields: vec![BlockField { name: "Who".into(), default: Some("\"Lena\" -- here".into()) }],
            },
            id: None,
            on_clash: None,
        };
        match save(&dir, req, now()).unwrap() {
            BlockSaveOutcome::Saved { block, .. } => block,
            other => panic!("unexpected {other:?}"),
        }
    };
    let en = save_plain("English", "en", "It's \"quoted\" -- with ... and ⟦Who⟧.");
    assert_eq!(en.text, "It’s “quoted” – with … and ⟦Who⟧.");
    assert_eq!(en.fields[0].default.as_deref(), Some("“Lena” – here"));
    let de = save_plain("Deutsch", "de-AT", "Er sagt \"Hallo\" -- und ... fertig.");
    assert_eq!(de.text, "Er sagt „Hallo“ – und … fertig.");
    assert_eq!(de.fields, vec![]);
}

#[test]
fn selections_inside_text_parts_are_complete_on_their_own() {
    // Typst: list item, heading, bold, footnote content.
    let doc = "- First sentence here. Second sentence.\n- Another item.";
    let (from, to) = select(doc, "First sentence here.");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "sentence inside a list item");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "First sentence here."));

    let doc = "= Introduction text\n\nBody.";
    let (from, to) = select(doc, "Introduction text");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "text inside a heading");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Introduction text"));

    let doc = "Some *bold text* here.";
    let (from, to) = select(doc, "bold text");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "text inside bold");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "bold text"));
    let (from, to) = select(doc, "bold text*");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete, "crossing the closing star extends to the whole strong part");
    assert_eq!(c.text, "*bold text*");

    let doc = "See #footnote[Note text here] end.";
    let (from, to) = select(doc, "Note text");
    let c = check(Lang::Typst, doc, from, to);
    assert!(c.complete, "text inside a footnote content block");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Note text"));
    let (from, to) = select(doc, "footnote[Note");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete, "cutting the command name extends to the whole call");
    assert_eq!(c.text, "#footnote[Note text here]");

    let doc = r#"Before #text("hello") after."#;
    let (from, to) = select(doc, "hell");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete, "cutting a code string extends to the call");
    assert_eq!(c.text, r#"#text("hello")"#);

    // LaTeX: footnote, textbf, heading argument and itemize body.
    let doc = r"See \footnote{Note text here} end.";
    let (from, to) = select(doc, "Note text");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "text inside footnote");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Note text"));
    let (from, to) = select(doc, r"\footnote{Note");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete, "cutting the command extends to the whole footnote");
    assert_eq!(c.text, r"\footnote{Note text here}");

    let doc = r"Some \textbf{Name here} rest.";
    let (from, to) = select(doc, "Name here");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "text inside textbf");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Name here"));
    let (from, to) = select(doc, "{Name here}");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete, "including braces extends to the whole command");
    assert_eq!(c.text, r"\textbf{Name here}");

    let doc = r"\section{Intro text}";
    let (from, to) = select(doc, "Intro text");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "text inside a heading argument");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Intro text"));

    let doc = r"\begin{itemize}\item One sentence.\item Two.\end{itemize}";
    let (from, to) = select(doc, "One sentence.");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "sentence inside itemize");
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "One sentence."));
    let (from, to) = select(doc, r"\item One sentence.");
    let c = check(Lang::Latex, doc, from, to);
    assert!(c.complete, "a whole item inside itemize");
    assert_eq!(c.syntax, BlockSyntax::Latex);
    let (from, to) = select(doc, r"\begin{itemize}\item One");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete, "cutting the environment extends to the whole environment");
    assert_eq!(c.text, doc);
}

#[test]
fn cut_math_and_raw_are_still_extended() {
    let doc = "Before $x + y$ after.";
    let (from, to) = select(doc, "x +");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "$x + y$");

    let doc = "Before `raw text` after.";
    let (from, to) = select(doc, "raw");
    let c = check(Lang::Typst, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "`raw text`");

    let doc = "Before $x + y$ after.";
    let (from, to) = select(doc, "x +");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, "$x + y$");

    let doc = r"Before \verb|raw text| after.";
    let (from, to) = select(doc, "raw");
    let c = check(Lang::Latex, doc, from, to);
    assert!(!c.complete);
    assert_eq!(c.text, r"\verb|raw text|");
}

// ── Editing or deleting a block touches no project file ─────────────────────

#[test]
fn git_status_of_a_project_is_unchanged_after_editing_and_deleting_a_block() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("blocks");
    let project = t.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(&project)
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("git should run");
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    git(&["init", "-q"]);
    std::fs::write(project.join("main.typ"), "= Thesis\n\nHello.\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Initial"]);
    let before = git(&["status", "--porcelain"]);

    // Save a block, edit it, then delete it — all in the blocks folder only.
    let req = BlockSaveRequest {
        draft: BlockDraft {
            name: "Author bio".into(),
            syntax: BlockSyntax::Plain,
            language: "en".into(),
            text: "Lena is a student.".into(),
            fields: vec![],
        },
        id: None,
        on_clash: None,
    };
    let (saved_block, _) = match save(&dir, req, now()).unwrap() {
        BlockSaveOutcome::Saved { block, file } => (block, file),
        other => panic!("unexpected {other:?}"),
    };
    let edit = BlockSaveRequest {
        draft: BlockDraft {
            name: "Author bio".into(),
            syntax: BlockSyntax::Plain,
            language: "en".into(),
            text: "Lena is a PhD student.".into(),
            fields: vec![],
        },
        id: Some(saved_block.id.clone()),
        on_clash: None,
    };
    assert!(matches!(save(&dir, edit, now()).unwrap(), BlockSaveOutcome::Saved { .. }));
    assert_eq!(git(&["status", "--porcelain"]), before, "editing a block must not touch the project");

    let removed = take_for_delete(&dir, &saved_block.id).unwrap();
    std::fs::remove_file(dir.join(&removed.file)).unwrap();
    assert_eq!(git(&["status", "--porcelain"]), before, "deleting a block must not touch the project");
}
#[test]
fn markers_utf16_gives_the_rust_field_rule_with_utf16_ranges() {
    // 😀 is two UTF-16 code units. Math, code and raw text never hold fields.
    let text = "😀 Hi ⟦Name⟧ $⟦x⟧$ #code(`⟦y⟧`) ⟦Name⟧ ⟦Service period⟧";
    let got = markers_utf16(BlockSyntax::Plain, text);
    let names: Vec<_> = got.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Name", "x", "y", "Name", "Service period"]);

    let typst = "😀 Hi ⟦Name⟧ $⟦x⟧$ `⟦y⟧` ⟦Name⟧ ⟦Service period⟧";
    let got = markers_utf16(BlockSyntax::Typst, typst);
    let names: Vec<_> = got.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Name", "Name", "Service period"]);
    // Slice by the reported UTF-16 offsets, as the UI does.
    let units: Vec<u16> = typst.encode_utf16().collect();
    let first = &got[0];
    let slice = String::from_utf16(&units[first.from as usize..first.to as usize]).unwrap();
    assert_eq!(slice, "⟦Name⟧");
    assert_eq!(first.from, 6);

    let latex = "Hi ⟦Name⟧ $⟦x⟧$ \\verb|⟦y⟧| ⟦Service period⟧";
    let got = markers_utf16(BlockSyntax::Latex, latex);
    let names: Vec<_> = got.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Name", "Service period"]);
}

// ── Final review round ──────────────────────────────────────────────────────

#[test]
fn empty_field_names_escape_and_read_back_in_both_engines() {
    let names = [
        "employee_id",
        "Discount %",
        "$ amount",
        "a & b",
        "a#b",
        "a~b",
        "a^b",
        "a*b",
        "a@b",
        "a<b",
        "a`b",
        r"a\b",
        "First & last name",
        "Date (DD.MM.YYYY)",
    ];
    for name in names {
        for (syntax, lang) in [(BlockSyntax::Typst, Lang::Typst), (BlockSyntax::Latex, Lang::Latex)] {
            let text = format!("Value: ⟦{}⟧.", doc_tools::escape_marker_name(lang, name));
            let b = block(syntax, &text, vec![]);
            // `markers()` reads the escaped name back as the plain field name.
            assert_eq!(
                markers(syntax, &text).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
                [name],
                "{syntax:?} {text}"
            );
            // Raw names from the save sheet are found too.
            assert_eq!(
                markers(syntax, &format!("Value: ⟦{name}⟧.")).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
                [name],
                "{syntax:?} raw {name}"
            );
            let r = render_block(&b, lang, "", "").unwrap();
            let placeholders = doc_tools::placeholders(lang, &r.text);
            assert_eq!(placeholders.len(), 1, "{syntax:?} {name}: {:?}", r.text);
            assert_eq!(placeholders[0].name, name, "{syntax:?} {name}: {:?}", r.text);
            let raw_field = &r.text[placeholders[0].range.clone()];
            assert!(raw_field.starts_with('⟦') && raw_field.ends_with('⟧'), "{syntax:?} {name}: {raw_field:?}");
            assert_eq!(r.parts.iter().filter(|p| matches!(p, BlockPart::Field { .. })).count(), 1, "{syntax:?} {name}");
        }
        // Plain blocks render escaped markers for either target too.
        let b = block(BlockSyntax::Plain, &format!("Value: ⟦{name}⟧."), vec![]);
        for lang in [Lang::Typst, Lang::Latex] {
            let r = render_block(&b, lang, "", "").unwrap();
            let plain = doc_tools::placeholders(lang, &r.text);
            assert_eq!(plain.len(), 1, "plain {name} {lang:?}: {:?}", r.text);
            assert_eq!(plain[0].name, name, "plain {name} {lang:?}: {:?}", r.text);
        }
    }
}

#[test]
fn blocks_saved_with_special_marker_names_keep_plain_names_and_defaults() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("blocks");
    let save_one = |name: &str, syntax: BlockSyntax, text: &str, fields: Vec<BlockField>| {
        let req = BlockSaveRequest {
            draft: BlockDraft { name: name.into(), syntax, language: "en".into(), text: text.into(), fields },
            id: None,
            on_clash: None,
        };
        match save(&dir, req, now()).unwrap() {
            BlockSaveOutcome::Saved { block, .. } => block,
            other => panic!("unexpected {other:?}"),
        }
    };
    let fields = vec![
        BlockField { name: "Discount %".into(), default: Some("10".into()) },
        BlockField { name: "$ amount".into(), default: Some("5".into()) },
        BlockField { name: "employee_id".into(), default: Some("E-7".into()) },
    ];
    let typst = save_one(
        "Special typst",
        BlockSyntax::Typst,
        "Use ⟦Discount %⟧, ⟦$ amount⟧ and ⟦employee_id⟧.",
        fields.clone(),
    );
    assert_eq!(
        markers(BlockSyntax::Typst, &typst.text).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["Discount %", "$ amount", "employee_id"]
    );
    assert_eq!(
        typst.fields.iter().map(|f| (f.name.as_str(), f.default.as_deref())).collect::<Vec<_>>(),
        [("Discount %", Some("10")), ("$ amount", Some("5")), ("employee_id", Some("E-7"))]
    );
    assert!(typst.text.contains(r"⟦\$ amount⟧"), "{}", typst.text);
    let rendered = render_block(&typst, Lang::Typst, "", "").unwrap();
    assert_eq!(rendered.text, "Use 10, 5 and E-7.");

    let latex =
        save_one("Special latex", BlockSyntax::Latex, r"Use ⟦Discount %⟧, ⟦$ amount⟧ and ⟦employee_id⟧.", fields);
    assert_eq!(
        markers(BlockSyntax::Latex, &latex.text).iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["Discount %", "$ amount", "employee_id"]
    );
    assert!(latex.text.contains(r"⟦Discount \%⟧"), "{}", latex.text);
    assert!(latex.text.contains(r"⟦employee\_id⟧"), "{}", latex.text);
    assert_eq!(
        latex.fields.iter().map(|f| (f.name.as_str(), f.default.as_deref())).collect::<Vec<_>>(),
        [("Discount %", Some("10")), ("$ amount", Some("5")), ("employee_id", Some("E-7"))]
    );
    let rendered = render_block(&latex, Lang::Latex, "", "").unwrap();
    assert_eq!(rendered.text, "Use 10, 5 and E-7.");

    // Raw values are saved only for markup blocks when their defaults are source.
    let plain = save_one(
        "Special plain",
        BlockSyntax::Plain,
        "Employee's role: ⟦Employee's role⟧, value ⟦$ amount⟧.",
        vec![
            BlockField { name: "Employee's role".into(), default: Some("Lead".into()) },
            BlockField { name: "$ amount".into(), default: Some("5 %".into()) },
        ],
    );
    assert_eq!(plain.text, "Employee’s role: ⟦Employee’s role⟧, value ⟦$ amount⟧.");
    assert_eq!(
        plain.fields.iter().map(|f| (f.name.as_str(), f.default.as_deref())).collect::<Vec<_>>(),
        [("Employee’s role", Some("Lead")), ("$ amount", Some("5 %"))]
    );
    let rendered = render_block(&plain, Lang::Typst, "", "").unwrap();
    assert_eq!(rendered.text, "Employee’s role: Lead, value 5 %.");
    let placeholders = doc_tools::placeholders(Lang::Typst, &render_block(&plain, Lang::Typst, "", "").unwrap().text);
    assert!(placeholders.is_empty());
}

#[test]
fn markup_defaults_are_source_and_invalid_markup_defaults_are_refused() {
    // Valid markup defaults are inserted as source, not escaped as plain text.
    let typst = block(
        BlockSyntax::Typst,
        "Greeting: ⟦Who⟧!",
        vec![BlockField { name: "Who".into(), default: Some("*Lena*".into()) }],
    );
    assert_eq!(render_block(&typst, Lang::Typst, "", "").unwrap().text, "Greeting: *Lena*!");
    let latex = block(
        BlockSyntax::Latex,
        r"To ⟦Who⟧.",
        vec![BlockField { name: "Who".into(), default: Some(r#"M\"uller \& Co."#.into()) }],
    );
    assert_eq!(render_block(&latex, Lang::Latex, "", "").unwrap().text, r#"To M\"uller \& Co.."#);
    // Plain defaults keep being escaped as plain text.
    let plain = block(
        BlockSyntax::Plain,
        "To ⟦Who⟧.",
        vec![BlockField { name: "Who".into(), default: Some(r#"M\"uller \& Co."#.into()) }],
    );
    assert_eq!(render_block(&plain, Lang::Typst, "", "").unwrap().text, r#"To M\\"uller \\& Co.."#);
    assert_eq!(
        render_block(&plain, Lang::Latex, "", "").unwrap().text,
        r#"To M\textbackslash{}"uller \textbackslash{}\& Co.."#
    );

    // Broken source defaults are refused on save with a clear message.
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("blocks");
    let save_bad = |syntax: BlockSyntax, default: &str| {
        save(
            &dir,
            BlockSaveRequest {
                draft: BlockDraft {
                    name: "Bad default".into(),
                    syntax,
                    language: "en".into(),
                    text: "Hi ⟦Who⟧.".into(),
                    fields: vec![BlockField { name: "Who".into(), default: Some(default.into()) }],
                },
                id: None,
                on_clash: None,
            },
            now(),
        )
        .unwrap_err()
    };
    let err = save_bad(BlockSyntax::Typst, "*open");
    assert!(err.message.contains("starting text") && err.message.contains("Who"), "{err:?}");
    assert!(err.message.contains("Typst"), "{err:?}");
    let err = save_bad(BlockSyntax::Latex, r"\textbf{open");
    assert!(err.message.contains("starting text") && err.message.contains("LaTeX"), "{err:?}");
    assert!(list(&dir).is_empty(), "broken starts are never saved");
}

#[test]
fn german_latex_babel_quotes_decode_or_stay_latex() {
    let doc = r#"Er sagte "`Hallo"' und "a "o "u "A "O "U "s."#;
    let c = check_lang(Lang::Latex, "de", doc, 0, doc.len());
    assert!(c.complete);
    assert_eq!(c.syntax, BlockSyntax::Plain);
    assert_eq!(c.text, "Er sagte „Hallo“ und ä ö ü Ä Ö Ü ß.");
    for bad in [r#""=x"#, r#""-x"#, r#""~x"#, r#""|x"#, r#""/x"#, r#""qx"#] {
        let doc = format!("Er sagte {bad}.");
        let c = check_lang(Lang::Latex, "de", &doc, 0, doc.len());
        assert_eq!(c.syntax, BlockSyntax::Latex, "{bad}");
    }
    // Projects in English and German load the German shorthands too.
    let doc = r#"Er sagte "`Hallo"' laut."#;
    assert_eq!(check_lang(Lang::Latex, "en+de", doc, 0, doc.len()).text, "Er sagte „Hallo“ laut.");
    // English LaTeX keeps straight-quote direction; German backtick ligatures still work.
    let doc = r#"He said "hi"."#;
    let c = check_lang(Lang::Latex, "en", doc, 0, doc.len());
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "He said “hi”."));
    let doc = r#"Er sagte ``Hallo''."#;
    let c = check_lang(Lang::Latex, "de", doc, 0, doc.len());
    assert_eq!((c.syntax, c.text.as_str()), (BlockSyntax::Plain, "Er sagte „Hallo“."));
}

#[test]
fn latex_needs_looks_inside_command_arguments() {
    let doc =
        r"\textbf{Use \mycmd{x}} \footnote{See \othercmd{y}} \caption{\includegraphics{figures/a.png} \capcmd[z]}";
    let c = check(Lang::Latex, doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Latex);
    assert_eq!(c.needs.commands, ["mycmd", "othercmd", "capcmd"]);
    assert_eq!(c.needs.images, ["figures/a.png"]);
}

#[test]
fn typst_needs_records_identifiers_and_field_access_roots() {
    let doc = "#company and #my.note[Hi] and #settings.theme and #calc.round(1.2) and #text[ok] and #helper() and #local\n#let helper = x => x\n#let local = 1";
    let c = check(Lang::Typst, doc, 0, doc.len());
    assert_eq!(c.syntax, BlockSyntax::Typst);
    assert_eq!(c.needs.commands, ["company", "my", "settings"], "{:?}", c.needs);
    let doc = "#import \"@preview/cetz:0.3.0\": canvas as board\n#for row in rows [#text(red)[#row] #board()]";
    let c = check(Lang::Typst, doc, 0, doc.len());
    assert_eq!(c.needs.commands, ["rows"], "own loop variable, import and colours are no needs");
}

#[test]
fn line_comment_ending_uses_own_lines() {
    let typst = block(BlockSyntax::Typst, "Hello // note", vec![]);
    assert_eq!(render_block(&typst, Lang::Typst, "Before ", " after.").unwrap().placement, BlockPlacement::OwnLines);
    let typst_block = block(BlockSyntax::Typst, "Hello /* block */", vec![]);
    assert_eq!(
        render_block(&typst_block, Lang::Typst, "Before ", " after.").unwrap().placement,
        BlockPlacement::Inline
    );
    let latex = block(BlockSyntax::Latex, r"Hello % note", vec![]);
    assert_eq!(render_block(&latex, Lang::Latex, "Before ", " after.").unwrap().placement, BlockPlacement::OwnLines);
    let latex_escaped = block(BlockSyntax::Latex, r"Hello \% note", vec![]);
    assert_eq!(
        render_block(&latex_escaped, Lang::Latex, "Before ", " after.").unwrap().placement,
        BlockPlacement::Inline
    );
    // Plain text with a percent sign is escaped on render, never a comment.
    let plain = block(BlockSyntax::Plain, "100% // note", vec![]);
    assert_eq!(render_block(&plain, Lang::Typst, "Before ", " after.").unwrap().placement, BlockPlacement::Inline);
}
