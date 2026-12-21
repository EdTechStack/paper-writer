//! Restore per area (Issue 4 §7): the 05B/05J/05L preview copy, the atomic
//! "Before restoring" point → checkout area → `restore` commit flow, and Undo.
//!
//! Restore always works on exactly one [`Area`]; the other two are never touched.
//! `thesis.toml` is restored key by key (see `tw_core::project::Manifest`) and
//! `refs.bib` is regenerated from the restored paper files.

use std::collections::HashMap;
use std::path::Path;

use tw_core::{AppError, AppResult, ProjectId};

use super::{Ctx, ProjectVcs, after_commit, author_now, labels, suggest};
use crate::commands::history::{
    ChangeLocation, CompareStats, CompareStatus, RestoreFileOption, RestorePreview, RestoreResult,
};
use crate::services::blocking;
use crate::state::AppState;
use vcs::{Area, Kind, Scope, Trailers};

/// What to restore: one area, a commit, optionally the selected files.
#[derive(Debug, Clone)]
pub struct RestoreSpec {
    /// Commit id / "v23" / "HEAD".
    pub target: String,
    pub area: Area,
    /// `Some` = only these project-relative paths (one chapter / note / paper).
    pub only: Option<Vec<String>>,
}

/// Human noun of the area in sentences ("your writing", "your notes", "your papers").
fn area_noun(area: Area) -> &'static str {
    match area {
        Area::Writing => "writing",
        Area::Notes => "notes",
        Area::Papers => "papers",
    }
}

fn stay_phrase(area: Area) -> &'static str {
    match area {
        Area::Writing => "Notes and papers stay as they are.",
        Area::Notes => "Writing and papers stay as they are.",
        Area::Papers => "Writing and notes stay as they are.",
    }
}

fn goes(area: Area) -> &'static str {
    match area {
        Area::Writing => "goes",
        Area::Notes | Area::Papers => "go",
    }
}

/// 05B sheet content for one area.
pub fn preview_blocking(ctx: &Ctx, spec: &RestoreSpec) -> AppResult<RestorePreview> {
    let target = vcs::resolve_area(&ctx.root, spec.area, &spec.target)?;
    let e = vcs::entry_of(&ctx.root, &target)?;
    let labels_all = super::labels_cached(&ctx.root, spec.area);
    let label = labels::rev_label(&e, labels_all.get(&target).map(String::as_str));
    // The sheet offers two scopes: the whole area and (when one file is in play)
    // the selected chapter / note / paper. Counts in the labels describe the full area.
    let paths = vcs::area_restore_paths(&ctx.root, &target, spec.area, None)?;
    let only_file = pick_only(spec, &paths);
    let scope = match &only_file {
        Some((path, true)) => Scope::Paths(vec![path.clone()]),
        _ => Scope::Paths(paths.clone()),
    };
    let stats = compare_stats(ctx, spec.area, &target, &scope)?;
    let when = labels::when_label(e.time, ctx.now());
    let tail = "Your current text is kept in history, so you can undo this anytime.";
    let body_all = format!(
        "Your {} {} back to how it was on {when}. {} {tail}",
        area_noun(spec.area),
        goes(spec.area),
        stay_phrase(spec.area)
    );
    let title_all = format!("Restore your {} to {label}?", area_noun(spec.area));
    let body = match &only_file {
        Some((path, true)) => match spec.area {
            // 05B keeps "Your writing goes back …" even with one chapter selected.
            Area::Writing => body_all.clone(),
            Area::Notes => format!(
                "“{}” goes back to how it was on {when}. {} {tail}",
                file_title(&ctx.root, spec.area, path),
                stay_phrase(spec.area)
            ),
            Area::Papers => format!(
                "Your highlights and notes on {} go back to how it was on {when}. {} {tail}",
                paper_ref(&ctx.root, path),
                stay_phrase(spec.area)
            ),
        },
        _ => body_all.clone(),
    };
    let title = match &only_file {
        Some((path, _)) if spec.area != Area::Writing => match spec.area {
            Area::Notes => format!("Restore this note to {label}?"),
            Area::Papers => format!("Restore {} to {label}?", file_title(&ctx.root, Area::Papers, path)),
            Area::Writing => title_all.clone(),
        },
        _ => title_all.clone(),
    };
    let all_label = scope_all_label(&ctx.root, spec.area, &paths);
    Ok(RestorePreview {
        target_id: target,
        target_label: label.clone(),
        title,
        title_all,
        body,
        body_all,
        compared_with_now: stats,
        only_file: only_file.map(|(path, checked)| only_option(&ctx.root, spec.area, path, checked)),
        all_label,
        paths,
        button_label: format!("Restore {label}"),
        before_version: 0,
    })
}

