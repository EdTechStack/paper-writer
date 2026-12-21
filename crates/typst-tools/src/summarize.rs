//! Version titles and change stats (Issue 4 §1.2): what changed between two states of
//! a project, from the sources alone (no engine).
//!
//! Title rules, first match wins, ≤ [`MAX_TITLE`] chars:
//! 1. a new table/figure → "Drafted Table 3.1 and §3.1" (the section it is in)
//! 2. a new chapter file → "Started Chapter 4: Evaluation"
//! 3. only citations changed → "Added 2 citations to Chapter 3"
//! 4. most changed words in one section → "Revised §3.1 Sequence vs. token"
//! 5. only the template settings, abstract or acknowledgements → "Updated title page"
//! 6. only document parts (`front-matter`, `parts-before`, `parts-after`) → "Updated document parts"
//! 7. fallback → "Edited Chapter 3" / "Edited Chapters 3 and 4" / "Edited refs.bib"
//!
//! (Rules 2 and 3 are checked before "mostly one section" because a new chapter or a
//! citations-only change would otherwise always read as "Revised §…".)

use std::collections::HashMap;

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};
use typst_syntax::{LinkedNode, SyntaxKind, ast};

use crate::diffmark::truncate;

pub const MAX_TITLE: usize = 48;

/// Trim a subject to [`MAX_TITLE`] characters with an ellipsis.
pub fn fit(s: &str) -> String {
    crate::diffmark::truncate(s, MAX_TITLE)
}

/// One changed file (project-relative path; `None` = absent on that side).
#[derive(Debug, Clone, Copy)]
pub struct FileChange<'a> {
    pub path: &'a str,
    pub base: Option<&'a str>,
    pub target: Option<&'a str>,
}

/// Word and block deltas (target relative to base).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub words_added: u32,
    pub words_removed: u32,
    pub tables_added: u32,
    pub tables_removed: u32,
    pub figures_added: u32,
    pub figures_removed: u32,
    pub equations_added: u32,
    pub equations_removed: u32,
    pub citations_added: u32,
    pub citations_removed: u32,
    pub headings_added: u32,
    pub headings_removed: u32,
}

impl std::ops::AddAssign for Stats {
    fn add_assign(&mut self, o: Self) {
        self.words_added += o.words_added;
        self.words_removed += o.words_removed;
        self.tables_added += o.tables_added;
        self.tables_removed += o.tables_removed;
        self.figures_added += o.figures_added;
        self.figures_removed += o.figures_removed;
        self.equations_added += o.equations_added;
        self.equations_removed += o.equations_removed;
        self.citations_added += o.citations_added;
        self.citations_removed += o.citations_removed;
        self.headings_added += o.headings_added;
        self.headings_removed += o.headings_removed;
    }
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl Stats {
    fn block_items(&self) -> [(u32, u32, &'static str, &'static str); 4] {
        [
            (self.tables_added, self.tables_removed, "table", "tables"),
            (self.figures_added, self.figures_removed, "figure", "figures"),
            (self.equations_added, self.equations_removed, "equation", "equations"),
            (self.citations_added, self.citations_removed, "citation", "citations"),
        ]
    }

    /// 05A pill: "1 table · 2 citations added", "1 figure removed",
    /// "1 table added · 1 figure removed" ("" when only words changed).
    pub fn blocks_text(&self) -> String {
        let items = self.block_items();
        let added: Vec<String> = items.iter().filter(|i| i.0 > 0).map(|i| plural(i.0, i.2, i.3)).collect();
        let removed: Vec<String> = items.iter().filter(|i| i.1 > 0).map(|i| plural(i.1, i.2, i.3)).collect();
        let mut parts = Vec::new();
        if !added.is_empty() {
            parts.push(format!("{} added", added.join(" · ")));
        }
        if !removed.is_empty() {
            parts.push(format!("{} removed", removed.join(" · ")));
        }
        parts.join(" · ")
    }

    /// 05B "Compared with now" (base = now, target = the version to restore):
    /// "−412 words · −1 table · −2 citations". Words: the larger side's sign; blocks:
    /// net change.
    pub fn compared_text(&self) -> String {
        let mut parts = Vec::new();
        if self.words_removed > 0 || self.words_added > 0 {
            parts.push(if self.words_removed >= self.words_added {
                format!("−{}", plural(self.words_removed, "word", "words"))
            } else {
                format!("+{}", plural(self.words_added, "word", "words"))
            });
        }
        for (a, r, one, many) in self.block_items() {
            let net = a as i64 - r as i64;
            if net != 0 {
                let sign = if net < 0 { "−" } else { "+" };
                parts.push(format!("{sign}{}", plural(net.unsigned_abs() as u32, one, many)));
            }
        }
        if parts.is_empty() { "No differences in the text".into() } else { parts.join(" · ") }
    }
}

/// Prose words of a file (same rule as [`crate::count_words`]).
fn prose_words(text: &str) -> Vec<String> {
    let root = typst_syntax::parse(text);
    let mut prose = String::with_capacity(text.len() / 2);
    crate::text::collect_prose(&root, &mut prose);
    // Compared without surrounding punctuation: "problem." == "problem" + "@key" + ".".
    prose
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
        .collect()
}

/// Words inserted / deleted between two versions of a file (word-level diff of the
/// prose, so moving text counts, unlike a difference of counts).
pub fn word_delta(base: &str, target: &str) -> (u32, u32) {
    let (a, b) = (prose_words(base), prose_words(target));
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(250);
    let mut added = 0;
    let mut removed = 0;
    for op in capture_diff_slices_deadline(Algorithm::Myers, &a, &b, Some(deadline)) {
        match op {
            DiffOp::Equal { .. } => {}
            DiffOp::Delete { old_len, .. } => removed += old_len,
            DiffOp::Insert { new_len, .. } => added += new_len,
            DiffOp::Replace { old_len, new_len, .. } => {
                removed += old_len;
                added += new_len;
            }
        }
    }
    (added as u32, removed as u32)
}

/// A `#figure(…)` (or bare `#table(…)`): kind + identity (label, else caption).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FigureId {
    table: bool,
    key: String,
    /// Byte offset in its file.
    offset: usize,
}

