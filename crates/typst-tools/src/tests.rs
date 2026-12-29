use super::*;
use proptest::prelude::*;

const MAIN: &str = include_str!("../../../fixtures/demo/projects/masters-thesis/main.typ");
const CH3: &str = include_str!("../../../fixtures/demo/projects/masters-thesis/chapters/03-retrieval.typ");

fn paths(main: &str) -> Vec<String> {
    includes(main).into_iter().map(|i| i.path).collect()
}

#[test]
fn headings_of_demo_chapter() {
    let hs = headings(CH3);
    let first = &hs[0];
    assert_eq!(first.level, 1);
    assert_eq!(first.text, "Retrieval Strategies");
    assert_eq!(first.label.as_deref(), Some("ch:retrieval"));
    assert_eq!(&CH3[first.body_range.clone()], "Retrieval Strategies");
    assert_eq!(first.line, 2);
    assert!(CH3[first.range.clone()].starts_with("= Retrieval"));
    let l2: Vec<_> = hs.iter().filter(|h| h.level == 2).map(|h| h.text.as_str()).collect();
    assert!(l2.contains(&"Sequence- vs. token-level retrieval"), "{l2:?}");
}

#[test]
fn heading_text_strips_markup() {
    let t = "= A *bold* _take_ on `raw` and $x^2$ \\#1 -- done <lbl>\n\n== Second\n";
    let hs = headings(t);
    assert_eq!(hs.len(), 2);
    assert_eq!(hs[0].text, "A bold take on raw and x^2 #1 \u{2013} done");
    assert_eq!(hs[0].label.as_deref(), Some("lbl"));
    assert_eq!(&t[hs[0].body_range.clone()], "A *bold* _take_ on `raw` and $x^2$ \\#1 -- done");
    assert_eq!(hs[1].level, 2);
    assert_eq!(hs[1].label, None);
    assert_eq!(hs[1].line, 2);
}

#[test]
fn label_on_next_line_is_not_the_headings() {
    let hs = headings("= Title\n<not-mine>\n");
    assert_eq!(hs[0].label, None);
}

#[test]
fn headings_inside_content_blocks() {
    let hs = headings("#block[\n= Inner\n]\n");
    assert_eq!(hs.len(), 1);
    assert_eq!(hs[0].text, "Inner");
}

#[test]
fn word_count_skips_non_prose() {
    assert_eq!(count_words("Hello world"), 2);
    assert_eq!(count_words("Hello $a + b$ world // comment\n/* block */ end"), 3);
    assert_eq!(count_words("See @abernathy2020selecting and <lbl> `raw code` #let x = 1"), 2);
    assert_eq!(count_words("Visit https://typst.app now"), 2);
    assert_eq!(count_words("It's *bold* and _emph_ text."), 5);
    assert_eq!(count_words("= Heading here\n- item one\n+ item two"), 6);
    // Content blocks in code are prose (captions); strings are not.
    assert_eq!(count_words("#figure(image(\"a.png\"), caption: [Two words])"), 2);
    assert_eq!(count_words("well -- known"), 2);
    assert_eq!(count_words(""), 0);
    assert!(count_words(CH3) > 50);
}

#[test]
fn references_and_cites() {
    let t = "See @abernathy2020selecting[p. 3] and #cite(<bellweather2020hidden>) or @fig:x.\n$@notref$";
    let refs = references(t);
    let keys: Vec<_> = refs.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["abernathy2020selecting", "bellweather2020hidden", "fig:x"]);
    assert_eq!(&t[refs[0].range.clone()], "@abernathy2020selecting");
    assert_eq!(&t[refs[1].range.clone()], "<bellweather2020hidden>");
    assert_eq!(&t[refs[2].range.clone()], "@fig:x");
}

#[test]
fn label_definitions_only() {
    let t = "= Intro <ch:intro>\n#figure([x]) <fig:a>\n#cite(<not-a-def>)\n";
    let ls = labels(t);
    let names: Vec<_> = ls.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["ch:intro", "fig:a"]);
    assert_eq!(&t[ls[0].range.clone()], "<ch:intro>");
}

#[test]
fn includes_of_demo_main() {
    let incs = includes(MAIN);
    assert_eq!(incs.len(), 6);
    assert_eq!(incs[2].path, "chapters/03-retrieval.typ");
    assert_eq!(&MAIN[incs[2].range.clone()], "#include \"chapters/03-retrieval.typ\"\n");
}

