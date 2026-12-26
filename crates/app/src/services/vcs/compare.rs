//! History comparisons for Notes (05F) and Papers (05G/05H): changed note files
//! with a word-level markdown diff, and changed papers with added/removed/edited
//! highlights and margin notes. All reads go through git (two revisions), so the
//! working tree is never touched.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use library::model::{Highlight, PaperFile};
use notes::NoteFile;
use similar::{ChangeTag, TextDiff};
use tw_core::{AppResult, ProjectId};

use crate::commands::history::{
    CompareStatus, DiffSpanDto, DiffSpanKind, HighlightChangeDto, MarginNoteChangeDto, NoteChangeDto, NotesCompareDto,
    PaperChangeDto, PapersCompareDto,
};
use crate::services::blocking;
use crate::services::diff::git;
use crate::state::AppState;

fn spans(old: &str, new: &str) -> Vec<DiffSpanDto> {
    let a = tokens(old);
    let b = tokens(new);
    let ar: Vec<&str> = a.iter().map(String::as_str).collect();
    let br: Vec<&str> = b.iter().map(String::as_str).collect();
    let diff = TextDiff::from_slices(&ar, &br);
    let mut out: Vec<DiffSpanDto> = Vec::new();
    let mut push = |kind, text: &str| match out.last_mut() {
        Some(last) if last.kind == kind => last.text.push_str(text),
        _ => out.push(DiffSpanDto { kind, text: text.to_string() }),
    };
    for change in diff.iter_all_changes() {
        let kind = match change.tag() {
            ChangeTag::Equal => DiffSpanKind::Equal,
            ChangeTag::Insert => DiffSpanKind::Insert,
            ChangeTag::Delete => DiffSpanKind::Delete,
        };
        let text = change.value();
        if !text.is_empty() {
            push(kind, text);
        }
    }
    out
}

/// Words, whitespace runs and single punctuation marks, so the diff keeps the
/// markdown line structure exactly.
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut word = false;
    for c in s.chars() {
        let is_word = c.is_alphanumeric() || matches!(c, '\'' | '’' | '_' | '-' | '@' | '[' | ']' | '#');
        let is_space = c.is_whitespace();
        if is_word == word && (is_word || is_space) {
            cur.push(c);
            continue;
        }
        if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        word = is_word;
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn status_of(s: crate::commands::diff::DiffFileStatus) -> CompareStatus {
    match s {
        crate::commands::diff::DiffFileStatus::Added => CompareStatus::Added,
        crate::commands::diff::DiffFileStatus::Modified => CompareStatus::Modified,
        crate::commands::diff::DiffFileStatus::Deleted => CompareStatus::Removed,
    }
}

fn parsed_note(text: Option<&str>) -> Option<NoteFile> {
    NoteFile::parse(text?).ok()
}

fn note_title(path: &str, base: Option<&NoteFile>, target: Option<&NoteFile>) -> String {
    target
        .or(base)
        .map(|n| n.meta.title.clone())
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".md").to_string())
}

fn kind_label(k: notes::NoteKind) -> String {
    match k {
        notes::NoteKind::Idea => "Idea",
        notes::NoteKind::Supervisor => "Supervisor",
        notes::NoteKind::Paper => "Paper",
        notes::NoteKind::General => "Note",
    }
    .into()
}

fn meta_changed(base: Option<&NoteFile>, target: Option<&NoteFile>) -> bool {
    match (base, target) {
        (Some(a), Some(b)) => {
            a.meta.title != b.meta.title
                || a.meta.kind != b.meta.kind
                || a.meta.paper != b.meta.paper
                || a.meta.page != b.meta.page
                || a.meta.pinned != b.meta.pinned
                || a.meta.tags != b.meta.tags
                || a.meta.links != b.meta.links
        }
        _ => false,
    }
}

