//! History DTOs and copy: day groups, time labels, meta lines, cache rows.

use std::path::Path;

use chrono::{DateTime, Datelike, Local, Utc};
use notes::{NoteFile, NoteKind};
use serde::{Deserialize, Serialize};
use store::history::HistoryRow;
use tw_core::ProjectId;
use vcs::{Kind, LogEntry, Milestone, WordDelta};

use crate::commands::history::{HistoryArea, HistoryEntry, HistoryKind, MilestoneDto};

pub fn area(a: vcs::Area) -> HistoryArea {
    match a {
        vcs::Area::Writing => HistoryArea::Writing,
        vcs::Area::Notes => HistoryArea::Notes,
        vcs::Area::Papers => HistoryArea::Papers,
    }
}

pub fn from_history_area(a: HistoryArea) -> vcs::Area {
    match a {
        HistoryArea::Writing => vcs::Area::Writing,
        HistoryArea::Notes => vcs::Area::Notes,
        HistoryArea::Papers => vcs::Area::Papers,
    }
}

pub fn kind(k: Kind, milestone: bool) -> HistoryKind {
    if milestone || k.is_milestone() {
        return HistoryKind::Milestone;
    }
    match k {
        Kind::Autosave | Kind::Library => HistoryKind::Autosave,
        Kind::Progress => HistoryKind::Other,
        Kind::Import => HistoryKind::Import,
        Kind::Restore => HistoryKind::Restore,
        Kind::Sync => HistoryKind::Sync,
        Kind::Migrate => HistoryKind::Migrate,
        Kind::Version => HistoryKind::Milestone,
        Kind::Other => HistoryKind::Other,
    }
}

/// Cached form of a [`LogEntry`] (`history.data_json`).
#[derive(Serialize, Deserialize)]
struct Cached {
    id: String,
    parents: Vec<String>,
    /// Title + body + trailers, re-parsed on load.
    message: String,
    time: DateTime<Utc>,
    author: String,
    files: Vec<String>,
    words: (u32, u32),
}

pub fn row(project: ProjectId, e: &LogEntry) -> HistoryRow {
    let c = Cached {
        id: e.id.clone(),
        parents: e.parents.clone(),
        message: vcs::trailers::format(&e.title, Some(&e.body), &e.trailers),
        time: e.time,
        author: e.author.clone(),
        files: e.files.clone(),
        words: (e.words.added, e.words.removed),
    };
    let area = e.trailers.area.or_else(|| e.areas().first().copied()).unwrap_or(vcs::Area::Writing);
    HistoryRow {
        project_id: project.to_string(),
        commit_id: e.id.clone(),
        area: area.key().into(),
        kind: e.kind.as_str().into(),
        version: e.trailers.version,
        time: e.time.to_rfc3339(),
        title: e.title.clone(),
        data_json: serde_json::to_string(&c).unwrap_or_default(),
    }
}

pub fn from_row(r: &HistoryRow) -> Option<LogEntry> {
    let c: Cached = serde_json::from_str(&r.data_json).ok()?;
    let m = vcs::trailers::parse(&c.message);
    Some(LogEntry {
        id: c.id,
        parents: c.parents,
        title: m.title,
        body: m.body,
        kind: m.trailers.effective_kind(),
        trailers: m.trailers,
        time: c.time,
        author: c.author,
        files: c.files,
        words: WordDelta { added: c.words.0, removed: c.words.1 },
    })
}

fn local(t: DateTime<Utc>) -> DateTime<Local> {
    t.with_timezone(&Local)
}

/// "Today" / "Yesterday" / "28 October" (+ year when not this year).
pub fn day_label(t: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let (d, today) = (local(t).date_naive(), local(now).date_naive());
    if d == today {
        "Today".into()
    } else if today.pred_opt() == Some(d) {
        "Yesterday".into()
    } else if d.year() == today.year() {
        d.format("%-d %B").to_string()
    } else {
        d.format("%-d %B %Y").to_string()
    }
}

/// "edited today 14:12" (05F note meta; relative day + local time).
pub fn edited_label(t: DateTime<Utc>, now: DateTime<Utc>) -> String {
    format!("edited {} {}", day_label(t, now).to_lowercase(), local(t).format("%H:%M"))
}