/// "All of my writing · every chapter and the document settings" / "All notes · 3 notes change, 1 comes back" /
/// "The whole paper list · 3 papers change".
fn scope_all_label(root: &Path, area: Area, paths: &[String]) -> String {
    match area {
        Area::Writing => "All of my writing · every chapter and the document settings".into(),
        Area::Notes => {
            let notes: Vec<&String> = paths.iter().filter(|p| p.starts_with("notes/") && p.ends_with(".md")).collect();
            let back = notes.iter().filter(|p| !root.join(p.as_str()).is_file()).count();
            let changes = format!("{} note{} change", notes.len(), if notes.len() == 1 { "" } else { "s" });
            let back = if back > 0 {
                format!(", {back} come{} back", if back == 1 { "s" } else { "" })
            } else {
                String::new()
            };
            format!("All notes · {changes}{back}")
        }
        Area::Papers => {
            let papers = paths.iter().filter(|p| p.starts_with("library/papers/") && p.ends_with(".toml")).count();
            format!("The whole paper list · {papers} paper{} change", if papers == 1 { "" } else { "s" })
        }
    }
}

/// The option row ("Only Chapter 3", "this note", "this paper") and whether it is
/// checked by default. `paths` are the area's restore paths the caller already has.
fn pick_only(spec: &RestoreSpec, paths: &[String]) -> Option<(String, bool)> {
    if let Some(only) = spec.only.as_ref().filter(|p| !p.is_empty()) {
        if only.len() == 1 {
            return Some((only[0].clone(), true));
        }
        // Writing comparisons may also touch thesis.toml; the chapter is still the useful scope.
        if spec.area == Area::Writing
            && let Some(chapter) = only.iter().find(|p| doc_tools::Lang::is_prose_path(p))
        {
            return Some((chapter.clone(), true));
        }
    }
    let candidate = match spec.area {
        Area::Writing => paths.iter().find(|p| doc_tools::Lang::is_prose_path(p)).cloned(),
        Area::Notes => paths.first().cloned(),
        Area::Papers => paths.iter().find(|p| p.starts_with("library/papers/") && p.ends_with(".toml")).cloned(),
    }?;
    let single_in_target =
        spec.area == Area::Writing && paths.iter().filter(|x| doc_tools::Lang::is_prose_path(x)).count() == 1;
    Some((candidate, single_in_target))
}

fn only_option(root: &Path, area: Area, path: String, checked: bool) -> RestoreFileOption {
    let label = match area {
        Area::Writing => format!("Only {} · {}", labels::chapter_label(root, &path), chapter_title(root, &path)),
        Area::Notes => format!("Only this note · {}", file_title(root, area, &path)),
        Area::Papers => "Only this paper · highlights, margin notes, paper note".to_string(),
    };
    RestoreFileOption { path, label, default_checked: checked }
}

fn file_title(root: &Path, area: Area, path: &str) -> String {
    match area {
        Area::Writing => labels::chapter_label(root, path),
        Area::Notes => note_title(root, path),
        Area::Papers => paper_title(root, path),
    }
}

/// "Retrieval Strategies" from the manifest outline (fallback: the file name).
fn chapter_title(root: &Path, path: &str) -> String {
    if let Ok(p) = tw_core::project::Project::open(root)
        && let Some(c) = p.manifest.outline.chapters.iter().find(|c| c.file == path)
    {
        return c.title.clone();
    }
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// "Corrigan et al. 2024" for the restore sentence.
fn paper_ref(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path))
        .ok()
        .and_then(|text| library::model::PaperFile::parse(&text).ok())
        .map(|p| {
            let authors = match p.authors.as_slice() {
                [] => String::new(),
                [one] => one.family.clone(),
                [one, _] => format!("{} & {}", one.family, p.authors[1].family),
                [one, ..] => format!("{} et al.", one.family),
            };
            [authors, p.year.map(|y| y.to_string()).unwrap_or_default()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| paper_title(root, path))
}

/// Short paper title ("Tessera" for "Tessera: Learning to Retrieve, …").
fn paper_title(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path))
        .ok()
        .and_then(|text| library::model::PaperFile::parse(&text).ok())
        .map(|p| {
            let short = p.title.split(':').next().unwrap_or(&p.title).trim().to_string();
            if short.is_empty() { p.citekey } else { short }
        })
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).trim_end_matches(".toml").to_string())
}

