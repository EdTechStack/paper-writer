//! Paragraph-level three-way merge for sync (Issue 4 §4.2).
//!
//! Units are paragraphs (text up to and including a run of blank lines), so two devices
//! editing different paragraphs merge cleanly while edits to the same paragraph are a
//! conflict, which the user resolves in the review sheet (05D). Concatenating the units
//! reproduces the text byte for byte; no conflict markers are ever produced.

use similar::{Algorithm, ChangeTag, DiffOp, TextDiff, capture_diff_slices};

/// Split into paragraphs; each unit ends after a run of `\n\n+` (the last may not).
pub fn units(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' && bytes.get(i + 1) == Some(&b'\n') {
            let mut end = i;
            while end < bytes.len() && bytes[end] == b'\n' {
                end += 1;
            }
            out.push(&text[start..end]);
            start = end;
            i = end;
        } else {
            i += 1;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// One region of the merge. `merged == None` = conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub base: String,
    pub ours: String,
    pub theirs: String,
    pub merged: Option<String>,
}

impl Region {
    pub fn is_conflict(&self) -> bool {
        self.merged.is_none()
    }
}

/// How to settle conflicting regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    Mine,
    Theirs,
    /// Mine, with the other version added below as a comment block.
    Both,
}

fn matches(base: &[&str], side: &[&str]) -> Vec<Option<usize>> {
    let mut m = vec![None; base.len()];
    for op in capture_diff_slices(Algorithm::Myers, base, side) {
        if let DiffOp::Equal { old_index, new_index, len } = op {
            for d in 0..len {
                m[old_index + d] = Some(new_index + d);
            }
        }
    }
    m
}

/// diff3 over paragraphs.
pub fn merge3(base: &str, ours: &str, theirs: &str) -> Vec<Region> {
    let (b, o, t) = (units(base), units(ours), units(theirs));
    let (mo, mt) = (matches(&b, &o), matches(&b, &t));
    let (mut i, mut j, mut k) = (0, 0, 0);
    let mut out: Vec<Region> = Vec::new();
    let push_stable = |out: &mut Vec<Region>, s: &str| match out.last_mut() {
        Some(r) if !r.is_conflict() && r.base == r.ours && r.base == r.theirs => {
            r.base.push_str(s);
            r.ours.push_str(s);
            r.theirs.push_str(s);
            r.merged.as_mut().expect("clean").push_str(s);
        }
        _ => out.push(Region { base: s.into(), ours: s.into(), theirs: s.into(), merged: Some(s.into()) }),
    };
    loop {
        if i < b.len() && mo[i] == Some(j) && mt[i] == Some(k) {
            push_stable(&mut out, b[i]);
            i += 1;
            j += 1;
            k += 1;
            continue;
        }
        if i >= b.len() && j >= o.len() && k >= t.len() {
            break;
        }
        // Next base unit that both sides still contain (a sync point).
        let mut sync = (b.len(), o.len(), t.len());
        for i2 in i..b.len() {
            if let (Some(j2), Some(k2)) = (mo[i2], mt[i2])
                && j2 >= j
                && k2 >= k
            {
                sync = (i2, j2, k2);
                break;
            }
        }
        let base_s = b[i..sync.0].concat();
        let ours_s = o[j..sync.1].concat();
        let theirs_s = t[k..sync.2].concat();
        let merged = if ours_s == base_s {
            Some(theirs_s.clone())
        } else if theirs_s == base_s || ours_s == theirs_s {
            Some(ours_s.clone())
        } else {
            None
        };
        out.push(Region { base: base_s, ours: ours_s, theirs: theirs_s, merged });
        (i, j, k) = sync;
    }
    out
}

pub fn is_clean(regions: &[Region]) -> bool {
    regions.iter().all(|r| !r.is_conflict())
}

/// Comment syntax for "keep both", by file extension.
fn comment(path: &str, text: &str) -> String {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let header = "Other device's version (kept when syncing)";
    match ext.as_str() {
        "md" | "html" | "svg" | "xml" => format!("<!-- {header}:\n{} -->\n", text.trim_end().replace("-->", "-- >")),
        _ => {
            let prefix = match ext.as_str() {
                "bib" | "tex" => "%",
                "toml" | "yml" | "yaml" | "py" | "sh" => "#",
                _ => "//",
            };
            let mut s = format!("{prefix} {header}:\n");
            for line in text.trim_end_matches('\n').lines() {
                if line.is_empty() {
                    s.push_str(&format!("{prefix}\n"));
                } else {
                    s.push_str(&format!("{prefix} {line}\n"));
                }
            }
            s
        }
    }
}