/// "5 Nov, 11:02" (restore sheet).
pub fn when_label(t: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let l = local(t);
    if l.year() == local(now).year() {
        l.format("%-d %b, %H:%M").to_string()
    } else {
        l.format("%-d %b %Y, %H:%M").to_string()
    }
}

pub fn versions_label(latest: Option<u32>) -> String {
    match latest {
        Some(1) => "1 milestone".into(),
        Some(n) => format!("{n} milestones"),
        None => "No milestones yet".into(),
    }
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Public count label ("3 papers") for commit subjects.
pub fn count_label(n: u32, one: &str, many: &str) -> String {
    plural(n, one, many)
}

/// "6,820" (History reads word counts with a thousands separator).
fn group(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn words_text(w: WordDelta) -> String {
    match (w.added, w.removed) {
        (0, 0) => "no word changes".into(),
        (a, 0) => format!("+{} words", group(a)),
        (0, r) => format!("−{} words", group(r)),
        (a, r) => format!("+{} −{} words", group(a), group(r)),
    }
}

/// "Retrieval budget per query" from "Idea: retrieval budget per query".
fn display_title(title: &str) -> String {
    let t = title.trim().strip_prefix("Idea: ").unwrap_or(title.trim());
    let mut chars = t.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn note_title(text: Option<&str>) -> Option<String> {
    let n = NoteFile::parse(text?).ok()?;
    Some(display_title(&n.meta.title))
}

fn note_kind_label(text: Option<&str>) -> Option<&'static str> {
    match NoteFile::parse(text?).ok()?.meta.kind {
        NoteKind::Idea => Some("Idea"),
        NoteKind::Supervisor => Some("Supervisor"),
        _ => None,
    }
}

/// Notes filter (4b finding 7): "New note: Tessera critique", "Edited 3 notes",
/// "Edited paper note: Abernathy et al. 2020", "+24 −7 words · 3 notes". `None` when the
/// commit touches no note.
pub fn note_summary(root: &Path, e: &LogEntry) -> Option<(String, String)> {
    let parent = e.parents.first().map(String::as_str);
    let is_paper = |path: &str| path.starts_with("notes/papers/");
    let mut added: Vec<(String, Option<&'static str>, bool)> = Vec::new();
    let mut removed: Vec<(String, bool)> = Vec::new();
    let mut edited: Vec<(String, bool)> = Vec::new();
    for path in e.files.iter().filter(|p| p.starts_with("notes/") && p.ends_with(".md")) {
        let paper = is_paper(path);
        let before = parent.and_then(|p| vcs::file_at(root, p, path).ok().flatten());
        let after = vcs::file_at(root, &e.id, path).ok().flatten();
        match (before.as_deref(), after.as_deref()) {
            (None, Some(t)) => {
                added.push((untitled(note_title(Some(t))), note_kind_label(Some(t)), paper));
            }
            (Some(_), None) => removed.push((untitled(note_title(before.as_deref())), paper)),
            (Some(a), Some(b)) if a != b => edited.push((untitled(note_title(Some(b))), paper)),
            _ => {}
        }
    }
    let total = (added.len() + removed.len() + edited.len()) as u32;
    if total == 0 {
        return None;
    }
    let all_paper = added.iter().all(|a| a.2) && removed.iter().all(|r| r.1) && edited.iter().all(|x| x.1);
    let what = |paper: bool| if paper { "paper note" } else { "note" };
    let title = match (&added[..], &removed[..], &edited[..]) {
        ([(t, _, paper)], [], []) => format!("New {}: {t}", what(*paper)),
        ([], [(t, paper)], []) => format!("Deleted {}: {t}", what(*paper)),
        ([], [], [(t, false)]) => format!("Edited {t}"),
        ([], [], [(t, true)]) => format!("Edited paper note: {t}"),
        _ if all_paper && edited.is_empty() && added.is_empty() => format!("Removed {total} paper notes"),
        _ if all_paper && edited.is_empty() => format!("Added {total} paper notes"),
        _ if all_paper => format!("Edited {total} paper notes"),
        ([], [], _) => format!("Edited {total} notes"),
        ([], _, []) => format!("Removed {total} notes"),
        (_, [], []) => format!("Added {total} notes"),
        _ => format!("Edited {total} notes"),
    };
    let words = words_text(e.words);
    let detail = if e.kind == Kind::Version || total > 1 {
        Some(if all_paper { plural(total, "paper note", "paper notes") } else { plural(total, "note", "notes") })
    } else {
        added.first().and_then(|(_, k, _)| *k).map(str::to_string)
    };
    Some((title, detail.map_or(words.clone(), |d| format!("{words} · {d}"))))
}

fn untitled(title: Option<String>) -> String {
    title.unwrap_or_else(|| "Untitled".into())
}

/// "Adds 2 papers" row meta for the Papers filter (removed papers from `Thesis-Count`).
pub fn papers_meta(e: &LogEntry) -> String {
    let t = &e.trailers;
    let annotations = t.highlights.is_some_and(|h| h > 0) || t.notes.is_some_and(|n| n > 0);
    // An import / a batch of added papers shows its collections instead of counts.
    let collections = t.extra.iter().find(|(k, _)| k == COLLECTIONS).map(|(_, v)| v.clone());
    if !annotations && let Some(c) = collections {
        return c.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    let mut parts = Vec::new();
    if let Some(n) = t.count.filter(|n| *n > 0) {
        parts.push(plural(n, "paper", "papers"));
    }
    if let Some(h) = t.highlights.filter(|h| *h > 0) {
        parts.push(plural(h, "highlight", "highlights"));
    }
    if let Some(n) = t.notes.filter(|n| *n > 0) {
        parts.push(plural(n, "note", "notes"));
    }
    parts.join(" · ")
}

/// "v23", "v23.1" (history-order label) or a short id for unnumbered entries.
pub fn rev_label(e: &LogEntry, label: Option<&str>) -> String {
    label
        .map(str::to_string)
        .or_else(|| e.trailers.version.map(|v| format!("v{v}")))
        .unwrap_or_else(|| e.id.chars().take(7).collect())
}

fn file_name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

/// "Chapter 3" (outline position, else the `03-` file prefix), else the file name.
pub fn chapter_label(root: &Path, path: &str) -> String {
    if let Ok(p) = tw_core::project::Project::open(root)
        && let Some(i) = p.manifest.outline.chapters.iter().position(|c| c.file == path)
    {
        return format!("Chapter {}", i + 1);
    }
    let name = file_name(path);
    if path.starts_with("chapters/") {
        let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = digits.parse::<u32>() {
            return format!("Chapter {n}");
        }
    }
    name.to_string()
}

/// 0-based first line where `old` and `new` differ.
pub fn first_changed_line(old: &str, new: &str) -> u32 {
    let mut i = 0u32;
    let (mut a, mut b) = (old.lines(), new.lines());
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => i += 1,
            (None, None) => return 0,
            _ => return i,
        }
    }
}

fn milestone_dto(root: &Path, m: &Milestone) -> MilestoneDto {
    let file = m.export.as_ref().map(|p| root.join(p)).filter(|p| p.is_file());
    MilestoneDto {
        tag: m.tag.clone(),
        title: m.title.clone(),
        note: m.note.clone(),
        export_path: m.export.clone(),
        export_file: file.map(|p| p.display().to_string()),
        pages: m.export_pages,
        pill: m.export.as_ref().map(|_| match m.export_pages {
            Some(n) => format!("PDF · {n} pp"),
            None => "PDF".into(),
        }),
    }
}

pub fn entry_dto(
    root: &Path,
    e: &LogEntry,
    milestones: &[Milestone],
    now: DateTime<Utc>,
    area: HistoryArea,
    label: Option<&str>,
) -> HistoryEntry {
    let t = &e.trailers;
    let milestone = milestones.iter().find(|m| m.commit == e.id);
    let files = if t.files.is_empty() { e.files.clone() } else { t.files.clone() };
    let files_label = match files.len() {
        0 => None,
        1 => Some(file_name(&files[0]).to_string()),
        n => Some(format!("{n} files")),
    };
    let meta = match e.kind {
        Kind::Autosave | Kind::Library => Some(words_text(e.words)),
        Kind::Import => {
            let cols = t.extra.iter().find(|(k, _)| k == COLLECTIONS).map(|(_, v)| v.clone());
            Some(match cols {
                Some(c) => c.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
                None => "Library".into(),
            })
        }
        _ => None,
    };
    // Commit subjects start with the area ("Writing: Revised §3.1"); every tab shows
    // the summary without any area prefix (milestones are project-wide). A tagged
    // milestone shows the name the user gave it.
    let title = match milestone {
        Some(m) => m.title.clone(),
        None => strip_area_prefix(&e.title).to_string(),
    };
    let l = local(e.time);
    HistoryEntry {
        id: e.id.clone(),
        area,
        kind: kind(e.kind, milestone.is_some()),
        title,
        // Issue 4 §3.3: every visible row carries its area label (v21, v21.1, …).
        label: label.map(str::to_string),
        time: e.time.to_rfc3339(),
        time_label: l.format("%H:%M").to_string(),
        day: l.format("%Y-%m-%d").to_string(),
        day_label: day_label(e.time, now),
        words_added: e.words.added,
        words_removed: e.words.removed,
        files,
        files_label,
        meta,
        milestone: milestone.map(|m| milestone_dto(root, m)),
        papers: t.papers.clone(),
        highlights: t.highlights,
        notes: t.notes,
        count: t.count,
        source: t.source.clone(),
        restore_of: t.restore_of.clone(),
        parent: e.parents.first().cloned(),
        merge: e.parents.len() > 1,
        author: e.author.clone(),
    }
}

fn area_label(a: HistoryArea) -> &'static str {
    match a {
        HistoryArea::Writing => "Writing",
        HistoryArea::Notes => "Notes",
        HistoryArea::Papers => "Papers",
    }
}

/// "Notes: Organised reading notes" → "Organised reading notes" in any tab.
fn strip_area_prefix(title: &str) -> &str {
    for area in [HistoryArea::Writing, HistoryArea::Notes, HistoryArea::Papers] {
        let prefix = format!("{}: ", area_label(area));
        if let Some(rest) = title.strip_prefix(&prefix) {
            return rest;
        }
    }
    title
}

/// Import trailer: collection names ("Retrieval, Evaluation").
pub const COLLECTIONS: &str = "Thesis-Collections";

fn source_label(s: &str) -> String {
    match s {
        "zotero" => "Zotero".into(),
        "bibtex" => "BibTeX".into(),
        "folder" => "a folder".into(),
        other => other.to_string(),
    }
}

/// Public copy of [`source_label`] for commit subjects.
pub fn source_label_public(s: &str) -> String {
    source_label(s)
}

/// "Abernathy et al. 2020" from the paper file, else the citekey.
fn paper_label(root: &Path, citekey: &str) -> String {
    match library::LibraryService::new(root).paper(citekey) {
        Ok(p) => {
            let who = library::dto::authors_etal(&p.authors);
            match (who.is_empty(), p.year) {
                (false, Some(y)) => format!("{who} {y}"),
                (false, None) => who,
                (true, _) => p.title,
            }
        }
        Err(_) => citekey.to_string(),
    }
}

/// Public short reference for a commit subject ("Abernathy et al. 2020"), ≤ 48 chars.
pub fn paper_ref(root: &Path, citekey: &str) -> String {
    doc_tools::summarize::fit(&paper_label(root, citekey))
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn labels() {
        assert_eq!(versions_label(Some(24)), "24 milestones");
        assert_eq!(first_changed_line("a\nb\nc", "a\nB\nc"), 1);
        assert_eq!(first_changed_line("a", "a\nb"), 1);
        let now = Utc.with_ymd_and_hms(2026, 11, 5, 13, 36, 0).unwrap();
        assert_eq!(day_label(now, now), "Today");
        assert_eq!(day_label(now - chrono::Duration::days(1), now), "Yesterday");
        assert_eq!(day_label(Utc.with_ymd_and_hms(2026, 10, 28, 12, 0, 0).unwrap(), now), "28 October");
    }
}