fn note_title(root: &Path, path: &str) -> String {
    std::fs::read_to_string(root.join(path))
        .ok()
        .and_then(|t| notes::NoteFile::parse(&t).ok())
        .map(|n| n.meta.title)
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string())
}

/// What the restore does to the current version: stats of `target` against the
/// working tree. Writing uses diffmark; Notes / Papers count their own changes.
fn compare_stats(ctx: &Ctx, area: Area, target: &str, scope: &Scope) -> AppResult<CompareStats> {
    let only = match scope {
        Scope::Paths(p) if p.len() == 1 => Some(p[0].as_str()),
        _ => None,
    };
    if area == Area::Notes {
        let d = super::compare::notes_compare_blocking(&ctx.root, "now", target, ctx.now()).ok();
        if let Some(d) = d {
            let notes: Vec<_> = d.notes.iter().filter(|n| only.is_none_or(|path| n.path == path)).collect();
            let added = notes.iter().map(|n| n.words_added).sum();
            let removed = notes.iter().map(|n| n.words_removed).sum();
            let count = format!("{} note{}", notes.len(), if notes.len() == 1 { "" } else { "s" });
            return Ok(CompareStats {
                words_added: added,
                words_removed: removed,
                tables: 0,
                citations: 0,
                label: format!("{} · {count}", words_label(added, removed)),
            });
        }
    }
    if area == Area::Papers {
        let d = super::compare::papers_compare_blocking(&ctx.root, "now", target).ok();
        if let Some(d) = d {
            let citekey = only.and_then(|p| {
                p.strip_prefix("library/papers/").and_then(|p| p.strip_suffix(".toml")).map(str::to_string)
            });
            let papers: Vec<_> =
                d.papers.iter().filter(|p| citekey.as_ref().is_none_or(|key| &p.citekey == key)).collect();
            let removed: u32 = papers
                .iter()
                .map(|p| p.highlights.iter().filter(|h| h.status == CompareStatus::Removed).count() as u32)
                .sum();
            let added: u32 = papers
                .iter()
                .map(|p| p.highlights.iter().filter(|h| h.status == CompareStatus::Added).count() as u32)
                .sum();
            let margin: usize = papers.iter().map(|p| p.margin_notes.len()).sum();
            let mut parts = Vec::new();
            if removed > 0 {
                parts.push(format!("−{removed} highlight{}", plural(removed)));
            }
            if added > 0 {
                parts.push(format!("+{added} highlight{}", plural(added)));
            }
            if margin > 0 {
                parts.push(format!("−{margin} margin note{}", plural(margin as u32)));
            }
            let label = if parts.is_empty() { "No differences".to_string() } else { parts.join(" · ") };
            return Ok(CompareStats { words_added: 0, words_removed: 0, tables: 0, citations: 0, label });
        }
    }
    let stats = suggest::summary_between(&ctx.root, "HEAD", target, scope).map(|s| s.stats).unwrap_or_default();
    let tables = stats.tables_added as i32 - stats.tables_removed as i32 + stats.figures_added as i32
        - stats.figures_removed as i32;
    let citations = stats.citations_added as i32 - stats.citations_removed as i32;
    Ok(CompareStats {
        words_added: stats.words_added,
        words_removed: stats.words_removed,
        tables,
        citations,
        label: stats.compared_text(),
    })
}

