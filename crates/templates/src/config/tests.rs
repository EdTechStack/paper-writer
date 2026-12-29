use super::*;

const DEMO: &str = include_str!("../../../../fixtures/demo/projects/masters-thesis/template.typ");

/// The demo config with hand-written comments and odd-but-valid formatting the
/// form must never disturb.
const COMMENTED: &str = r#"// Template settings (hand-edited).
#import "@tw/uni-ms-thesis:0.1.0": thesis

#let config = (
  variant: "master", // do not change
  lang: "en",
  /* the working title */
  title: "When to Retrieve",
  author:   "Lena Hoffmann",   // aligned on purpose
  degree: "Master of Science",
  submission: datetime(year: 2027, month: 2, day: 14),
  logo: image("figures/logo.svg"),
  abstract: include "abstract.typ",
  keywords: ("rag", "retrieval"),
  "odd key": [content *block*],
  front-matter: (
    // Shown first.
    abstract: true,
    // Depth is set below.
    toc: true,
    toc-depth: 2,
    list-of-figures: true,   // figures
    // Required by the office.
    declaration: true
  ),
  body-size: 11,
  ratio: -1.5,
)

#let other = (title: "not the config")
"#;

const SCHEMA: &[&str] = &[
    "title",
    "author",
    "email",
    "matric",
    "degree",
    "supervisor",
    "first-assessor",
    "second-assessor",
    "university",
    "location",
    "submission",
    "logo",
    "abstract",
    "toc",
    "acknowledgements",
    "list-of-figures",
    "list-of-tables",
    "declaration",
];

fn apply(text: &str, edits: &[ConfigEdit]) -> String {
    let mut sorted: Vec<&ConfigEdit> = edits.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    for w in edits.windows(2) {
        assert!(w[0].range.end <= w[1].range.start, "edits overlap or are unsorted: {edits:?}");
    }
    let mut out = text.to_string();
    for e in sorted {
        out.replace_range(e.range.clone(), &e.text);
    }
    // Every edit result must still parse.
    parse_config(&out).unwrap_or_else(|e| panic!("result does not parse: {e:?}\n{out}"));
    out
}

fn set(text: &str, key: &str, v: ConfigValue) -> String {
    apply(text, &set_value(text, key, &v, SCHEMA).unwrap())
}

/// Lines changed between `a` and `b` (for compact snapshots that show the
/// rest of the file is untouched).
fn changed_only(a: &str, b: &str) -> String {
    let al: Vec<_> = a.lines().collect();
    let bl: Vec<_> = b.lines().collect();
    let mut i = 0;
    while i < al.len() && i < bl.len() && al[i] == bl[i] {
        i += 1;
    }
    let mut j = 0;
    while j < al.len() - i && j < bl.len() - i && al[al.len() - 1 - j] == bl[bl.len() - 1 - j] {
        j += 1;
    }
    let mut out = format!("@@ line {} @@\n", i + 1);
    for l in &al[i..al.len() - j] {
        out.push_str(&format!("- {l}\n"));
    }
    for l in &bl[i..bl.len() - j] {
        out.push_str(&format!("+ {l}\n"));
    }
    out
}

#[test]
fn parses_demo_config() {
    let doc = parse_config(DEMO).unwrap();
    assert_eq!(
        doc.get("title").unwrap().value,
        ConfigValue::Str("When to Retrieve: Adaptive Retrieval for Grounded Language Generation".into())
    );
    assert_eq!(doc.get("submission").unwrap().value, ConfigValue::Date { year: 2027, month: 2, day: 14 });
    assert_eq!(doc.get("logo").unwrap().value, ConfigValue::Auto);
    assert_eq!(doc.get("acknowledgements").unwrap().value, ConfigValue::Include("acknowledgements.typ".into()));
    assert_eq!(
        doc.get("abstract").unwrap().value,
        ConfigValue::Dict(vec![
            ("en".into(), ConfigValue::Include("abstract.typ".into())),
            ("de".into(), ConfigValue::Include("abstract-de.typ".into())),
        ])
    );
    assert_eq!(
        doc.get("front-matter.abstract-languages").unwrap().value,
        ConfigValue::Array(vec![ConfigValue::Str("en".into()), ConfigValue::Str("de".into())])
    );
    assert_eq!(doc.get("front-matter.toc-depth").unwrap().value, ConfigValue::Int(2));
    assert_eq!(doc.get("front-matter.list-of-tables").unwrap().value, ConfigValue::Bool(false));
    assert!(matches!(doc.get("front-matter").unwrap().value, ConfigValue::Dict(ref d) if d.len() == 10));
    assert_eq!(doc.get("body-size").unwrap().value, ConfigValue::Int(11));
    let title = doc.get("title").unwrap();
    assert!(DEMO[title.value_range.clone()].starts_with("\"When to Retrieve"));
    assert!(DEMO[doc.dict_range.clone()].starts_with("(\n  variant"));
    assert!(DEMO[doc.dict_range.clone()].ends_with(")"));
}

