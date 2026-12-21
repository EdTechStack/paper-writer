use super::*;
use crate::config::parse_config;

/// The demo `template.typ` as Issue 2 seeded it (no parts arrays; the
/// declaration is at the end because it is the last movable key).
const ISSUE2: &str = include_str!("issue2-demo.typ");
/// The demo as seeded now (04A state).
const DEMO: &str = include_str!("../../../../fixtures/demo/projects/masters-thesis/template.typ");

fn ms() -> TemplateManifest {
    crate::embedded::manifest("uni-ms-thesis").unwrap()
}

fn keys(t: &TemplateManifest) -> Vec<String> {
    t.config_keys()
}

fn schema(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Lines changed between `a` and `b`.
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
fn demo_layout_is_the_04a_state() {
    let t = ms();
    let l = layout(&t, Some(&parse_config(DEMO).unwrap()));
    assert_eq!(l.before, ["abstract", "toc", "list-of-figures", "list-of-tables", "acknowledgements"]);
    assert_eq!(l.after, ["bibliography", "appendix", "declaration"]);
    assert_eq!(l.side_of("declaration"), Some(Side::After));
    assert_eq!(l.reading_order().count(), 8);
}

#[test]
fn issue2_order_is_read_from_front_matter_keys() {
    let t = ms();
    // Declaration last → after the main text.
    let l = layout(&t, Some(&parse_config(ISSUE2).unwrap()));
    assert_eq!(l.before, ["abstract", "toc", "acknowledgements", "list-of-figures", "list-of-tables"]);
    assert_eq!(l.after, ["bibliography", "appendix", "declaration"]);
    // Declaration not last → before, in key order.
    let moved = ISSUE2
        .replace("    declaration: true,\n", "")
        .replace("    acknowledgements: true,\n", "    declaration: true,\n    acknowledgements: true,\n");
    let l = layout(&t, Some(&parse_config(&moved).unwrap()));
    assert_eq!(l.before, ["abstract", "toc", "declaration", "acknowledgements", "list-of-figures", "list-of-tables"]);
    assert_eq!(l.after, ["bibliography", "appendix"]);
    // No config at all → template defaults.
    let l = layout(&t, None);
    assert_eq!(l.after, ["bibliography", "appendix", "declaration"]);
}

#[test]
fn normalize_enforces_placement() {
    let t = ms();
    // Fixed parts can't move, after-only parts can't go before, unknown keys drop,
    // duplicates keep the first occurrence, missing parts land on their default side.
    let l = normalize(
        &t,
        &v(&["declaration", "bibliography", "appendix", "nope", "toc", "declaration"]),
        &v(&["list-of-tables", "abstract", "acknowledgements"]),
    );
    assert_eq!(l.before, ["abstract", "toc", "declaration", "list-of-figures"]);
    assert_eq!(l.after, ["bibliography", "list-of-tables", "acknowledgements", "appendix"]);
}

#[test]
fn migration_writes_arrays_once_and_keeps_comments() {
    let t = ms();
    let k = keys(&t);
    let out = migration(&t, ISSUE2, &schema(&k)).unwrap().unwrap();
    insta::assert_snapshot!("migration_issue2_demo", changed_only(ISSUE2, &out));
    // The comment in `front-matter` survives; the rest of the file is untouched.
    assert!(out.contains("    // Movable pages, in this order"));
    let doc = parse_config(&out).unwrap();
    assert_eq!(layout(&t, Some(&doc)), layout(&t, Some(&parse_config(ISSUE2).unwrap())));
    // Idempotent.
    assert_eq!(migration(&t, &out, &schema(&k)).unwrap(), None);
    // Templates without sides are left alone.
    let mut legacy = t.clone();
    for i in &mut legacy.front_matter {
        i.placement = None;
    }
    assert_eq!(migration(&legacy, ISSUE2, &schema(&k)).unwrap(), None);
}

#[test]
fn moving_a_part_rewrites_only_the_arrays() {
    let t = ms();
    let k = keys(&t);
    let doc = parse_config(DEMO).unwrap();
    let mut l = layout(&t, Some(&doc));
    // Drag the declaration from after to before, between the lists.
    l.after.retain(|x| x != "declaration");
    l.before.insert(3, "declaration".into());
    let out = write(DEMO, &l, &schema(&k)).unwrap();
    insta::assert_snapshot!("move_declaration_before", changed_only(DEMO, &out));
    assert_eq!(layout(&t, Some(&parse_config(&out).unwrap())), l);
    // Unchanged layout → unchanged text.
    assert_eq!(write(&out, &l, &schema(&k)).unwrap(), out);
}

#[test]
fn multiline_arrays_keep_item_comments() {
    let src = "#let config = (\n  front-matter: (toc: true),\n  parts-before: (\n    \"abstract\",\n    // Required first.\n    \"toc\",\n    \"acknowledgements\", // thanks\n  ),\n  parts-after: (\"bibliography\", \"declaration\"),\n)\n";
    let t = ms();
    let k = keys(&t);
    let l = Layout {
        before: v(&["abstract", "toc", "list-of-figures", "acknowledgements"]),
        after: v(&["bibliography", "appendix"]),
    };
    let out = write(src, &l, &schema(&k)).unwrap();
    insta::assert_snapshot!("multiline_arrays", out);
}
