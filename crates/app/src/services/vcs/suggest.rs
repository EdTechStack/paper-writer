//! Suggested version titles (Issue 4 §1.2) and change stats, from
//! `doc_tools::summarize`: new tables/figures/sections, citations, template
//! parts, else "Edited Chapter 3". Falls back to file-level rules when the base
//! text is unavailable (no repository / first commit).

use std::path::Path;

use doc_tools::summarize::{self, FileChange};
use vcs::{ChangeSet, ChangeStatus};

use super::labels::chapter_label;

pub const MAX: usize = 48;

/// Text of `path` at `rev` (`None` = added in the change set).
fn base_text(root: &Path, rev: &str, path: &str, status: ChangeStatus) -> Option<String> {
    match status {
        ChangeStatus::Added => None,
        _ => vcs::file_at(root, rev, path).ok().flatten(),
    }
}

fn target_text(root: &Path, path: &str, status: ChangeStatus) -> Option<String> {
    match status {
        ChangeStatus::Deleted => None,
        _ => std::fs::read_to_string(root.join(path)).ok(),
    }
}

/// `doc_tools::summarize` of the change set against `base` (a commit id/rev).
/// `None` when the base text is not available for any changed file.
pub fn summary(root: &Path, base: &str, set: &ChangeSet) -> Option<summarize::Summary> {
    let mut owned: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    for f in &set.files {
        let b = base_text(root, base, &f.path, f.status);
        let t = target_text(root, &f.path, f.status);
        if b.is_none() && t.is_none() {
            continue;
        }
        owned.push((f.path.clone(), b, t));
    }
    if owned.is_empty() {
        return None;
    }
    let changes: Vec<FileChange<'_>> =
        owned.iter().map(|(p, b, t)| FileChange { path: p, base: b.as_deref(), target: t.as_deref() }).collect();
    let main = std::fs::read_to_string(root.join(main_file(root))).unwrap_or_default();
    let chapters = summarize::chapter_numbers(&main, "");
    Some(summarize::summarize(&changes, &chapters))
}

/// `summarize` of two commits (no working-tree reads): 05B's "Compared with now"
/// uses the current version, not unsaved buffers (those become v25 before a restore).
pub fn summary_between(root: &Path, base: &str, target: &str, scope: &vcs::Scope) -> Option<summarize::Summary> {
    let set = vcs::compare(root, base, target).ok()?;
    let mut owned: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    for f in set.files.iter().filter(|f| scope.contains(&f.path)) {
        let b = match f.status {
            ChangeStatus::Added => None,
            _ => vcs::file_at(root, base, &f.path).ok().flatten(),
        };
        let t = match f.status {
            ChangeStatus::Deleted => None,
            _ => vcs::file_at(root, target, &f.path).ok().flatten(),
        };
        if b.is_none() && t.is_none() {
            continue;
        }
        owned.push((f.path.clone(), b, t));
    }
    if owned.is_empty() {
        return None;
    }
    let changes: Vec<FileChange<'_>> =
        owned.iter().map(|(p, b, t)| FileChange { path: p, base: b.as_deref(), target: t.as_deref() }).collect();
    let main = vcs::file_at(root, target, &main_file(root)).ok().flatten().unwrap_or_default();
    let chapters = summarize::chapter_numbers(&main, "");
    Some(summarize::summarize(&changes, &chapters))
}
/// Entry file of the project (`main.typ`, `main.tex`); "main.typ" when unreadable.
fn main_file(root: &Path) -> String {
    tw_core::project::read_manifest(root).map(|m| m.engine.main).unwrap_or_else(|_| "main.typ".into())
}

fn first_heading(root: &Path, path: &str) -> Option<String> {
    let text = std::fs::read_to_string(root.join(path)).ok()?;
    let lang = doc_tools::Lang::of_path(path).unwrap_or(doc_tools::Lang::Typst);
    doc_tools::headings(lang, &text).into_iter().next().map(|h| h.text)
}