fn figures(text: &str) -> Vec<FigureId> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    walk(&LinkedNode::new(&root), &mut |n| {
        if n.kind() != SyntaxKind::FuncCall {
            return true;
        }
        let name = n.children().next().map(|c| c.leaf_text().to_string()).unwrap_or_default();
        if name != "figure" {
            return true;
        }
        let src = n.get().full_text().to_string();
        let table = figure_is_table(n);
        let label = following_label(n);
        let caption = crate::diffmark::caption_of(&src).unwrap_or_default();
        let key = label.unwrap_or_else(|| if caption.is_empty() { crate::text::plain_text(n.get()) } else { caption });
        out.push(FigureId { table, key, offset: n.offset() });
        false
    });
    out
}

fn figure_is_table(n: &LinkedNode) -> bool {
    let Some(args) = n.children().find(|c| c.kind() == SyntaxKind::Args) else { return false };
    for a in args.children() {
        match a.kind() {
            SyntaxKind::FuncCall => {
                if a.children().next().is_some_and(|c| c.leaf_text() == "table") {
                    return true;
                }
            }
            SyntaxKind::Named => {
                if let Some(named) = a.cast::<ast::Named>()
                    && named.name().as_str() == "kind"
                    && a.get().full_text().to_string().contains("table")
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// `<label>` right after `node` (markup: `#figure(…) <x>`).
fn following_label(n: &LinkedNode) -> Option<String> {
    // The call sits under the markup next to its `#`; the label is a later sibling.
    let mut s = n.next_sibling_with_trivia();
    while let Some(x) = s {
        match x.kind() {
            SyntaxKind::Space if !x.leaf_text().contains('\n') => s = x.next_sibling_with_trivia(),
            SyntaxKind::Label => return x.cast::<ast::Label>().map(|l| l.get().to_string()),
            _ => return None,
        }
    }
    None
}

fn display_equations(text: &str) -> Vec<String> {
    let root = typst_syntax::parse(text);
    let mut out = Vec::new();
    walk(&LinkedNode::new(&root), &mut |n| {
        if n.kind() == SyntaxKind::Equation {
            if n.cast::<ast::Equation>().is_some_and(|e| e.block()) {
                out.push(n.get().full_text().to_string().split_whitespace().collect::<Vec<_>>().join(" "));
            }
            return false;
        }
        true
    });
    out
}

/// Citation keys (multiset): `@key` / `#cite(<key>)`, without label refs (`@tab:x`,
/// labels defined in the same file).
fn citation_keys(text: &str) -> Vec<String> {
    let defined: std::collections::HashSet<String> = crate::labels(text).into_iter().map(|l| l.name).collect();
    crate::scan_citations(text)
        .into_iter()
        .map(|c| c.key)
        .filter(|k| !k.contains(':') && !defined.contains(k))
        .collect()
}

fn walk<'a>(node: &LinkedNode<'a>, f: &mut impl FnMut(&LinkedNode<'a>) -> bool) {
    if !f(node) {
        return;
    }
    for child in node.children() {
        walk(&child, f);
    }
}

/// Multiset difference counts: (in b not in a, in a not in b).
fn multiset_delta<T: std::hash::Hash + Eq>(
    a: impl IntoIterator<Item = T>,
    b: impl IntoIterator<Item = T>,
) -> (u32, u32) {
    let mut counts: HashMap<T, i64> = HashMap::new();
    for x in a {
        *counts.entry(x).or_default() -= 1;
    }
    for x in b {
        *counts.entry(x).or_default() += 1;
    }
    let added = counts.values().filter(|v| **v > 0).sum::<i64>() as u32;
    let removed = (-counts.values().filter(|v| **v < 0).sum::<i64>()) as u32;
    (added, removed)
}

/// Stats of one file (`.typ`: words + blocks; other files: nothing).
pub fn file_stats(path: &str, base: Option<&str>, target: Option<&str>) -> Stats {
    if !path.ends_with(".typ") {
        return Stats::default();
    }
    let (b, t) = (base.unwrap_or(""), target.unwrap_or(""));
    if b == t {
        return Stats::default();
    }
    let (words_added, words_removed) = word_delta(b, t);
    let figs =
        |s: &str, table: bool| figures(s).into_iter().filter(|f| f.table == table).map(|f| f.key).collect::<Vec<_>>();
    let (tables_added, tables_removed) = multiset_delta(figs(b, true), figs(t, true));
    let (figures_added, figures_removed) = multiset_delta(figs(b, false), figs(t, false));
    let (equations_added, equations_removed) = multiset_delta(display_equations(b), display_equations(t));
    let (citations_added, citations_removed) = multiset_delta(citation_keys(b), citation_keys(t));
    let heads = |s: &str| crate::headings(s).into_iter().map(|h| (h.level, h.text)).collect::<Vec<_>>();
    let (headings_added, headings_removed) = multiset_delta(heads(b), heads(t));
    Stats {
        words_added,
        words_removed,
        tables_added,
        tables_removed,
        figures_added,
        figures_removed,
        equations_added,
        equations_removed,
        citations_added,
        citations_removed,
        headings_added,
        headings_removed,
    }
}

/// Chapter number (1-based include order) of every file `#include`d by `main`.
/// Paths are resolved relative to `main_dir` ("" for a root-level `main.typ`).
pub fn chapter_numbers(main: &str, main_dir: &str) -> HashMap<String, u32> {
    crate::includes(main)
        .into_iter()
        .enumerate()
        .map(|(i, inc)| {
            let p =
                if main_dir.is_empty() { inc.path } else { format!("{}/{}", main_dir.trim_end_matches('/'), inc.path) };
            (p.trim_start_matches("./").to_string(), i as u32 + 1)
        })
        .collect()
}

/// "Chapter 3" for chapter files, else the file name.
pub fn file_label(path: &str, chapters: &HashMap<String, u32>) -> String {
    match chapters.get(path) {
        Some(n) => format!("Chapter {n}"),
        None => path.rsplit('/').next().unwrap_or(path).to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Suggested version title (≤ [`MAX_TITLE`] chars).
    pub title: String,
    pub stats: Stats,
    /// Changed files (project-relative).
    pub files: Vec<String>,
}

/// Section (level-2 heading) numbering of a chapter file: (start offset, "3.1", title).
fn sections(text: &str, chapter: u32) -> Vec<(usize, String, String)> {
    let mut k = 0;
    crate::headings(text)
        .into_iter()
        .filter(|h| h.level == 2)
        .map(|h| {
            k += 1;
            (h.range.start, format!("{chapter}.{k}"), h.text)
        })
        .collect()
}

fn section_at(secs: &[(usize, String, String)], offset: usize) -> Option<&(usize, String, String)> {
    secs.iter().rev().find(|s| s.0 <= offset)
}

const TEMPLATE_FILES: &[&str] = &["template.typ", "abstract.typ", "abstract-de.typ", "acknowledgements.typ"];
const MANIFEST: &str = "thesis.toml";

/// The `front-matter: (…)`, `parts-before: …`, `parts-after: …` entries removed.
fn without_parts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    for key in ["front-matter:", "parts-before:", "parts-after:"] {
        if let Some(i) = rest.find(key) {
            out.push_str(&rest[..i]);
            let after = &rest[i + key.len()..];
            // Skip a balanced (…) value.
            let mut depth = 0i32;
            let mut end = after.len();
            for (j, c) in after.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = j + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            rest = &after[end..];
        }
    }
    out.push_str(rest);
    out
}

/// Suggest a title for the change set (see module docs). `chapters`: from
/// [`chapter_numbers`] of the **target** `main.typ`.
pub fn summarize(changes: &[FileChange], chapters: &HashMap<String, u32>) -> Summary {
    let changes: Vec<&FileChange> = changes.iter().filter(|c| c.base != c.target).collect();
    let mut stats = Stats::default();
    for c in &changes {
        stats += file_stats(c.path, c.base, c.target);
    }
    let files: Vec<String> = changes.iter().map(|c| c.path.to_string()).collect();
    let title = title(&changes, chapters, &stats);
    Summary { title: truncate(&title, MAX_TITLE), stats, files }
}

fn title(changes: &[&FileChange], chapters: &HashMap<String, u32>, stats: &Stats) -> String {
    if changes.is_empty() {
        return "No changes".into();
    }
    let chapter_changes: Vec<(&FileChange, u32)> =
        changes.iter().filter_map(|c| chapters.get(c.path).map(|n| (*c, *n))).collect();

    // 1. New table/figure (+ the section it's in).
    for (c, n) in &chapter_changes {
        let (b, t) = (c.base.unwrap_or(""), c.target.unwrap_or(""));
        let old: Vec<String> = figures(b).into_iter().map(|f| f.key).collect();
        let new = figures(t);
        let mut table_k = 0;
        let mut figure_k = 0;
        for f in &new {
            let k = if f.table {
                table_k += 1;
                table_k
            } else {
                figure_k += 1;
                figure_k
            };
            if !old.contains(&f.key) {
                let what = if f.table { "Table" } else { "Figure" };
                let secs = sections(t, *n);
                return match section_at(&secs, f.offset) {
                    Some((_, num, _)) => format!("Drafted {what} {n}.{k} and §{num}"),
                    None => format!("Drafted {what} {n}.{k}"),
                };
            }
        }
    }

    // 2. New chapter file.
    if let Some((c, n)) = chapter_changes.iter().find(|(c, _)| c.base.is_none() && c.target.is_some()) {
        let t = c.target.unwrap_or("");
        let name = crate::headings(t).into_iter().find(|h| h.level == 1).map(|h| h.text);
        return match name {
            Some(name) if !name.is_empty() => format!("Started Chapter {n}: {name}"),
            _ => format!("Started Chapter {n}"),
        };
    }

    // 3. Citations only.
    let typ: Vec<&&FileChange> = changes.iter().filter(|c| c.path.ends_with(".typ")).collect();
    let bib_only_besides = changes.iter().all(|c| c.path.ends_with(".typ") || c.path.ends_with(".bib"));
    if stats.citations_added > 0 && stats.citations_removed == 0 && bib_only_besides && !typ.is_empty() {
        let prose_same = typ.iter().all(|c| {
            let strip = |s: Option<&str>| prose_words(s.unwrap_or(""));
            strip(c.base) == strip(c.target)
        });
        if prose_same {
            let n = stats.citations_added;
            let where_ = where_label(&typ.iter().map(|c| c.path).collect::<Vec<_>>(), chapters);
            return format!("Added {} to {where_}", plural(n, "citation", "citations"));
        }
    }

    // 4. Most changed words in one section.
    let mut per_section: HashMap<(String, String), u32> = HashMap::new();
    let mut total = 0u32;
    for (c, n) in &chapter_changes {
        let (b, t) = (c.base.unwrap_or(""), c.target.unwrap_or(""));
        let (tsecs, bsecs) = (sections(t, *n), sections(b, *n));
        let diff = similar::TextDiff::configure().algorithm(Algorithm::Myers).diff_lines(b, t);
        let mut old_off = 0usize;
        let mut new_off = 0usize;
        for change in diff.iter_all_changes() {
            let line = change.value();
            let words = crate::count_words(line);
            match change.tag() {
                similar::ChangeTag::Equal => {
                    old_off += line.len();
                    new_off += line.len();
                }
                similar::ChangeTag::Insert => {
                    if let Some((_, num, name)) = section_at(&tsecs, new_off) {
                        *per_section.entry((num.clone(), name.clone())).or_default() += words;
                    }
                    total += words;
                    new_off += line.len();
                }
                similar::ChangeTag::Delete => {
                    if let Some((_, num, name)) = section_at(&bsecs, old_off) {
                        *per_section.entry((num.clone(), name.clone())).or_default() += words;
                    }
                    total += words;
                    old_off += line.len();
                }
            }
        }
    }
    if total > 0
        && let Some(((num, name), w)) = per_section.iter().max_by_key(|(k, w)| (**w, std::cmp::Reverse(k.0.clone())))
        && *w * 10 >= total * 7
    {
        return format!("Revised §{num} {name}");
    }

    // 5./6. Template settings / front matter / parts.
    let is_front = |p: &str| TEMPLATE_FILES.contains(&p) || p == MANIFEST;
    if changes.iter().all(|c| is_front(c.path)) {
        let parts_only = changes.iter().all(|c| {
            c.path == "template.typ" && without_parts(c.base.unwrap_or("")) == without_parts(c.target.unwrap_or(""))
        });
        return if parts_only { "Updated document parts".into() } else { "Updated title page".into() };
    }

    // 7. Fallback.
    let paths: Vec<&str> = changes.iter().map(|c| c.path).collect();
    format!("Edited {}", where_label(&paths, chapters))
}

/// "Chapter 3", "Chapters 3 and 4", "3 chapters", "refs.bib", "3 files".
fn where_label(paths: &[&str], chapters: &HashMap<String, u32>) -> String {
    let mut nums: Vec<u32> = paths.iter().filter_map(|p| chapters.get(*p).copied()).collect();
    nums.sort_unstable();
    nums.dedup();
    let others: Vec<&&str> = paths.iter().filter(|p| !chapters.contains_key(**p)).collect();
    match (nums.as_slice(), others.len()) {
        ([n], 0) => format!("Chapter {n}"),
        ([a, b], 0) => format!("Chapters {a} and {b}"),
        (ns, 0) if !ns.is_empty() => format!("{} chapters", ns.len()),
        ([], 1) => others[0].rsplit('/').next().unwrap_or(others[0]).to_string(),
        ([n], _) => format!("Chapter {n} and {}", plural(others.len() as u32, "file", "files")),
        _ => plural(paths.len() as u32, "file", "files"),
    }
}

// ── Notes and Papers summaries (Issue 4 §3.1) ───────────────────────────────
//
// The same 48-character ceiling as Writing titles. Callers pass what changed in
// the commit (note titles, changed papers, counts); no project files are read here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteStatus {
    Added,
    Edited,
    Deleted,
}

/// One changed note for [`notes_title`].
#[derive(Debug, Clone, Copy)]
pub struct NoteChange<'a> {
    /// Frontmatter title, when known.
    pub title: Option<&'a str>,
    pub status: NoteStatus,
    /// A paper note (`notes/papers/<citekey>.md`, 02A).
    pub paper: bool,
}

fn note_title<'a>(c: &NoteChange<'a>) -> &'a str {
    c.title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("Untitled")
}