#[test]
fn parses_other_values() {
    let doc = parse_config(COMMENTED).unwrap();
    assert_eq!(doc.get("logo").unwrap().value, ConfigValue::Image("figures/logo.svg".into()));
    assert_eq!(
        doc.get("keywords").unwrap().value,
        ConfigValue::Array(vec![ConfigValue::Str("rag".into()), ConfigValue::Str("retrieval".into())])
    );
    assert_eq!(doc.get("odd key").unwrap().value, ConfigValue::Raw("[content *block*]".into()));
    assert_eq!(doc.get("ratio").unwrap().value, ConfigValue::Float(-1.5));
    assert_eq!(doc.get("front-matter.declaration").unwrap().value, ConfigValue::Bool(true));
}

#[test]
fn parse_errors_have_ranges() {
    let broken = "#let config = (\n  title: \"open,\n  author: 1\n";
    let e = parse_config(broken).unwrap_err();
    assert!(e.range.is_some(), "{e:?}");
    let e = parse_config("#let other = 1\n").unwrap_err();
    assert_eq!(e.range, None);
    assert!(parse_config("#let config = 5\n").is_err());
}

#[test]
fn to_typst_round_trips() {
    let values = [
        ConfigValue::Str("Quote \" and \\ back".into()),
        ConfigValue::Bool(true),
        ConfigValue::Int(-3),
        ConfigValue::Float(11.0),
        ConfigValue::Float(0.25),
        ConfigValue::Date { year: 2027, month: 2, day: 14 },
        ConfigValue::Auto,
        ConfigValue::None,
        ConfigValue::Include("abstract.typ".into()),
        ConfigValue::Image("figures/logo.svg".into()),
        ConfigValue::Array(vec![]),
        ConfigValue::Array(vec![ConfigValue::Int(1)]),
        ConfigValue::Array(vec![ConfigValue::Int(1), ConfigValue::Str("x".into())]),
        ConfigValue::Dict(vec![]),
        ConfigValue::Dict(vec![("a-b".into(), ConfigValue::Bool(false)), ("with space".into(), ConfigValue::Int(1))]),
    ];
    for v in values {
        let src = format!("#let config = (x: {})\n", to_typst(&v));
        let doc = parse_config(&src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
        assert_eq!(doc.get("x").unwrap().value, v, "{src}");
    }
    assert_eq!(
        to_typst(&ConfigValue::Date { year: 2027, month: 2, day: 14 }),
        "datetime(year: 2027, month: 2, day: 14)"
    );
    assert_eq!(to_typst(&ConfigValue::Float(11.0)), "11.0");
}

#[test]
fn replace_value_touches_only_the_value() {
    let edits = set_value(COMMENTED, "author", &ConfigValue::Str("Lena H.".into()), SCHEMA).unwrap();
    assert_eq!(edits.len(), 1);
    let out = apply(COMMENTED, &edits);
    insta::assert_snapshot!("replace_author", changed_only(COMMENTED, &out));
    // Same value → no edit.
    assert!(set_value(COMMENTED, "body-size", &ConfigValue::Int(11), SCHEMA).unwrap().is_empty());
}

#[test]
fn replace_nested_and_types() {
    let out = set(COMMENTED, "front-matter.toc-depth", ConfigValue::Int(3));
    let out = set(&out, "submission", ConfigValue::Date { year: 2027, month: 3, day: 1 });
    let out = set(&out, "front-matter.declaration", ConfigValue::Bool(false));
    let out = set(&out, "logo", ConfigValue::Auto);
    insta::assert_snapshot!("replace_nested_and_types", out);
}

#[test]
fn insert_missing_keys_in_schema_order() {
    // `email` belongs after `author`; `matric` after it; `supervisor` after degree.
    let out = set(COMMENTED, "email", ConfigValue::Str("l.hoffmann@uni-muenster.de".into()));
    let out = set(&out, "matric", ConfigValue::Str("512347".into()));
    let out = set(&out, "supervisor", ConfigValue::Str("Prof. Dr. Anna Weber".into()));
    // Nested: `acknowledgements` between toc and list-of-figures; `list-of-tables` before declaration
    // (whose predecessor has a trailing comment).
    let out = set(&out, "front-matter.acknowledgements", ConfigValue::Bool(false));
    let out = set(&out, "front-matter.list-of-tables", ConfigValue::Bool(true));
    // Not in the schema → appended at the end; the last entry gets the comma it lacked.
    let out = set(&out, "front-matter.custom", ConfigValue::Int(1));
    let out = set(&out, "citation-style", ConfigValue::Str("apa".into()));
    insta::assert_snapshot!("insert_missing", out);
    let doc = parse_config(&out).unwrap();
    let keys: Vec<_> = doc.entries.iter().filter(|e| !e.key.contains('.')).map(|e| e.key.as_str()).collect();
    assert_eq!(&keys[..6], ["variant", "lang", "title", "author", "email", "matric"]);
}

#[test]
fn insert_before_first_and_nested_missing_dict() {
    let src = "#let config = (\n  // Author block\n  author: \"A\",\n)\n";
    let out = set(src, "title", ConfigValue::Str("T".into()));
    assert_eq!(out, "#let config = (\n  title: \"T\",\n  // Author block\n  author: \"A\",\n)\n");
    let out = set(src, "front-matter.toc", ConfigValue::Bool(true));
    assert_eq!(out, "#let config = (\n  // Author block\n  author: \"A\",\n  front-matter: (toc: true),\n)\n");
    // Inline dicts stay inline.
    let src = "#let config = (author: \"A\", degree: \"B\")\n";
    let out = set(src, "email", ConfigValue::Str("e".into()));
    assert_eq!(out, "#let config = (author: \"A\", email: \"e\", degree: \"B\")\n");
    let src = "#let config = (degree: \"B\")\n";
    assert_eq!(set(src, "title", ConfigValue::Str("T".into())), "#let config = (title: \"T\", degree: \"B\")\n");
    let src = "#let config = (:)\n";
    assert_eq!(set(src, "title", ConfigValue::Str("T".into())), "#let config = (title: \"T\")\n");
    // Setting below a non-dict is an error.
    assert!(set_value(DEMO, "title.x", &ConfigValue::Int(1), SCHEMA).is_err());
}

#[test]
fn reorder_front_matter_moves_comments() {
    let order = ["abstract", "toc", "toc-depth", "declaration", "list-of-figures"];
    let edits = reorder_dict(COMMENTED, "front-matter", &order).unwrap();
    let out = apply(COMMENTED, &edits);
    insta::assert_snapshot!("reorder_front_matter", changed_only(COMMENTED, &out));
    let doc = parse_config(&out).unwrap();
    let ConfigValue::Dict(fm) = &doc.get("front-matter").unwrap().value else { panic!() };
    let keys: Vec<_> = fm.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, order);
    // Already in order → no edits.
    let keys_now: Vec<&str> = keys.clone();
    assert!(reorder_dict(&out, "front-matter", &keys_now).unwrap().is_empty());
}