fn plural(n: u32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// "−24 +7 words" (what restoring removes / puts back).
fn words_label(added: u32, removed: u32) -> String {
    let mut parts = Vec::new();
    if removed > 0 {
        parts.push(format!("−{removed}"));
    }
    if added > 0 {
        parts.push(format!("+{added}"));
    }
    if parts.is_empty() { "No word changes".to_string() } else { format!("{} words", parts.join(" ")) }
}

// ── Restore ─────────────────────────────────────────────────────────────────

pub async fn restore(state: &AppState, id: ProjectId, spec: RestoreSpec) -> AppResult<RestoreResult> {
    super::flush(state, id).await?;
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    let result = blocking(move || restore_blocking(&ctx, &pv, &spec, true)).await?;
    reload(state, id, &result.paths).await;
    Ok(result)
}

/// Reload open buffers from disk; the notes/library watchers refresh their views.
async fn reload(state: &AppState, id: ProjectId, paths: &[String]) {
    if let Some(s) = state.write.existing(id) {
        s.handle_external(paths.to_vec()).await;
    }
}

pub async fn undo(state: &AppState, id: ProjectId, token: String) -> AppResult<RestoreResult> {
    super::flush(state, id).await?;
    let (ctx, pv) = state.vcs.register_state(state, id)?;
    let (commit, area, only) = pv
        .undo
        .lock()
        .expect("vcs undo")
        .remove(&token)
        .ok_or_else(|| AppError::not_found("This restore can no longer be undone"))?;
    let spec = RestoreSpec { target: commit, area, only };
    let result = blocking(move || {
        // Typing after the restore is a real edit: keep it in history before the
        // checkout replaces the working tree (Undo stays undoable).
        commit_pending_area(&ctx, &pv, area, "Before undoing the restore")?;
        restore_blocking(&ctx, &pv, &spec, false)
    })
    .await?;
    reload(state, id, &result.paths).await;
    Ok(result)
}

/// Save "Before restoring vNN" (when `before`), check out the area, regenerate
/// papers' `refs.bib`, commit kind `restore`. Undo = the same with `before = false`.
pub fn restore_blocking(ctx: &Ctx, pv: &ProjectVcs, spec: &RestoreSpec, before: bool) -> AppResult<RestoreResult> {
    let target = vcs::resolve_area(&ctx.root, spec.area, &spec.target)?;
    let target_entry = vcs::entry_of(&ctx.root, &target)?;
    let all_labels = super::labels_cached(&ctx.root, spec.area);
    let label = labels::rev_label(&target_entry, all_labels.get(&target).map(String::as_str));
    let undo_to = if before {
        commit_pending_area(ctx, pv, spec.area, &format!("Before restoring {label}"))?
    } else {
        vcs::head_id(&ctx.root).ok_or_else(|| AppError::internal("No history yet"))?
    };
    let old_texts: HashMap<String, String> =
        vcs::area_restore_paths(&ctx.root, &target, spec.area, spec.only.as_deref())?
            .into_iter()
            .filter(|p| doc_tools::Lang::is_prose_path(p))
            .map(|p| {
                let t = std::fs::read_to_string(ctx.root.join(&p)).unwrap_or_default();
                (p, t)
            })
            .collect();
    let _g = pv.git_lock();
    let out = vcs::checkout_area(&ctx.root, &target, spec.area, spec.only.as_deref())?;
    // refs.bib is generated from the (restored) paper files, never checked out blindly.
    if spec.area == Area::Papers {
        if spec.only.as_ref().is_none_or(|p| p.is_empty()) {
            restore_legacy_collections(&ctx.root, &target)?;
        }
        library::LibraryService::new(&ctx.root).regenerate_bib()?;
    }
    let mut paths = out.paths();
    if let Ok(changed) = vcs::changed_paths(&ctx.root, &Scope::All) {
        for p in changed {
            if Area::of(&p) == Some(spec.area) && !paths.contains(&p) {
                paths.push(p);
            }
        }
    }
    paths.sort();
    let what = restore_what(&ctx.root, spec, &paths);
    let title = format!("{}: Restored {what} from {label}", spec.area.label());
    let t = Trailers {
        kind: Some(Kind::Restore),
        area: Some(spec.area),
        restore_of: Some(label.clone()),
        restore_label: Some(title.clone()),
        ..Default::default()
    };
    let info = vcs::commit_paths(
        &ctx.root,
        &vcs::CommitRequest { title, trailers: t, scope: Scope::All, author: author_now(ctx), ..Default::default() },
        paths.clone(),
    )?;
    pv.policy.lock().expect("vcs policy").committed(spec.area);
    let head = match &info {
        Some(i) => i.id.clone(),
        None => undo_to.clone(),
    };
    if info.is_some() {
        after_commit(ctx, pv, &head, Kind::Restore);
    }
    let token = ulid::Ulid::new().to_string();
    pv.undo.lock().expect("vcs undo").insert(token.clone(), (undo_to, spec.area, spec.only.clone()));
    let first_change = out.written.iter().filter(|p| doc_tools::Lang::is_prose_path(p)).find_map(|p| {
        let new = std::fs::read_to_string(ctx.root.join(p)).ok()?;
        let old = old_texts.get(p).map(String::as_str).unwrap_or("");
        Some(ChangeLocation { path: p.clone(), line: labels::first_changed_line(old, &new) })
    });
    let e = vcs::entry_of(&ctx.root, &head)?;
    let milestones = vcs::milestones(&ctx.root).unwrap_or_default();
    let all_labels = super::labels_cached(&ctx.root, spec.area);
    Ok(RestoreResult {
        before_version: None,
        entry: labels::entry_dto(
            &ctx.root,
            &e,
            &milestones,
            ctx.now(),
            labels::area(spec.area),
            all_labels.get(&e.id).map(String::as_str),
        ),
        undo_token: token,
        paths,
        first_change,
        toast_title: format!("{} restored to {label}", spec.area.label()),
    })
}

/// A pre-migration commit kept `[[collections]]` in `thesis.toml`; restoring the paper
/// list from it must not lose them, so write the old manifest's entries to the new
/// `library/collections.toml` when the target has no such file.
fn restore_legacy_collections(root: &Path, target: &str) -> AppResult<()> {
    use tw_core::project::{COLLECTIONS_FILE, CollectionsFile, MANIFEST_FILE, Manifest};
    let path = root.join(COLLECTIONS_FILE);
    if path.is_file() {
        return Ok(());
    }
    let Some(text) = vcs::file_at(root, target, MANIFEST_FILE)? else { return Ok(()) };
    let legacy = Manifest::parse(&text)?.collections;
    if legacy.is_empty() {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    tw_core::fsutil::write_atomic(&path, CollectionsFile { collections: legacy }.to_toml()?.as_bytes())?;
    Ok(())
}

/// Commit the working-tree changes of one area as the undo point. Returns HEAD (the
/// new or old one) so Undo can go back to exactly this state.
fn commit_pending_area(ctx: &Ctx, pv: &ProjectVcs, area: Area, title: &str) -> AppResult<String> {
    let _g = pv.git_lock();
    let changed: Vec<String> =
        vcs::changed_paths(&ctx.root, &Scope::All)?.into_iter().filter(|p| Area::of(p) == Some(area)).collect();
    if changed.is_empty() {
        return vcs::head_id(&ctx.root).ok_or_else(|| AppError::internal("No history yet"));
    }
    let info = vcs::commit_paths(
        &ctx.root,
        &vcs::CommitRequest {
            title: title.to_string(),
            trailers: Trailers { kind: Some(Kind::Autosave), area: Some(area), ..Default::default() },
            scope: Scope::All,
            author: author_now(ctx),
            ..Default::default()
        },
        changed,
    )?;
    pv.policy.lock().expect("vcs policy").committed(area);
    match info {
        Some(i) => {
            after_commit(ctx, pv, &i.id, Kind::Autosave);
            Ok(i.id)
        }
        None => vcs::head_id(&ctx.root).ok_or_else(|| AppError::internal("No history yet")),
    }
}

/// "Chapter 3" / "2 notes" / "paper list" for the commit subject.
fn restore_what(root: &Path, spec: &RestoreSpec, paths: &[String]) -> String {
    let selected: Vec<&String> = match &spec.only {
        Some(p) if !p.is_empty() => paths.iter().filter(|x| p.contains(x)).collect(),
        _ => paths.iter().collect(),
    };
    if selected.len() == 1 {
        return file_title(root, spec.area, selected[0]);
    }
    match spec.area {
        Area::Writing => "writing".into(),
        Area::Notes => format!("{} notes", selected.len()),
        Area::Papers => "the paper list".into(),
    }
}