/// "New note: Tessera critique", "Edited 3 notes", "Edited paper note: Abernathy et al. 2020"
/// (≤ 48).
pub fn notes_title(changes: &[NoteChange<'_>]) -> String {
    let what = |c: &NoteChange<'_>| if c.paper { "paper note" } else { "note" };
    let title = match changes {
        [one] if one.status == NoteStatus::Added => format!("New {}: {}", what(one), note_title(one)),
        [one] if one.status == NoteStatus::Deleted => format!("Deleted {}: {}", what(one), note_title(one)),
        // Spec §3.1: "Edited <title>" for a note, "Edited paper note: <ref>" for a paper note.
        [one] if one.status == NoteStatus::Edited && one.paper => format!("Edited paper note: {}", note_title(one)),
        [one] if one.status == NoteStatus::Edited => format!("Edited {}", note_title(one)),
        many if many.iter().all(|c| c.paper) => format!("Edited {} paper notes", many.len()),
        many => format!("Edited {} notes", many.len()),
    };
    truncate(&title, MAX_TITLE)
}

/// What changed in the paper library (for [`papers_title`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct PapersChange<'a> {
    pub added: u32,
    pub removed: u32,
    /// Short references of annotated papers ("Abernathy et al. 2020").
    pub annotated: &'a [&'a str],
    /// Short references whose paper note changed.
    pub note_edited: &'a [&'a str],
    pub collections: bool,
}