#[test]
fn add_include_variants() {
    let main = "#include \"a.typ\"\n#include \"b.typ\"\n\n#bibliography(\"refs.bib\")\n";
    let out = apply_edits(main, &add_include(main, "c.typ", Some("a.typ")));
    assert_eq!(out, "#include \"a.typ\"\n#include \"c.typ\"\n#include \"b.typ\"\n\n#bibliography(\"refs.bib\")\n");
    let out = apply_edits(main, &add_include(main, "c.typ", None));
    assert_eq!(paths(&out), ["a.typ", "b.typ", "c.typ"]);
    let out = apply_edits(main, &add_include(main, "c.typ", Some("missing.typ")));
    assert_eq!(paths(&out), ["a.typ", "b.typ", "c.typ"]);

    // No includes: before the bibliography.
    let main = "#show: x\n\n#bibliography(\"refs.bib\")\n";
    let out = apply_edits(main, &add_include(main, "chapters/01.typ", None));
    assert_eq!(out, "#show: x\n\n#include \"chapters/01.typ\"\n\n#bibliography(\"refs.bib\")\n");

    // Nothing at all: append; last include without newline.
    assert_eq!(apply_edits("", &add_include("", "a.typ", None)), "#include \"a.typ\"\n");
    let main = "#include \"a.typ\"";
    assert_eq!(apply_edits(main, &add_include(main, "b.typ", None)), "#include \"a.typ\"\n#include \"b.typ\"");

    // Indentation and escaping.
    let main = "#[\n  #include \"a.typ\"\n]\n";
    let out = apply_edits(main, &add_include(main, "we\"ird.typ", None));
    assert_eq!(out, "#[\n  #include \"a.typ\"\n  #include \"we\\\"ird.typ\"\n]\n");
    assert_eq!(paths(&out), ["a.typ", "we\"ird.typ"]);
}

#[test]
fn remove_and_rename_include() {
    let out = apply_edits(MAIN, &remove_include(MAIN, "chapters/03-retrieval.typ"));
    assert!(!out.contains("03-retrieval"));
    assert_eq!(paths(&out).len(), 5);
    assert!(out.contains("02-background.typ\"\n#include \"chapters/04"));

    let out = apply_edits(MAIN, &rename_include(MAIN, "chapters/03-retrieval.typ", "chapters/03-methods.typ"));
    assert_eq!(out, MAIN.replace("03-retrieval", "03-methods"));
    assert!(rename_include(MAIN, "nope.typ", "x.typ").is_empty());
}

#[test]
fn reorder_keeps_comments_and_unlisted() {
    let main = "#import \"t.typ\": *\n#include \"a.typ\" // first\n  #include \"b.typ\"\n#include \"c.typ\"\n";
    let out = apply_edits(main, &reorder_includes(main, &["c.typ", "a.typ"]));
    assert_eq!(out, "#import \"t.typ\": *\n#include \"c.typ\"\n  #include \"a.typ\" // first\n#include \"b.typ\"\n");
    assert!(reorder_includes(main, &["a.typ", "b.typ", "c.typ"]).is_empty());
}

#[test]
fn rename_first_heading_keeps_label() {
    let out = apply_edits(CH3, &rename_first_heading(CH3, "Retrieval *Methods* #1", 1));
    assert!(out.contains("= Retrieval \\*Methods\\* \\#1 <ch:retrieval>\n"), "{}", &out[..80]);
    assert_eq!(headings(&out)[0].text, "Retrieval *Methods* #1");
    assert_eq!(headings(&out)[0].label.as_deref(), Some("ch:retrieval"));

    let t = "== Sub\n= <lbl>\n";
    let out = apply_edits(t, &rename_first_heading(t, "New", 1));
    assert_eq!(out, "== Sub\n= New <lbl>\n");
    assert!(rename_first_heading("no headings", "x", 1).is_empty());

    // Blank Typst: top-level headings are sections (`==`), not `=`.
    let sections = "#import \"t\": *\n\n== Second <ch:second>\n\nBody.\n";
    let out = apply_edits(sections, &rename_first_heading(sections, "Renamed Section", 2));
    assert!(out.contains("== Renamed Section <ch:second>\n"), "{out}");
    assert_eq!(headings(&out)[0].level, 2);
    assert!(rename_first_heading(sections, "Renamed Section", 1).is_empty());
}

