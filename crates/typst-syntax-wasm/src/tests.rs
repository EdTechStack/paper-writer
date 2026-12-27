use super::*;

fn spans(t: &Tree, from: usize, to: usize) -> Vec<(String, Tag)> {
    t.highlight(from, to)
        .chunks(3)
        .map(|c| (t.text()[c[0] as usize..c[1] as usize].to_string(), Tag::LIST[c[2] as usize]))
        .collect()
}

#[test]
fn highlights_design_tokens() {
    let src = "#import \"t.typ\": *\n= Title <ch:x>\nSee @abernathy2020selecting and $x^2$ // note\n#let n = 42\n";
    let t = Tree::new(src);
    let s = spans(&t, 0, src.len());
    let has = |text: &str, tag: Tag| s.iter().any(|(t, g)| t == text && *g == tag);
    assert!(has("#", Tag::Keyword) && has("import", Tag::Keyword), "{s:?}");
    assert!(has("\"t.typ\"", Tag::String));
    assert!(has("= Title", Tag::Heading), "{s:?}");
    assert!(has("<ch:x>", Tag::Label));
    assert!(has("@abernathy2020selecting", Tag::Ref));
    assert!(has("$", Tag::MathDelimiter));
    assert!(has("// note", Tag::Comment));
    assert!(has("42", Tag::Number));
    assert!(has("let", Tag::Keyword));
    // Math: only the delimiters are tagged.
    let math: Vec<_> = s.iter().filter(|(t, _)| t == "x" || t == "^" || t == "2").collect();
    assert!(math.is_empty(), "{math:?}");
}

#[test]
fn highlight_is_limited_to_the_window_and_ordered() {
    let mut src = String::new();
    for i in 0..200 {
        src.push_str(&format!("Line {i} with @ref{i} and *bold*.\n"));
    }
    let t = Tree::new(&src);
    let start = src.find("Line 100").unwrap();
    let end = src.find("Line 102").unwrap();
    let h = t.highlight(start, end);
    assert!(!h.is_empty());
    for c in h.chunks(3) {
        assert!((c[1] as usize) >= start && (c[0] as usize) <= end, "{c:?} outside window");
    }
    // Pre-order: starts never decrease.
    for w in h.chunks(3).collect::<Vec<_>>().windows(2) {
        assert!(w[0][0] <= w[1][0]);
    }
    assert!(h.len() / 3 < 20, "only the window is reported");
}

#[test]
fn incremental_edit_matches_full_parse() {
    let src = "= A\n\nSome *text* here.\n\n== B\n#figure([x]) <fig>\n";
    let mut t = Tree::new(src);
    // Insert, delete, replace across node boundaries.
    let edits: &[(usize, usize, &str)] = &[(6, 6, "more "), (0, 1, "=="), (10, 20, ""), (3, 3, " $x$ ")];
    let mut expect = src.to_string();
    for &(a, b, ins) in edits {
        t.edit(a, b, ins);
        expect.replace_range(a..b, ins);
        assert_eq!(t.text(), expect);
        let full = Tree::new(&expect);
        assert_eq!(t.highlight(0, expect.len()), full.highlight(0, expect.len()), "after {a}..{b} {ins:?}");
    }
    // Out-of-range and mid-char offsets are clamped instead of panicking.
    let mut t = Tree::new("ä");
    t.edit(1, 99, "x");
    assert_eq!(t.text(), "x");
}

#[test]
fn utf16_conversion() {
    let t = Tree::new("aä😀b");
    assert_eq!(t.utf16_to_byte(0), 0);
    assert_eq!(t.utf16_to_byte(2), 3);
    assert_eq!(t.utf16_to_byte(4), 7);
    assert_eq!(t.byte_to_utf16(7), 4);
    assert_eq!(t.byte_to_utf16(8), 5);
    assert_eq!(t.utf16_to_byte(99), 8);
}

#[test]
fn folds_headings_and_blocks() {
    let src = "= One\nintro\n== Sub\ntext\n\n= Two\n#figure(\n  [x],\n)\n```\ncode\n```\n";
    let t = Tree::new(src);
    let f: Vec<(String, String)> = t
        .fold_ranges()
        .chunks(2)
        .map(|c| {
            let (a, b) = (c[0] as usize, c[1] as usize);
            (src[..a].lines().last().unwrap_or("").to_string(), src[a..b].to_string())
        })
        .collect();
    assert!(f.contains(&("= One".into(), "\nintro\n== Sub\ntext".into())), "{f:?}");
    assert!(f.contains(&("== Sub".into(), "\ntext".into())), "{f:?}");
    assert!(f.iter().any(|(l, body)| l == "#figure(" && body == "\n  [x],\n"), "{f:?}");
    assert!(f.iter().any(|(l, body)| l == "```" && body == "\ncode\n"), "{f:?}");
    assert!(f.iter().any(|(l, _)| l == "= Two"));
}

#[test]
fn prose_at_follows_the_real_syntax() {
    // Is the caret at `|` prose? (`|` is removed first.)
    let at = |doc: &str| {
        let pos = doc.find('|').expect("marker");
        let text = format!("{}{}", &doc[..pos], &doc[pos + 1..]);
        Tree::new(&text).prose_at(pos)
    };
    // Markup prose, including straight quotes (SmartQuote, not a string literal).
    assert!(at("Khan writes |here."));
    assert!(at("\"A quote\" |here"));
    assert!(at("\\$ and \\# and \\` |here"));
    assert!(at("https://example.org |here"));
    assert!(at("Khan @khan2018 |here"));
    assert!(at("#footnote[note |text]"));
    assert!(at("#strong[bold |text]"));
    // Code, math, comments, raw, cites, labels, headings.
    assert!(!at("#figure(table(columns: 3, |[Model]))"));
    assert!(!at("math $x |+ y$ here"));
    assert!(!at("text // comment |here\ntext"));
    assert!(!at("text /* block |comment */ text"));
    assert!(!at("use `let |x = 1` here"));
    assert!(!at("```typ\nlet |x = 1\n```"));
    assert!(!at("See @khan|2018 here"));
    assert!(!at("See @khan2018[|p. 4] here"));
    assert!(!at("See #cite(<khan|2018>) here"));
    assert!(!at("= My |Heading"));
    // Multi-line code and named-argument content blocks (title fields / captions).
    assert!(!at("#show: template.with(\n  |title: [x],\n)"));
    assert!(!at("#show: template.with(\n  title: [|x],\n)"));
    assert!(!at("#set page(\n  |paper: \"a4\",\n)"));
    assert!(!at("#let config = (\n  title: |\"x\",\n)"));
    assert!(!at("#import \"template.typ\": |*"));
}

#[test]
fn outline_json() {
    let t = Tree::new("= A \"q\" <a>\n== B\n");
    assert_eq!(
        t.outline_json(),
        "[{\"level\":1,\"text\":\"A \\\"q\\\"\",\"label\":\"a\",\"start\":0,\"end\":7,\"bodyStart\":2,\"bodyEnd\":7,\"line\":0},\
         {\"level\":2,\"text\":\"B\",\"label\":null,\"start\":12,\"end\":16,\"bodyStart\":15,\"bodyEnd\":16,\"line\":1}]"
    );
}