/// "Annotated Abernathy et al. 2020", "Added 2 papers", "Updated collections" (≤ 48).
pub fn papers_title(change: &PapersChange<'_>) -> String {
    let title = match change {
        PapersChange { annotated, .. } if annotated.len() == 1 => format!("Annotated {}", annotated[0]),
        PapersChange { annotated, .. } if annotated.len() > 1 => {
            format!("Annotated {} + {} papers", annotated[0], annotated.len() - 1)
        }
        PapersChange { note_edited, .. } if note_edited.len() == 1 => {
            format!("Edited paper note: {}", note_edited[0])
        }
        PapersChange { note_edited, .. } if note_edited.len() > 1 => {
            format!("Edited {} paper notes", note_edited.len())
        }
        PapersChange { added, removed: 0, .. } if *added > 0 => format!("Added {}", plural(*added, "paper", "papers")),
        PapersChange { removed, added: 0, .. } if *removed > 0 => {
            format!("Removed {}", plural(*removed, "paper", "papers"))
        }
        PapersChange { collections: true, .. } => "Updated collections".into(),
        _ => "Updated library".into(),
    };
    truncate(&title, MAX_TITLE)
}

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn notes_titles_follow_the_change() {
        let added = [NoteChange { title: Some("Tessera critique"), status: NoteStatus::Added, paper: false }];
        assert_eq!(notes_title(&added), "New note: Tessera critique");
        let edited = [NoteChange { title: Some("Meeting with Prof. Weber"), status: NoteStatus::Edited, paper: false }];
        assert_eq!(notes_title(&edited), "Edited Meeting with Prof. Weber");
        let deleted = [NoteChange { title: Some("Old idea"), status: NoteStatus::Deleted, paper: false }];
        assert_eq!(notes_title(&deleted), "Deleted note: Old idea");
        let many: Vec<_> =
            (0..3).map(|_| NoteChange { title: None, status: NoteStatus::Edited, paper: false }).collect();
        assert_eq!(notes_title(&many), "Edited 3 notes");
        let paper = [NoteChange { title: Some("Abernathy et al. 2020"), status: NoteStatus::Edited, paper: true }];
        assert_eq!(notes_title(&paper), "Edited paper note: Abernathy et al. 2020");
        let papers: Vec<_> =
            (0..2).map(|_| NoteChange { title: None, status: NoteStatus::Edited, paper: true }).collect();
        assert_eq!(notes_title(&papers), "Edited 2 paper notes");
    }

    #[test]
    fn papers_titles_follow_the_change() {
        let one = [["Abernathy et al. 2020"].as_slice()];
        assert_eq!(
            papers_title(&PapersChange { annotated: one[0], ..Default::default() }),
            "Annotated Abernathy et al. 2020"
        );
        let two = ["Abernathy et al. 2020", "Corrigan et al. 2024"];
        assert_eq!(
            papers_title(&PapersChange { annotated: &two, ..Default::default() }),
            "Annotated Abernathy et al. 2020 + 1 papers"
        );
        assert_eq!(papers_title(&PapersChange { added: 2, ..Default::default() }), "Added 2 papers");
        assert_eq!(papers_title(&PapersChange { removed: 1, ..Default::default() }), "Removed 1 paper");
        assert_eq!(papers_title(&PapersChange { collections: true, ..Default::default() }), "Updated collections");
        assert!(
            papers_title(&PapersChange {
                annotated: &["A very long paper reference that does not fit at all"],
                ..Default::default()
            })
            .chars()
            .count()
                <= MAX_TITLE
        );
    }
}
