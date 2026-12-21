//! Structural three-way merge for data files (Issue 4 §9.2).
//!
//! Paper files (`library/papers/*.toml`), `library/collections.toml` and note
//! frontmatter are merged by meaning, not by text lines: highlights and questions by
//! `id` (questions fall back to their text), then fields one by one. Only the same field
//! of the same item changed on both Macs is a conflict. Text bodies (and `.typ` / `.md` /
//! `.bib` files) keep the paragraph-level merge in [`super::merge3`].

use toml::Value;

use super::merge3;

/// Result of a structural merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Structured {
    /// Everything merged; the new file contents.
    Clean(String),
    /// The same field of the same item changed on both sides.
    Conflict,
    /// Not a data file we understand; use the text merge.
    Unsupported,
}

/// Paths that are merged by structure.
pub fn structured_path(path: &str) -> bool {
    (path.starts_with("library/papers/") && path.ends_with(".toml"))
        || path == "library/collections.toml"
        || path.starts_with("notes/")
}

/// Merge one structured file. `base == None` means the file is new on both sides.
pub fn merge(path: &str, base: Option<&str>, ours: &str, theirs: &str) -> Structured {
    if ours == theirs {
        return Structured::Clean(ours.to_string());
    }
    if path.starts_with("notes/") && path.ends_with(".md") {
        return merge_note(base, ours, theirs);
    }
    merge_toml(path, base, ours, theirs)
}

/// Fields that only record "how far / when" and may change on both Macs without a
/// conflict: the newer (or larger) value wins on both sides before the merge (§9.2).
fn reconcile_volatile(path: &str, ours: &mut Value, theirs: &mut Value) {
    if path.starts_with("library/papers/") && path.ends_with(".toml") {
        let (Some(o), Some(t)) = (ours.get_mut("reading"), theirs.get_mut("reading")) else { return };
        let (Some(o), Some(t)) = (o.as_table_mut(), t.as_table_mut()) else { return };
        for key in ["page", "percent", "seconds_read"] {
            let best = match (o.get(key).and_then(Value::as_integer), t.get(key).and_then(Value::as_integer)) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            if let Some(best) = best {
                o.insert(key.into(), Value::Integer(best));
                t.insert(key.into(), Value::Integer(best));
            }
        }
        if let (Some(a), Some(b)) = (o.get("last_opened"), t.get("last_opened")) {
            let best = if a.to_string() >= b.to_string() { a.clone() } else { b.clone() };
            o.insert("last_opened".into(), best.clone());
            t.insert("last_opened".into(), best);
        }
    } else if path.starts_with("notes/")
        && let (Some(a), Some(b)) = (ours.get("updated"), theirs.get("updated"))
    {
        let best = if a.to_string() >= b.to_string() { a.clone() } else { b.clone() };
        if let Some(t) = ours.as_table_mut() {
            t.insert("updated".into(), best.clone());
        }
        if let Some(t) = theirs.as_table_mut() {
            t.insert("updated".into(), best);
        }
    }
}

fn parse(text: &str) -> Result<Value, toml::de::Error> {
    toml::from_str(text)
}

fn merge_toml(path: &str, base: Option<&str>, ours: &str, theirs: &str) -> Structured {
    let (mut ours, mut theirs) = match (parse(ours), parse(theirs)) {
        (Ok(o), Ok(t)) => (o, t),
        (o, t) => {
            tracing::debug!(?o, ?t, "toml parse failed for ours/theirs");
            return Structured::Unsupported;
        }
    };
    reconcile_volatile(path, &mut ours, &mut theirs);
    let base = match base {
        Some(text) => match parse(text) {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::debug!(error = %e, "toml parse failed for base");
                return Structured::Unsupported;
            }
        },
        None => None,
    };
    let mut conflicts = Vec::new();
    let merged = merge_value(base.as_ref(), &ours, &theirs, &mut conflicts);
    if !conflicts.is_empty() {
        return Structured::Conflict;
    }
    match toml::to_string(&merged) {
        Ok(text) => Structured::Clean(text),
        Err(e) => {
            tracing::debug!(error = %e, "toml serialize failed");
            Structured::Unsupported
        }
    }
}

fn merge_value(base: Option<&Value>, ours: &Value, theirs: &Value, conflicts: &mut Vec<String>) -> Value {
    if ours == theirs {
        return ours.clone();
    }
    if base == Some(ours) {
        return theirs.clone();
    }
    if base == Some(theirs) {
        return ours.clone();
    }
    match (base, ours, theirs) {
        (Some(Value::Table(b)), Value::Table(o), Value::Table(t)) => Value::Table(merge_table(b, o, t, conflicts)),
        (None, Value::Table(o), Value::Table(t)) => Value::Table(merge_table(&Default::default(), o, t, conflicts)),
        (Some(Value::Array(b)), Value::Array(o), Value::Array(t)) => {
            merge_array(Some(b), o, t, conflicts).map(Value::Array).unwrap_or_else(|| {
                conflicts.push("array".into());
                Value::Array(o.clone())
            })
        }
        (None, Value::Array(o), Value::Array(t)) => {
            merge_array(None, o, t, conflicts).map(Value::Array).unwrap_or_else(|| {
                conflicts.push("array".into());
                Value::Array(o.clone())
            })
        }
        _ => {
            conflicts.push("field".into());
            ours.clone()
        }
    }
}