// ── Property tests: apply → reparse → expected ──────────────────────────────

fn arb_path() -> impl Strategy<Value = String> {
    "[a-z]{1,6}(/[a-z0-9-]{1,8})?\\.typ"
}

fn arb_filler() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        Just("\n".to_string()),
        Just("// comment\n".to_string()),
        Just("Some prose.\n".to_string()),
        Just("#set page(numbering: \"1\")\n".to_string()),
    ]
}

fn arb_main() -> impl Strategy<Value = (String, Vec<String>)> {
    (proptest::collection::hash_set(arb_path(), 0..7), proptest::collection::vec(arb_filler(), 8), any::<bool>())
        .prop_map(|(set, fill, bib)| {
            let ps: Vec<String> = set.into_iter().collect();
            let mut s = String::from("#import \"template.typ\": *\n");
            for (i, p) in ps.iter().enumerate() {
                s.push_str(&fill[i % fill.len()]);
                s.push_str(&format!("#include \"{p}\"\n"));
            }
            if bib {
                s.push_str("\n#bibliography(\"refs.bib\")\n");
            }
            (s, ps)
        })
}

proptest! {
    #[test]
    fn prop_reorder((main, ps) in arb_main(), seed in any::<u64>()) {
        let mut order = ps.clone();
        // Deterministic shuffle + drop some to test "unlisted keep order at the end".
        let n = order.len();
        for i in (1..n).rev() {
            let j = (seed.wrapping_mul(i as u64 + 7) % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        let keep = if n == 0 { 0 } else { (seed as usize) % (n + 1) };
        let listed: Vec<&str> = order[..keep].iter().map(String::as_str).collect();
        let mut expected: Vec<String> = listed.iter().map(|s| s.to_string()).collect();
        expected.extend(ps.iter().filter(|p| !listed.contains(&p.as_str())).cloned());

        let edits = reorder_includes(&main, &listed);
        for w in edits.windows(2) { prop_assert!(w[0].range.end <= w[1].range.start); }
        let out = apply_edits(&main, &edits);
        prop_assert_eq!(paths(&out), expected);
        prop_assert_eq!(out.len(), main.len());
    }

    #[test]
    fn prop_add((main, ps) in arb_main(), new in "[a-z]{1,5}/new\\.typ", idx in any::<prop::sample::Index>()) {
        let after = if ps.is_empty() { None } else { Some(ps[idx.index(ps.len())].clone()) };
        let out = apply_edits(&main, &add_include(&main, &new, after.as_deref()));
        let mut expected = ps.clone();
        let pos = after.as_ref().map_or(expected.len(), |a| expected.iter().position(|p| p == a).unwrap() + 1);
        expected.insert(pos, new.clone());
        prop_assert_eq!(paths(&out), expected);
        if main.contains("#bibliography") {
            prop_assert!(out.find(&new).unwrap() < out.find("#bibliography").unwrap());
        }
    }

    #[test]
    fn prop_remove_rename((main, ps) in arb_main(), idx in any::<prop::sample::Index>(), to in "[A-Z]{1,5}\\.typ") {
        prop_assume!(!ps.is_empty());
        let victim = ps[idx.index(ps.len())].clone();
        let out = apply_edits(&main, &remove_include(&main, &victim));
        let expected: Vec<_> = ps.iter().filter(|p| **p != victim).cloned().collect();
        prop_assert_eq!(paths(&out), expected);

        let out = apply_edits(&main, &rename_include(&main, &victim, &to));
        let expected: Vec<_> = ps.iter().map(|p| if *p == victim { to.clone() } else { p.clone() }).collect();
        prop_assert_eq!(paths(&out), expected);
    }

    #[test]
    fn prop_rename_heading(title in "[ -~]{0,40}", label in proptest::option::of("[a-z]{1,8}")) {
        let src = format!("#import \"x\": *\n\n= Old title{}\n\nBody text.\n", label.as_ref().map(|l| format!(" <{l}>")).unwrap_or_default());
        let out = apply_edits(&src, &rename_first_heading(&src, &title, 1));
        let h = &headings(&out)[0];
        let want = title.split_whitespace().collect::<Vec<_>>().join(" ");
        prop_assert_eq!(&h.text, &want);
        prop_assert_eq!(&h.label, &label);
        prop_assert!(out.ends_with("\n\nBody text.\n"));
    }
}

#[test]
fn scan_citations_all_forms_with_lines() {
    let src = "= Intro\nAs @abernathy2020selecting[p. 4] shows, see @fig:a.\n#cite(<bellweather2020hidden>) and #cite(label(\"corrigan2024segmentlevel\"))\n// @commented\n`@raw` #\"@str\"\n";
    let cites = scan_citations(src);
    let got: Vec<(&str, u32, CiteForm)> = cites.iter().map(|c| (c.key.as_str(), c.line, c.form)).collect();
    assert_eq!(
        got,
        vec![
            ("abernathy2020selecting", 2, CiteForm::At),
            ("fig:a", 2, CiteForm::At),
            ("bellweather2020hidden", 3, CiteForm::Label),
            ("corrigan2024segmentlevel", 3, CiteForm::LabelCall),
        ]
    );
    for c in &cites {
        assert_eq!(&src[c.key_range.clone()], c.key);
    }
    let page = |c: &Citation| c.page_range.as_ref().map(|r| &src[r.clone()]);
    assert_eq!(page(&cites[0]), Some("p. 4"));
    assert_eq!(page(&cites[1]), None);
}

#[test]
fn scan_citations_returns_the_page_text_range() {
    let src = "A @khan2018[p. 4] B #cite(<a>, supplement: [pp. 4–5]) C #cite(<b>, form: \"prose\") D @x[iv].";
    let cites = scan_citations(src);
    let got: Vec<(&str, Option<&str>)> =
        cites.iter().map(|c| (c.key.as_str(), c.page_range.as_ref().map(|r| &src[r.clone()]))).collect();
    assert_eq!(got, vec![("khan2018", Some("p. 4")), ("a", Some("pp. 4–5")), ("b", None), ("x", Some("iv")),]);
    for c in &cites {
        if let Some(r) = &c.page_range {
            assert_eq!(&src[r.clone()], src[r.clone()].trim());
        }
    }
}

#[test]
fn scan_citations_in_demo_chapter() {
    let cites = scan_citations(CH3);
    assert!(cites.iter().any(|c| c.key == "abernathy2020selecting"));
    for c in &cites {
        assert_eq!(&CH3[c.key_range.clone()], c.key);
        let line = CH3.lines().nth(c.line as usize - 1).unwrap();
        assert!(line.contains(&c.key), "{} not on line {}", c.key, c.line);
    }
}

#[test]
fn rename_citations_is_ast_aware() {
    let src = "See @old[p. 2], @older and #cite(<old>) or #cite(label(\"old\")).\n// @old stays\n#let s = \"@old\"\n";
    let out = apply_edits(src, &rename_citations(src, "old", "new2024x"));
    assert_eq!(
        out,
        "See @new2024x[p. 2], @older and #cite(<new2024x>) or #cite(label(\"new2024x\")).\n// @old stays\n#let s = \"@old\"\n"
    );
    // A key that cannot be written as `@key` becomes `#cite(<key>)`.
    let out = apply_edits("A @old.", &rename_citations("A @old.", "old", "x:"));
    assert_eq!(out, "A #cite(<x:>).");
    assert!(rename_citations(src, "old", "old").is_empty());
}

#[test]
fn escape_markup_keeps_fragment_spaces_and_inline_rules() {
    // Fragments (heading rename, outline, diffmark) keep leading/trailing spaces.
    assert_eq!(escape_markup("  *a* b  "), "  \\*a\\* b  ");
    assert_eq!(escape_markup("a\nb"), "a b");
    assert_eq!(escape_markup("- not a line start in a fragment"), "- not a line start in a fragment");
    // The block rule preserves paragraphs and escapes line starts.
    assert_eq!(escape_markup_blocks("  a  "), "a");
    assert_eq!(escape_markup_blocks("- a\n\n= b\n\n1. c"), "\\- a\n\n\\= b\n\n1\\. c");
    assert_eq!(escape_markup_blocks("a\nb"), "a b");
}