pub(crate) fn notes_compare_blocking(
    root: &Path,
    base: &str,
    target: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> AppResult<NotesCompareDto> {
    let repo = git::open(root)?;
    let (b, t) = (git::resolve(root, base)?, git::resolve(root, target)?);
    let edited = vcs::entry_of(root, target)?.time;
    let mut notes = Vec::new();
    for (path, st) in git::changed_files(&repo, b, t)? {
        if !path.starts_with("notes/") || !path.ends_with(".md") {
            continue;
        }
        let before = git::read_text(&repo, root, b, &path)?;
        let after = git::read_text(&repo, root, t, &path)?;
        let nb = parsed_note(before.as_deref());
        let nt = parsed_note(after.as_deref());
        let old = nb.as_ref().map(|n| n.body.as_str()).unwrap_or_default();
        let new = nt.as_ref().map(|n| n.body.as_str()).unwrap_or_default();
        let meta = nt.as_ref().or(nb.as_ref());
        let paper = meta.and_then(|n| n.meta.paper.as_deref()).and_then(|key| {
            git::read_text(&repo, root, t, &PaperFile::rel_path(key))
                .ok()
                .flatten()
                .and_then(|text| PaperFile::parse(&text).ok())
        });
        notes.push(note_dto(
            &path,
            st,
            old,
            new,
            nb.as_ref(),
            nt.as_ref(),
            paper.as_ref(),
            meta.and_then(|n| n.meta.page),
            crate::services::vcs::labels::edited_label(edited, now),
        ));
    }
    notes.sort_by_key(|n| match n.status {
        CompareStatus::Added => 0,
        CompareStatus::Modified => 1,
        CompareStatus::Removed => 2,
        CompareStatus::Unchanged => 3,
    });
    let words_added = notes.iter().map(|n| n.words_added).sum();
    let words_removed = notes.iter().map(|n| n.words_removed).sum();
    let links_added = notes.iter().filter(|n| n.status == CompareStatus::Added).map(|n| n.links).sum::<u32>()
        + notes.iter().filter(|n| n.status == CompareStatus::Modified).filter(|n| n.links > 0).count() as u32;
    let linked = notes.iter().filter(|n| n.links > 0).count();
    let summary = if linked > 0 {
        format!("{} · {} linked to Ch 3", plural(notes.len() as u32, "note", "notes"), linked)
    } else {
        plural(notes.len() as u32, "note", "notes")
    };
    Ok(NotesCompareDto { notes, words_added, words_removed, summary, links_added })
}

#[allow(clippy::too_many_arguments)]
fn note_dto(
    path: &str,
    st: crate::commands::diff::DiffFileStatus,
    old_body: &str,
    new_body: &str,
    base: Option<&NoteFile>,
    target: Option<&NoteFile>,
    paper: Option<&PaperFile>,
    page: Option<u32>,
    edited_label: String,
) -> NoteChangeDto {
    let meta = target.or(base);
    let words = vcs::word_delta(path, old_body, new_body);
    let links = meta.map(|n| n.meta.links.len() as u32).unwrap_or(0);
    NoteChangeDto {
        path: path.into(),
        title: note_title(path, base, target),
        status: status_of(st),
        words_added: words.added,
        words_removed: words.removed,
        base_body: old_body.into(),
        target_body: new_body.into(),
        spans: spans(old_body, new_body),
        paper: meta.and_then(|n| n.meta.paper.clone()),
        paper_title: paper.map(|p| p.title.clone()),
        paper_authors: paper.map(|p| library::dto::authors_etal(&p.authors)).filter(|s| !s.is_empty()),
        paper_year: paper.and_then(|p| p.year),
        paper_page: page,
        edited_label,
        kind: kind_label(meta.map(|n| n.meta.kind).unwrap_or_default()),
        pinned: meta.is_some_and(|n| n.meta.pinned),
        links,
        meta_changed: meta_changed(base, target),
    }
}

pub async fn notes_compare(
    state: &AppState,
    id: ProjectId,
    base: String,
    target: String,
) -> AppResult<NotesCompareDto> {
    let root = state.store.require_project(id)?.path;
    let now = state.now();
    blocking(move || notes_compare_blocking(&root, &base, &target, now)).await
}

fn collection_names(root: &Path) -> BTreeMap<String, String> {
    library::LibraryService::new(root)
        .collections()
        .map(|defs| defs.into_iter().map(|c| (c.id, c.name)).collect())
        .unwrap_or_default()
}

fn paper_from_text(text: Option<&str>) -> Option<PaperFile> {
    PaperFile::parse(text?).ok()
}

fn hl_note_count(p: &PaperFile) -> u32 {
    p.highlights.iter().filter(|h| h.note.as_deref().is_some_and(|n| !n.trim().is_empty())).count() as u32
}

fn hl_semantic(h: &Highlight) -> (&str, &str, u32, library::model::HighlightColor, library::model::HighlightKind) {
    (&h.text, h.note.as_deref().unwrap_or(""), h.page, h.color, h.kind)
}

fn highlight_dto(status: CompareStatus, h: &Highlight, spans: Vec<DiffSpanDto>) -> HighlightChangeDto {
    HighlightChangeDto {
        status,
        id: h.id.clone(),
        color: h.color,
        kind: h.kind,
        page: h.page,
        quote: h.text.clone(),
        spans,
        section: h.section.clone(),
        note: h.note.clone(),
        rects: h.rects.iter().map(|r| pdf::model::Rect { x0: r[0], y0: r[1], x1: r[2], y1: r[3] }).collect(),
    }
}

fn margin_note_dto(status: CompareStatus, h: &Highlight, old: Option<&str>, new: Option<&str>) -> MarginNoteChangeDto {
    MarginNoteChangeDto {
        status,
        highlight_id: h.id.clone(),
        page: h.page,
        quote: h.text.clone(),
        old_note: old.map(str::to_string),
        new_note: new.map(str::to_string),
        spans: spans(old.unwrap_or(""), new.unwrap_or("")),
    }
}

#[allow(clippy::too_many_lines)]
fn paper_change(
    citekey: &str,
    base: Option<&PaperFile>,
    target: Option<&PaperFile>,
    collections: &BTreeMap<String, String>,
) -> PaperChangeDto {
    let paper = target.or(base).expect("added, removed or edited paper");
    let status = match (base, target) {
        (None, Some(_)) => CompareStatus::Added,
        (Some(_), None) => CompareStatus::Removed,
        _ => CompareStatus::Modified,
    };
    let bh: HashMap<&str, &Highlight> =
        base.map(|p| p.highlights.iter().map(|h| (h.id.as_str(), h)).collect()).unwrap_or_default();
    let th: HashMap<&str, &Highlight> =
        target.map(|p| p.highlights.iter().map(|h| (h.id.as_str(), h)).collect()).unwrap_or_default();
    let ids: HashSet<&str> = bh.keys().chain(th.keys()).copied().collect();
    let mut highlights = Vec::new();
    let mut margin_notes = Vec::new();
    let mut edited_ids: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| match (bh.get(id), th.get(id)) {
            (Some(a), Some(b)) => hl_semantic(a) != hl_semantic(b),
            _ => false,
        })
        .collect();
    edited_ids.sort();
    for id in edited_ids {
        let (Some(a), Some(b)) = (bh.get(id), th.get(id)) else { continue };
        highlights.push(highlight_dto(CompareStatus::Modified, b, spans(&a.text, &b.text)));
        if a.note.as_deref() != b.note.as_deref() {
            let status = match (a.note.as_deref(), b.note.as_deref()) {
                (None, Some(_)) => CompareStatus::Added,
                (Some(_), None) => CompareStatus::Removed,
                _ => CompareStatus::Modified,
            };
            margin_notes.push(margin_note_dto(status, b, a.note.as_deref(), b.note.as_deref()));
        }
    }
    let mut added_ids: Vec<&str> = th.keys().copied().filter(|id| !bh.contains_key(id)).collect();
    added_ids.sort();
    for id in added_ids {
        let Some(h) = th.get(id) else { continue };
        highlights.push(highlight_dto(
            CompareStatus::Added,
            h,
            vec![DiffSpanDto { kind: DiffSpanKind::Equal, text: h.text.clone() }],
        ));
        if let Some(note) = h.note.as_deref().filter(|n| !n.trim().is_empty()) {
            margin_notes.push(margin_note_dto(CompareStatus::Added, h, None, Some(note)));
        }
    }
    let mut removed_ids: Vec<&str> = bh.keys().copied().filter(|id| !th.contains_key(id)).collect();
    removed_ids.sort();
    for id in removed_ids {
        let Some(h) = bh.get(id) else { continue };
        highlights.push(highlight_dto(
            CompareStatus::Removed,
            h,
            vec![DiffSpanDto { kind: DiffSpanKind::Equal, text: h.text.clone() }],
        ));
        if let Some(note) = h.note.as_deref().filter(|n| !n.trim().is_empty()) {
            margin_notes.push(margin_note_dto(CompareStatus::Removed, h, Some(note), None));
        }
    }
    // Context for 05H: every highlight on the page, including unchanged ones.
    let mut all_highlights: Vec<HighlightChangeDto> = target
        .map(|p| {
            p.highlights
                .iter()
                .map(|h| {
                    let status = match bh.get(h.id.as_str()) {
                        Some(a) if hl_semantic(a) != hl_semantic(h) => CompareStatus::Modified,
                        Some(_) => CompareStatus::Unchanged,
                        None => CompareStatus::Added,
                    };
                    highlight_dto(status, h, vec![DiffSpanDto { kind: DiffSpanKind::Equal, text: h.text.clone() }])
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(p) = base {
        all_highlights.extend(p.highlights.iter().filter(|h| !th.contains_key(h.id.as_str())).map(|h| {
            highlight_dto(
                CompareStatus::Removed,
                h,
                vec![DiffSpanDto { kind: DiffSpanKind::Equal, text: h.text.clone() }],
            )
        }));
    }
    all_highlights.sort_by(|a, b| {
        a.page.cmp(&b.page).then_with(|| {
            let y = |h: &HighlightChangeDto| h.rects.first().map(|r| r.y0).unwrap_or(0.0);
            y(a).total_cmp(&y(b))
        })
    });
    margin_notes.sort_by_key(|n| (n.page, n.highlight_id.clone()));
    // 05H opens on the first *new* change (05H shows the NEW highlight's page),
    // then edited, then a removed-only change.
    let first_change_page = highlights
        .iter()
        .find(|h| h.status == CompareStatus::Added)
        .or_else(|| highlights.iter().find(|h| h.status == CompareStatus::Modified))
        .or_else(|| highlights.first())
        .map(|h| h.page)
        .or_else(|| margin_notes.iter().find(|n| n.status == CompareStatus::Added).map(|n| n.page))
        .unwrap_or(0);
    let named: Vec<String> =
        paper.collections.iter().map(|c| collections.get(c).cloned().unwrap_or_else(|| c.clone())).collect();
    PaperChangeDto {
        citekey: citekey.into(),
        file: PaperFile::rel_path(citekey),
        title: paper.title.clone(),
        authors: library::dto::authors_etal(&paper.authors),
        year: paper.year,
        venue: paper.venue.clone(),
        status,
        collections: named,
        highlight_count: paper.highlights.len() as u32,
        note_count: hl_note_count(paper),
        highlights,
        all_highlights,
        margin_notes,
        first_change_page,
        pdf_sha: paper.primary_pdf().map(|a| a.sha.clone()),
    }
}

pub(crate) fn papers_compare_blocking(root: &Path, base: &str, target: &str) -> AppResult<PapersCompareDto> {
    let repo = git::open(root)?;
    let (b, t) = (git::resolve(root, base)?, git::resolve(root, target)?);
    let collections = collection_names(root);
    let mut papers = Vec::new();
    // An older version may hold the same paper under its old file name.
    let mut files: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, _) in git::changed_files(&repo, b, t)? {
        if path.starts_with("library/papers/") && path.ends_with(".toml") {
            files.entry(tw_core::names::portable_paper_path(&path)).or_default().push(path);
        }
    }
    for (path, names) in files {
        let read = |side| names.iter().find_map(|n| git::read_text(&repo, root, side, n).transpose()).transpose();
        let (before, after) = (read(b)?, read(t)?);
        let bp = paper_from_text(before.as_deref());
        let tp = paper_from_text(after.as_deref());
        let citekey = tp
            .as_ref()
            .or(bp.as_ref())
            .map(|p| p.citekey.clone())
            .or_else(|| PaperFile::citekey_of(&path))
            .unwrap_or_else(|| path.clone());
        // A paper file rewritten without a semantic change (formatting) is not a paper change.
        let mut dto = paper_change(&citekey, bp.as_ref(), tp.as_ref(), &collections);
        if dto.status == CompareStatus::Modified && dto.highlights.is_empty() && dto.margin_notes.is_empty() {
            continue;
        }
        dto.status = match (&before, &after) {
            (Some(_), Some(_)) => CompareStatus::Modified,
            (None, _) => CompareStatus::Added,
            (_, None) => CompareStatus::Removed,
        };
        papers.push(dto);
    }
    let rank = |p: &PaperChangeDto| match p.status {
        CompareStatus::Modified => 0,
        CompareStatus::Added => 1,
        CompareStatus::Removed => 2,
        CompareStatus::Unchanged => 3,
    };
    let changes = |p: &PaperChangeDto| p.highlights.len() + p.margin_notes.len();
    papers.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| changes(b).cmp(&changes(a)))
            .then_with(|| a.first_change_page.cmp(&b.first_change_page))
            .then_with(|| a.title.cmp(&b.title))
    });
    let papers_added = papers.iter().filter(|p| p.status == CompareStatus::Added).count() as u32;
    let papers_removed = papers.iter().filter(|p| p.status == CompareStatus::Removed).count() as u32;
    let highlights_added =
        papers.iter().flat_map(|p| &p.highlights).filter(|h| h.status == CompareStatus::Added).count() as u32;
    let highlights_removed =
        papers.iter().flat_map(|p| &p.highlights).filter(|h| h.status == CompareStatus::Removed).count() as u32;
    let highlights_edited =
        papers.iter().flat_map(|p| &p.highlights).filter(|h| h.status == CompareStatus::Modified).count() as u32;
    let notes_added =
        papers.iter().flat_map(|p| &p.margin_notes).filter(|n| n.status == CompareStatus::Added).count() as u32;
    let notes_removed =
        papers.iter().flat_map(|p| &p.margin_notes).filter(|n| n.status == CompareStatus::Removed).count() as u32;
    let notes_edited =
        papers.iter().flat_map(|p| &p.margin_notes).filter(|n| n.status == CompareStatus::Modified).count() as u32;
    Ok(PapersCompareDto {
        papers,
        papers_added,
        papers_removed,
        highlights_added,
        highlights_removed,
        highlights_edited,
        notes_added,
        notes_removed,
        notes_edited,
    })
}

pub async fn papers_compare(
    state: &AppState,
    id: ProjectId,
    base: String,
    target: String,
) -> AppResult<PapersCompareDto> {
    let root = state.store.require_project(id)?.path;
    blocking(move || papers_compare_blocking(&root, &base, &target)).await
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_diff_keeps_markdown_lines() {
        let s = spans("One line.\n\nTwo words.", "One line.\n\nThree words.");
        let target: String = s.iter().filter(|x| x.kind != DiffSpanKind::Delete).map(|x| x.text.as_str()).collect();
        assert_eq!(target, "One line.\n\nThree words.");
        assert!(s.iter().any(|x| x.kind == DiffSpanKind::Delete && x.text.contains("Two")));
        assert!(s.iter().any(|x| x.kind == DiffSpanKind::Insert && x.text.contains("Three")));
    }
}