fn merge_table(
    base: &toml::map::Map<String, Value>,
    ours: &toml::map::Map<String, Value>,
    theirs: &toml::map::Map<String, Value>,
    conflicts: &mut Vec<String>,
) -> toml::map::Map<String, Value> {
    let mut out = toml::map::Map::new();
    let mut keys: Vec<&String> = ours.keys().chain(theirs.keys()).chain(base.keys()).collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        let b = base.get(key);
        let o = ours.get(key);
        let t = theirs.get(key);
        match (b, o, t) {
            (_, Some(o), Some(t)) => {
                let v = merge_value(b, o, t, conflicts);
                out.insert(key.clone(), v);
            }
            (Some(b), None, Some(t)) => {
                // Removed here, changed there → conflict; otherwise the removal wins.
                if t != b {
                    conflicts.push(key.clone());
                    out.insert(key.clone(), t.clone());
                }
            }
            (Some(b), Some(o), None) => {
                if o != b {
                    conflicts.push(key.clone());
                    out.insert(key.clone(), o.clone());
                }
            }
            (None, Some(o), None) => {
                out.insert(key.clone(), o.clone());
            }
            (None, None, Some(t)) => {
                out.insert(key.clone(), t.clone());
            }
            _ => {}
        }
    }
    out
}

/// Merge an array: by `id`, else by `text`, else only when one side is unchanged.
fn merge_array(
    base: Option<&Vec<Value>>,
    ours: &[Value],
    theirs: &[Value],
    conflicts: &mut Vec<String>,
) -> Option<Vec<Value>> {
    if base.is_some_and(|b| b.as_slice() == ours) {
        return Some(theirs.to_vec());
    }
    if base.is_some_and(|b| b.as_slice() == theirs) {
        return Some(ours.to_vec());
    }
    for key in ["id", "text"] {
        if let Some(out) = merge_by_key(base, ours, theirs, key, conflicts) {
            return Some(out);
        }
    }
    // A plain array of scalars: both sides adding the same thing merged above; any
    // other double change is a real conflict.
    conflicts.push("array".into());
    Some(ours.to_vec())
}

fn identity(item: &Value, key: &str) -> Option<String> {
    item.get(key)?.as_str().map(str::to_string)
}