/// The merged text with every conflicting region settled by `choice`.
pub fn resolve(path: &str, regions: &[Region], choice: Choice) -> String {
    let mut out = String::new();
    for r in regions {
        match (&r.merged, choice) {
            (Some(m), _) => out.push_str(m),
            (None, Choice::Mine) => out.push_str(&r.ours),
            (None, Choice::Theirs) => out.push_str(&r.theirs),
            (None, Choice::Both) => {
                let body = r.ours.trim_end_matches('\n');
                let trailing = &r.ours[body.len()..];
                out.push_str(body);
                if !body.is_empty() {
                    out.push('\n');
                }
                out.push_str(&comment(path, &r.theirs));
                out.push_str(if trailing.is_empty() { "" } else { trailing.strip_prefix('\n').unwrap_or(trailing) });
            }
        }
    }
    out
}

/// Word-level view of one side against the common ancestor: `(text, changed)` runs.
pub fn word_spans(base: &str, side: &str) -> Vec<(String, bool)> {
    let diff = TextDiff::from_words(base, side);
    let mut out: Vec<(String, bool)> = Vec::new();
    for change in diff.iter_all_changes() {
        let changed = match change.tag() {
            ChangeTag::Equal => false,
            ChangeTag::Insert => true,
            ChangeTag::Delete => continue,
        };
        let text = change.value();
        // Whitespace never counts as a change on its own (keeps underlines tidy).
        let changed = changed && !text.trim().is_empty();
        match out.last_mut() {
            Some((t, c)) if *c == changed => t.push_str(text),
            _ => out.push((text.to_string(), changed)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "= Retrieval\n\nFirst paragraph about RAG.\n\nSecond paragraph\nwith two lines.\n\nThird.\n";

    #[test]
    fn units_roundtrip() {
        for t in [BASE, "", "x", "a\n\n\n\nb\n", "\n\nlead\n", "no newline"] {
            assert_eq!(units(t).concat(), t);
        }
        assert_eq!(units(BASE).len(), 4);
    }

    #[test]
    fn different_paragraphs_merge_cleanly() {
        let ours = BASE.replace("First paragraph about RAG.", "First paragraph about RAG and Tessera.");
        let theirs = BASE.replace("Third.", "Third, revised.");
        let r = merge3(BASE, &ours, &theirs);
        assert!(is_clean(&r));
        let merged = resolve("chapters/03.typ", &r, Choice::Mine);
        assert!(merged.contains("RAG and Tessera"));
        assert!(merged.contains("Third, revised."));
    }

    #[test]
    fn same_paragraph_conflicts_and_resolves_without_markers() {
        let ours = BASE.replace("with two lines.", "with two lines, decided per segment.");
        let theirs = BASE.replace("with two lines.", "with two lines, retrieved on demand.");
        let r = merge3(BASE, &ours, &theirs);
        assert!(!is_clean(&r));
        assert_eq!(r.iter().filter(|r| r.is_conflict()).count(), 1);
        assert_eq!(resolve("c.typ", &r, Choice::Mine), ours);
        assert_eq!(resolve("c.typ", &r, Choice::Theirs), theirs);
        let both = resolve("c.typ", &r, Choice::Both);
        assert!(both.contains("decided per segment."));
        assert!(both.contains("// with two lines, retrieved on demand."));
        assert!(!both.contains("<<<<<<<") && !both.contains(">>>>>>>"));
        // The comment sits right after mine and the paragraph break is kept.
        assert!(both.contains("decided per segment.\n// Other device's version (kept when syncing):\n"));
        assert!(both.contains("// with two lines, retrieved on demand.\n\nThird.\n"));
    }

    #[test]
    fn identical_changes_and_one_sided_changes_are_clean() {
        let edit = BASE.replace("Third.", "Third!");
        assert!(is_clean(&merge3(BASE, &edit, &edit)));
        assert_eq!(resolve("x", &merge3(BASE, BASE, &edit), Choice::Mine), edit);
        assert_eq!(resolve("x", &merge3(BASE, &edit, BASE), Choice::Mine), edit);
        // Insertions at different places.
        let ours = format!("{BASE}\nAppendix.\n");
        let theirs = BASE.replace("= Retrieval\n\n", "= Retrieval\n\nIntro.\n\n");
        let r = merge3(BASE, &ours, &theirs);
        assert!(is_clean(&r));
        let m = resolve("x", &r, Choice::Mine);
        assert!(m.contains("Intro.") && m.contains("Appendix."));
    }

    #[test]
    fn word_spans_mark_changes_against_base() {
        let s = word_spans("Tessera decides what to do", "Tessera retrieves on demand what to do");
        let changed: String = s.iter().filter(|(_, c)| *c).map(|(t, _)| t.as_str()).collect();
        assert!(changed.contains("retrieves"));
        assert!(!changed.contains("Tessera"));
        let all: String = s.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(all, "Tessera retrieves on demand what to do");
    }

    #[test]
    fn keep_both_comment_styles() {
        let r = vec![Region { base: "a\n".into(), ours: "b\n".into(), theirs: "c\n".into(), merged: None }];
        assert_eq!(resolve("refs.bib", &r, Choice::Both), "b\n% Other device's version (kept when syncing):\n% c\n");
        assert!(resolve("notes/x.md", &r, Choice::Both).contains("<!-- Other device's version"));
    }
}