pub fn truncate(s: String) -> String {
    if s.chars().count() <= MAX {
        return s;
    }
    let mut t: String = s.chars().take(MAX - 1).collect();
    t = t.trim_end().to_string();
    t.push('…');
    t
}

pub fn title(root: &Path, base: Option<&str>, set: &ChangeSet) -> String {
    if let Some(base) = base
        && let Some(s) = summary(root, base, set)
        && !s.title.is_empty()
    {
        return truncate(s.title);
    }
    fallback(root, set)
}

/// File-level rules (no base text): new chapter, references, title page, one/many files.
fn fallback(root: &Path, set: &ChangeSet) -> String {
    let typ: Vec<_> = set.files.iter().filter(|f| doc_tools::Lang::is_prose_path(&f.path)).collect();
    let others: Vec<_> = set.files.iter().filter(|f| !doc_tools::Lang::is_prose_path(&f.path)).collect();
    let s = if let Some(new) = typ.iter().find(|f| f.status == ChangeStatus::Added && f.path.starts_with("chapters/")) {
        let label = chapter_label(root, &new.path);
        match first_heading(root, &new.path) {
            Some(h) if !label.contains('.') => format!("Started {label}: {h}"),
            Some(h) => format!("Started {h}"),
            None => format!("Started {label}"),
        }
    } else if typ.is_empty() && !others.is_empty() && others.iter().all(|f| f.path == "refs.bib") {
        "Updated references".to_string()
    } else if typ.is_empty() && others.iter().any(|f| f.path == tw_core::project::MANIFEST_FILE) {
        "Updated title page".to_string()
    } else if typ.len() == 1 {
        let label = chapter_label(root, &typ[0].path);
        if typ[0].path == main_file(root) { "Edited main document".to_string() } else { format!("Edited {label}") }
    } else if typ.len() > 1 {
        let chapters = typ.iter().filter(|f| f.path.starts_with("chapters/")).count();
        if chapters > 1 { format!("Edited {chapters} chapters") } else { format!("Edited {} files", typ.len()) }
    } else {
        "Updated project files".to_string()
    };
    truncate(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vcs::FileChange;

    #[test]
    fn truncates_to_48() {
        let t = truncate("x".repeat(60));
        assert_eq!(t.chars().count(), 48);
        assert!(t.ends_with('…'));
        assert_eq!(truncate("Edited Chapter 3".into()), "Edited Chapter 3");
    }

    fn project(main: &str, kind: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let latex = if kind == "latex" {
            "\n[engine.latex]\ncompiler = \"pdflatex\"\nbibliography = \"bibtex\"\nshell_escape = false\n"
        } else {
            ""
        };
        std::fs::write(
            dir.path().join("thesis.toml"),
            format!(
                "schema = 1\nid = \"01JC8ZK6Q3MZ2T5YH0A1B2C3D4\"\ntitle = \"Test\"\nkind = \"paper\"\nstatus = \"writing\"\nlanguage = \"en\"\ncreated = 2026-10-01T09:12:00Z\n\n[engine]\nkind = \"{kind}\"\nversion = \"0\"\nmain = \"{main}\"\n{latex}\n[template]\nid = \"custom\"\nversion = \"0\"\n\n[outline]\nchapters = []\n"
            ),
        )
        .unwrap();
        std::fs::write(dir.path().join(main), "text\n").unwrap();
        dir
    }

    fn one(path: &str) -> ChangeSet {
        ChangeSet {
            files: vec![FileChange { path: path.into(), status: ChangeStatus::Modified, words: Default::default() }],
            words: Default::default(),
        }
    }

    #[test]
    fn file_rules_compare_the_project_main_file() {
        let typ = project("main.typ", "typst");
        assert_eq!(fallback(typ.path(), &one("main.typ")), "Edited main document");
        assert_eq!(fallback(typ.path(), &one("notes.typ")), "Edited notes.typ");

        let tex = project("main.tex", "latex");
        assert_eq!(fallback(tex.path(), &one("main.tex")), "Edited main document");
        assert_eq!(fallback(tex.path(), &one("settings.tex")), "Edited settings.tex");
    }
}