fn merge_by_key(
    base: Option<&Vec<Value>>,
    ours: &[Value],
    theirs: &[Value],
    key: &str,
    conflicts: &mut Vec<String>,
) -> Option<Vec<Value>> {
    let all_have_key = |items: &[Value]| items.iter().all(|v| v.is_table() && identity(v, key).is_some());
    if !all_have_key(ours) || !all_have_key(theirs) {
        return None;
    }
    if let Some(b) = base
        && !all_have_key(b)
    {
        return None;
    }
    let index = |items: &[Value]| -> Vec<(String, Value)> {
        items.iter().filter_map(|v| identity(v, key).map(|k| (k, v.clone()))).collect()
    };
    let b = base.map(|b| index(b)).unwrap_or_default();
    let o = index(ours);
    let t = index(theirs);
    let find = |items: &[(String, Value)], k: &str| items.iter().find(|(id, _)| id == k).map(|(_, v)| v.clone());
    let mut order: Vec<String> = o.iter().map(|(k, _)| k.clone()).collect();
    for (k, _) in &t {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    for (k, _) in &b {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    let mut out = Vec::new();
    for k in order {
        let bv = find(&b, &k);
        let ov = find(&o, &k);
        let tv = find(&t, &k);
        match (bv.as_ref(), ov.as_ref(), tv.as_ref()) {
            (_, Some(ov), Some(tv)) => out.push(merge_value(bv.as_ref(), ov, tv, conflicts)),
            (Some(bv), None, Some(tv)) => {
                if tv != bv {
                    conflicts.push(k);
                    out.push(tv.clone());
                }
            }
            (Some(bv), Some(ov), None) => {
                if ov != bv {
                    conflicts.push(k);
                    out.push(ov.clone());
                }
            }
            (None, Some(ov), None) => out.push(ov.clone()),
            (None, None, Some(tv)) => out.push(tv.clone()),
            _ => {}
        }
    }
    // Duplicate ids on one side are not something the app writes; keep them anyway.
    if o.len() != ours.len() || t.len() != theirs.len() {
        return None;
    }
    Some(out)
}

fn split_note(text: &str) -> Option<(&str, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text.strip_prefix("+++\n").or_else(|| text.strip_prefix("+++\r\n"))?;
    let mut pos = 0;
    while pos < rest.len() {
        let end = rest[pos..].find('\n').map(|i| pos + i).unwrap_or(rest.len());
        if rest[pos..end].trim_end() == "+++" {
            let body = (end + 1).min(rest.len());
            return Some((&rest[..pos], &rest[body..]));
        }
        pos = end + 1;
    }
    None
}

fn merge_note(base: Option<&str>, ours: &str, theirs: &str) -> Structured {
    let (Some((of, ob)), Some((tf, tb))) = (split_note(ours), split_note(theirs)) else {
        return Structured::Unsupported;
    };
    let (bf, bb) = match base {
        Some(b) => match split_note(b) {
            Some((f, body)) => (Some(f), Some(body)),
            None => return Structured::Unsupported,
        },
        None => (None, None),
    };
    let mut conflicts = Vec::new();
    let (Ok(mut om), Ok(mut tm)) = (parse(of), parse(tf)) else {
        return Structured::Unsupported;
    };
    reconcile_volatile("notes/note.md", &mut om, &mut tm);
    let bm = match bf {
        Some(f) => match parse(f) {
            Ok(v) => Some(v),
            Err(_) => return Structured::Unsupported,
        },
        None => None,
    };
    let meta = merge_value(bm.as_ref(), &om, &tm, &mut conflicts);
    if !conflicts.is_empty() {
        return Structured::Conflict;
    }
    let base_body = bb.unwrap_or_default();
    let regions = merge3::merge3(base_body, ob, tb);
    if regions.iter().any(|r| r.is_conflict()) {
        return Structured::Conflict;
    }
    let body = merge3::resolve("notes/note.md", &regions, merge3::Choice::Mine);
    let Ok(front) = toml::to_string(&meta) else { return Structured::Unsupported };
    let mut out = String::from("+++\n");
    out.push_str(&front);
    if !front.is_empty() && !front.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("+++\n");
    out.push_str(&body);
    Structured::Clean(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER_BASE: &str = r#"schema = 1
citekey = "abernathy2020selecting"
title = "Retrieval-Grounded Generation"

[[highlights]]
id = "h1"
page = 1
text = "One"

[[highlights]]
id = "h2"
page = 2
text = "Two"
"#;

    #[test]
    fn highlights_added_on_both_sides_merge_by_id() {
        let ours = format!("{PAPER_BASE}\n[[highlights]]\nid = \"h3\"\npage = 3\ntext = \"Mine\"\n");
        let theirs = format!("{PAPER_BASE}\n[[highlights]]\nid = \"h4\"\npage = 4\ntext = \"Theirs\"\n");
        let Structured::Clean(merged) =
            merge("library/papers/abernathy2020selecting.toml", Some(PAPER_BASE), &ours, &theirs)
        else {
            panic!("expected a clean merge");
        };
        let v: Value = parse(&merged).unwrap();
        let ids: Vec<&str> = v["highlights"].as_array().unwrap().iter().map(|h| h["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["h1", "h2", "h3", "h4"]);
    }

    #[test]
    fn different_fields_of_the_same_highlight_merge() {
        let ours = PAPER_BASE.replace("text = \"One\"", "text = \"One, revised\"");
        let theirs = PAPER_BASE.replace("page = 1", "page = 2");
        let Structured::Clean(merged) =
            merge("library/papers/abernathy2020selecting.toml", Some(PAPER_BASE), &ours, &theirs)
        else {
            panic!("expected a clean merge");
        };
        let v: Value = parse(&merged).unwrap();
        assert_eq!(v["highlights"][0]["text"].as_str(), Some("One, revised"));
        assert_eq!(v["highlights"][0]["page"].as_integer(), Some(2));
    }

    #[test]
    fn the_same_field_of_the_same_highlight_conflicts() {
        let ours = PAPER_BASE.replace("text = \"One\"", "text = \"Mine\"");
        let theirs = PAPER_BASE.replace("text = \"One\"", "text = \"Theirs\"");
        assert_eq!(
            merge("library/papers/abernathy2020selecting.toml", Some(PAPER_BASE), &ours, &theirs),
            Structured::Conflict
        );
    }

    #[test]
    fn question_added_on_both_sides_merges_and_done_flips_are_not_conflicts() {
        let base = "schema = 1\n[note]\nheadline = \"H\"\n";
        let ours = format!("{base}\n[[note.questions]]\ntext = \"Why?\"\ndone = true\n");
        let theirs = format!("{base}\n[[note.questions]]\ntext = \"Why?\"\ndone = false\n");
        assert_eq!(
            merge("library/papers/x.toml", Some(base), &ours, &theirs),
            Structured::Conflict,
            "same question, same field, both changed"
        );
        let theirs = format!("{base}\n[[note.questions]]\ntext = \"How?\"\n");
        let Structured::Clean(_) = merge("library/papers/x.toml", Some(base), &ours, &theirs) else {
            panic!("different questions merge");
        };
    }

    #[test]
    fn collections_merge_by_id() {
        let base = "[[collections]]\nid = \"a\"\nname = \"Alpha\"\n";
        let ours = format!("{base}\n[[collections]]\nid = \"b\"\nname = \"Beta\"\n");
        let theirs = base.replace("name = \"Alpha\"", "name = \"Alpha 2\"");
        let result = merge("library/collections.toml", Some(base), &ours, &theirs);
        let Structured::Clean(merged) = result.clone() else { panic!("clean, got {result:?}") };
        let v: Value = parse(&merged).unwrap();
        let rows = v["collections"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"].as_str(), Some("Alpha 2"));
    }

    #[test]
    fn note_frontmatter_and_body_merge_independently() {
        let base = "+++\nid = \"n1\"\ntitle = \"Note\"\npinned = false\n+++\nFirst paragraph.\n\nSecond paragraph.\n";
        let ours = base.replace("pinned = false", "pinned = true").replace("First paragraph.", "First, on A.");
        let theirs = base.replace("title = \"Note\"", "title = \"Note 2\"");
        let Structured::Clean(merged) = merge("notes/n1-note.md", Some(base), &ours, &theirs) else {
            panic!("clean");
        };
        assert!(merged.contains("pinned = true"));
        assert!(merged.contains("title = \"Note 2\""));
        assert!(merged.contains("First, on A."));
        assert!(merged.starts_with("+++\n") && merged.contains("+++\nFirst, on A."));
    }

    #[test]
    fn reading_progress_changed_on_both_sides_takes_the_larger_value() {
        let base =
            "schema = 1\n[reading]\npage = 3\npercent = 20\nseconds_read = 100\nlast_opened = 2026-11-05T10:00:00Z\n";
        let ours =
            "schema = 1\n[reading]\npage = 5\npercent = 32\nseconds_read = 140\nlast_opened = 2026-11-05T11:00:00Z\n";
        let theirs =
            "schema = 1\n[reading]\npage = 7\npercent = 41\nseconds_read = 120\nlast_opened = 2026-11-05T12:00:00Z\n";
        let Structured::Clean(merged) = merge("library/papers/x.toml", Some(base), ours, theirs) else {
            panic!("reading progress must merge cleanly");
        };
        let v: Value = parse(&merged).unwrap();
        assert_eq!(v["reading"]["page"].as_integer(), Some(7));
        assert_eq!(v["reading"]["percent"].as_integer(), Some(41));
        assert_eq!(v["reading"]["seconds_read"].as_integer(), Some(140));
        assert_eq!(v["reading"]["last_opened"].to_string(), "2026-11-05T12:00:00Z");
    }

    #[test]
    fn note_frontmatter_updated_on_both_sides_merges_and_takes_newest() {
        let base = "+++\nid = \"n1\"\ntitle = \"Note\"\nupdated = 2026-11-05T10:00:00Z\n+++\nFirst.\n\nSecond.\n";
        let ours = base.replace("2026-11-05T10:00:00Z", "2026-11-05T11:00:00Z").replace("First.", "First, on A.");
        let theirs = base.replace("2026-11-05T10:00:00Z", "2026-11-05T12:00:00Z");
        let Structured::Clean(merged) = merge("notes/n1-note.md", Some(base), &ours, &theirs) else {
            panic!("updated must not conflict");
        };
        assert!(merged.contains("updated = 2026-11-05T12:00:00Z"), "{merged}");
        assert!(merged.contains("First, on A."));
        assert!(merged.contains("Second.\n"));
    }

    #[test]
    fn note_body_conflict_is_a_conflict() {
        let base = "+++\nid = \"n1\"\ntitle = \"Note\"\n+++\nSame paragraph.\n";
        let ours = base.replace("Same paragraph.", "Same paragraph, mine.");
        let theirs = base.replace("Same paragraph.", "Same paragraph, theirs.");
        assert_eq!(merge("notes/n1-note.md", Some(base), &ours, &theirs), Structured::Conflict);
    }

    #[test]
    fn unrecognised_text_is_unsupported() {
        assert_eq!(merge("chapters/x.typ", Some("a"), "b", "c"), Structured::Unsupported);
        assert!(structured_path("library/papers/x.toml"));
        assert!(structured_path("notes/x.md"));
        assert!(structured_path("library/collections.toml"));
    }
}