#[test]
fn append_after_last_without_comma() {
    let src = "#let config = (\n  fm: (\n    a: true,\n    // x\n    b: true\n  ),\n)\n";
    let out = set(src, "fm.c", ConfigValue::Int(1));
    assert_eq!(out, "#let config = (\n  fm: (\n    a: true,\n    // x\n    b: true,\n    c: 1\n  ),\n)\n");
    let src = "#let config = (\n  a: 1 // one\n)\n";
    assert_eq!(set(src, "b", ConfigValue::Int(2)), "#let config = (\n  a: 1, // one\n  b: 2\n)\n");
}

#[test]
fn reorder_demo_and_inline() {
    let out = apply(DEMO, &reorder_dict(DEMO, "front-matter", &["declaration", "list-of-tables", "abstract"]).unwrap());
    let doc = parse_config(&out).unwrap();
    let ConfigValue::Dict(fm) = &doc.get("front-matter").unwrap().value else { panic!() };
    let keys: Vec<_> = fm.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        [
            "declaration",
            "list-of-tables",
            "abstract",
            "abstract-languages",
            "toc",
            "toc-depth",
            "list-of-figures",
            "acknowledgements",
            "bibliography",
            "appendix"
        ]
    );
    assert_eq!(out.len(), DEMO.len());

    let src = "#let config = (fm: (a: 1, b: 2, c: 3))\n";
    let out = apply(src, &reorder_dict(src, "fm", &["c", "a"]).unwrap());
    assert_eq!(out, "#let config = (fm: (c: 3, a: 1, b: 2))\n");
    assert!(reorder_dict(src, "missing", &[]).is_err());
}

#[test]
fn path_value_round_trips() {
    let src = "#let config = (\n  citation-style: path(\"styles/mla.csl\"),\n)\n";
    let doc = parse_config(src).unwrap();
    assert_eq!(doc.get("citation-style").unwrap().value, ConfigValue::Path("styles/mla.csl".into()));
    let out = set(src, "citation-style", ConfigValue::Path("styles/uni-bonn.csl".into()));
    assert!(out.contains("citation-style: path(\"styles/uni-bonn.csl\")"), "{out}");
    assert_eq!(
        parse_config(&out).unwrap().get("citation-style").unwrap().value,
        ConfigValue::Path("styles/uni-bonn.csl".into())
    );
}
