//! Library, Reading queue, highlights, paper notes and Citations (Issue 3 §1, §3, §4,
//! §7; owner: slice `library`). Thin orchestration over `crates/library` +
//! `store::library`; emits `library://changed` through `Notifier::research_event`.
//! Indexing/background sync live in `library_index`, the citation scan in
//! `library_cites`, the Citations view in `library_citations`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use library::health::CitationFix;
use library::model::{Highlight, ManuscriptAnchor, PaperFile, QuoteAnchor, ReadingState};
use library::view::*;
use library::{LibraryService, dto};
use tw_core::{AppError, AppResult, ProjectId};

use crate::events::LibraryChangeKind as Kind;
use crate::services::blocking;
use crate::services::library_cites::{place_label, resolve_quote};
pub use crate::services::library_index::LibraryState;
use crate::services::library_index::{Ctx, ensure_indexed, reindex_keys, schedule_bib_sync};
use crate::services::vcs::Activity;
use crate::services::write::EditOrigin;
use crate::state::AppState;

// ── Plumbing ───────────────────────────────────────────────────────────────

/// Project root + a reconciled index.
pub(crate) async fn open(state: &AppState, project: ProjectId) -> AppResult<(Ctx, PathBuf)> {
    let root = state.store.require_project(project)?.path;
    let ctx = Ctx::from_state(state);
    ensure_indexed(&ctx, project, &root).await?;
    Ok((ctx, root))
}

/// Run `f` with the project's `LibraryService` off the async runtime.
pub(crate) async fn with_svc<T: Send + 'static>(
    root: &Path,
    f: impl FnOnce(&LibraryService) -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    let root = root.to_path_buf();
    blocking(move || f(&LibraryService::new(&root))).await
}

/// After a mutation: re-index `keys`, schedule the refs.bib write, emit the event.
pub(crate) async fn changed(ctx: &Ctx, project: ProjectId, root: &Path, kind: Kind, keys: Vec<String>, bib: bool) {
    let store = ctx.store.clone();
    let r = root.to_path_buf();
    let k = keys.clone();
    if let Err(e) = blocking(move || reindex_keys(&store, project, &r, &k)).await {
        tracing::warn!(error = %e, "library reindex failed");
    }
    if bib {
        // New/renamed rows start without "Cited in" chips.
        crate::services::library_index::reapply_cites(ctx, project, root).await;
        schedule_bib_sync(ctx, project, root.to_path_buf());
    }
    ctx.emit(project, kind, keys);
}

fn pattern(state: &AppState) -> String {
    state.settings().citations.citekey_pattern
}

/// Papers written by the import slice (or any other producer): index them, mark them
/// as new ("NEW" badge + fresh inspector), write refs.bib, emit `added`.
pub async fn papers_added(state: &AppState, project: ProjectId, citekeys: Vec<String>) -> AppResult<()> {
    let (ctx, root) = open(state, project).await?;
    ctx.lib.mark_fresh(project, &citekeys);
    changed(&ctx, project, &root, Kind::Added, citekeys, true).await;
    crate::services::library_index::spawn_fulltext(&ctx, project, root);
    Ok(())
}

/// Rewrite `@old` → `@new` in every manuscript file (AST-aware; one undoable edit per
/// file through the write session, so open editors get `doc://patched`). Returns the
/// number of rewritten citations.
pub(crate) async fn rewrite_citations(state: &AppState, project: ProjectId, old: &str, new: &str) -> AppResult<u32> {
    let (ctx, root) = open(state, project).await?;
    let snap = crate::services::library_index::cites(&ctx, project, &root).await;
    let mut files: Vec<String> = snap.usages_of(old).iter().map(|u| u.file.clone()).collect();
    files.dedup();
    if files.is_empty() {
        return Ok(0);
    }
    let session = state.write.get(state, project)?;
    let mut count = 0u32;
    for file in files {
        let (text, _) = session.text(&file).await?;
        let lang = doc_tools::Lang::of_path(&file).unwrap_or(doc_tools::Lang::Typst);
        let edits = doc_tools::rename_citations(lang, &text, old, new);
        if edits.is_empty() {
            continue;
        }
        count += edits.len() as u32;
        session.apply_edits(&file, edits, EditOrigin::Research).await?;
    }
    crate::services::library_index::refresh_cites(&ctx, project, &root, true).await;
    Ok(count)
}

fn not_found(key: &str) -> AppError {
    AppError::not_found("Paper not found").with_detail(key.to_string())
}

// ── Library (01A, 01E, 00G) ────────────────────────────────────────────────

pub async fn list(state: &AppState, project_id: Option<ProjectId>, query: LibraryQuery) -> AppResult<LibraryPage> {
    let projects = match project_id {
        Some(p) => vec![p],
        None => state.store.all_projects()?.into_iter().map(|p| p.id).collect(),
    };
    for p in &projects {
        let root = state.store.require_project(*p)?.path;
        if let Err(e) = ensure_indexed(&Ctx::from_state(state), *p, &root).await {
            tracing::warn!(project = %p, error = %e, "library index unavailable");
        }
    }
    let store = state.store.clone();
    let mut page = blocking(move || store.library_list(project_id, &query)).await?;
    let mut roots: HashMap<ProjectId, PathBuf> = HashMap::new();
    for row in &mut page.rows {
        row.is_new = state.library.is_fresh(row.project_id, &row.citekey);
        let root = match roots.get(&row.project_id) {
            Some(r) => Some(r.clone()),
            None => {
                let root = state.store.get_project(row.project_id).ok().flatten().map(|p| p.path);
                if let Some(r) = &root {
                    roots.insert(row.project_id, r.clone());
                }
                root
            }
        };
        if let Some(root) = root {
            apply_attachment_status(row, &root);
        }
    }
    page.missing_pdfs = page.rows.iter().filter(|r| r.attachment_status == AttachmentStatus::Missing).count() as u32;
    page.importing = projects.iter().map(|p| state.import.importing(*p)).sum();
    Ok(page)
}

/// Missing PDFs are a disk fact (§8), not an index fact: check `library/pdf/<sha>.pdf`.
pub(crate) fn apply_attachment_status(row: &mut PaperRow, root: &Path) {
    let Some(sha) = row.pdf_sha.as_deref() else { return };
    if !root.join(library::model::pdf_rel_path(sha)).is_file() {
        row.attachment_status = AttachmentStatus::Missing;
        row.has_pdf = false;
        row.thumb_url = None;
    }
}

pub async fn paper(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<PaperDetail> {
    let (ctx, root) = open(state, project_id).await?;
    detail(state, &ctx, project_id, &root, &citekey).await
}

async fn detail(state: &AppState, ctx: &Ctx, project: ProjectId, root: &Path, key: &str) -> AppResult<PaperDetail> {
    let k = key.to_string();
    let paper = with_svc(root, move |s| s.paper(&k)).await?;
    let mut row =
        state.store.library_rows(project, &[key.to_string()])?.into_iter().next().ok_or_else(|| not_found(key))?;
    row.is_new = ctx.lib.is_fresh(project, key);
    apply_attachment_status(&mut row, root);
    let snap = crate::services::library_index::cites(ctx, project, root).await;
    let highlights = highlight_dtos(state, project, root, &paper).await;
    let pdf = paper.primary_pdf();
    Ok(PaperDetail {
        authors: paper.authors.clone(),
        entry_type: paper.entry_type.clone(),
        doi: paper.doi.clone(),
        arxiv: paper.arxiv.clone(),
        url: paper.url.clone(),
        pages: paper.pages.clone(),
        abstract_text: paper.abstract_text.clone(),
        collections: paper.collections.clone(),
        attachments: paper.attachments.iter().map(|a| dto::attachment_dto(a, attachment_status(root, a))).collect(),
        page_count: pdf.map(|a| a.pages).filter(|n| *n > 0),
        highlights,
        reading: dto::reading_dto(&paper.reading),
        note: crate::services::notes::paper_note(state, project, key.to_string()).await?,
        bibtex: library::bib::entry_bibtex(&paper),
        fresh: row.is_new && paper.highlights.is_empty(),
        pdf_sha: pdf.map(|a| a.sha.clone()),
        attachment_status: row.attachment_status,
        version_changed: pdf.is_some_and(|a| a.version_changed),
        used_in: snap.usage_dtos(key, false),
        row,
    })
}

fn attachment_status(root: &Path, a: &library::model::Attachment) -> AttachmentStatus {
    if root.join(library::model::pdf_rel_path(&a.sha)).is_file() {
        AttachmentStatus::Present
    } else {
        AttachmentStatus::Missing
    }
}

/// Highlights in reading order with their "Used in" anchors resolved.
async fn highlight_dtos(state: &AppState, project: ProjectId, root: &Path, paper: &PaperFile) -> Vec<HighlightDto> {
    let mut out = Vec::with_capacity(paper.highlights.len());
    for h in dto::sorted_highlights(paper) {
        let mut used = Vec::new();
        for a in &h.used_in {
            used.push(resolve_anchor(state, project, root, a).await);
        }
        out.push(dto::highlight_dto(h, &paper.citekey, used));
    }
    out
}

/// A manuscript anchor → "Ch 3 · §3.1", line, offset (or `lost`).
pub(crate) async fn resolve_anchor(
    state: &AppState,
    project: ProjectId,
    root: &Path,
    a: &ManuscriptAnchor,
) -> UsageDto {
    let text = match state.write.existing(project) {
        Some(s) => s.text_opt(&a.file).await,
        None => tw_core::fsutil::read_text(root.join(&a.file)).ok(),
    };
    let lost = UsageDto { label: a.file.clone(), file: a.file.clone(), line: a.line_hint, offset: 0, lost: true };
    let Some(text) = text else { return lost };
    match resolve_quote(&text, &a.quote, a.line_hint) {
        Some((line, offset)) => {
            UsageDto { label: place_label(root, &a.file, &text, line), file: a.file.clone(), line, offset, lost: false }
        }
        None => UsageDto { label: place_label(root, &a.file, &text, a.line_hint), ..lost },
    }
}

pub async fn update_paper(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    patch: PaperPatch,
) -> AppResult<PaperDetail> {
    let (ctx, root) = open(state, project_id).await?;
    let k = citekey.clone();
    with_svc(&root, move |s| s.update(&k, |p| apply_patch(p, patch))).await?;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey.clone()], true).await;
    detail(state, &ctx, project_id, &root, &citekey).await
}

fn opt(v: String) -> Option<String> {
    let v = v.trim().to_string();
    (!v.is_empty()).then_some(v)
}

fn apply_patch(p: &mut PaperFile, patch: PaperPatch) -> AppResult<()> {
    if let Some(t) = patch.title {
        let t = t.trim();
        if t.is_empty() {
            return Err(AppError::invalid("A paper needs a title"));
        }
        p.title = t.to_string();
    }
    if let Some(a) = patch.authors {
        p.authors = a.into_iter().filter(|a| !a.family.trim().is_empty()).collect();
    }
    if let Some(y) = patch.year {
        let y = y.trim();
        p.year = if y.is_empty() {
            None
        } else {
            Some(
                y.parse()
                    .ok()
                    .filter(|y: &i32| (1000..=9999).contains(y))
                    .ok_or_else(|| AppError::invalid("Year is four digits"))?,
            )
        };
    }
    if let Some(v) = patch.venue {
        p.venue = opt(v);
    }
    if let Some(v) = patch.entry_type {
        let v = v.trim().to_ascii_lowercase();
        if v.is_empty() || !v.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(AppError::invalid("Unknown entry type"));
        }
        p.entry_type = v;
    }
    if let Some(v) = patch.doi {
        p.doi = opt(v);
    }
    if let Some(v) = patch.arxiv {
        p.arxiv = opt(v);
    }
    if let Some(v) = patch.url {
        p.url = opt(v);
    }
    if let Some(v) = patch.pages {
        p.pages = opt(v);
    }
    if let Some(v) = patch.abstract_text {
        p.abstract_text = opt(v);
    }
    for (k, v) in patch.bibtex_extra.unwrap_or_default() {
        let k = k.trim().to_ascii_lowercase();
        if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(AppError::invalid("Invalid BibTeX field name").with_detail(k));
        }
        match opt(v) {
            Some(v) => p.bibtex_extra.insert(k, v),
            None => p.bibtex_extra.remove(&k),
        };
    }
    p.needs_review = false;
    Ok(())
}

pub async fn check_citekey(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    new_key: String,
) -> AppResult<CitekeyCheck> {
    let (ctx, root) = open(state, project_id).await?;
    let usages = crate::services::library_index::cites(&ctx, project_id, &root).await.usages_of(&citekey).len() as u32;
    let mut message = library::citekey::invalid_reason(&new_key).map(str::to_string);
    if message.is_none() && new_key != citekey && !new_key.eq_ignore_ascii_case(&citekey) {
        let nk = new_key.clone();
        if with_svc(&root, move |s| Ok(s.key_taken(&nk))).await? {
            message = Some(format!("Already used by @{new_key}"));
        }
    }
    Ok(CitekeyCheck { valid: message.is_none(), key: new_key, message, usages })
}

pub async fn rename_citekey(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    new_key: String,
    update_manuscript: bool,
) -> AppResult<CitekeyRenamed> {
    let (ctx, root) = open(state, project_id).await?;
    let (old, new) = (citekey.clone(), new_key.clone());
    with_svc(&root, move |s| s.rename(&old, &new)).await?;
    ctx.lib.rename_fresh(project_id, &citekey, &new_key);
    let updated = if update_manuscript { rewrite_citations(state, project_id, &citekey, &new_key).await? } else { 0 };
    // Notes cite by key too (`@old` in bodies, paper notes): they follow the rename.
    if let Err(e) = crate::services::notes::rename_cite(state, project_id, citekey.clone(), new_key.clone()).await {
        tracing::warn!(error = %e, "rewriting cite keys in notes failed");
    }
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey, new_key.clone()], true).await;
    Ok(CitekeyRenamed { citekey: new_key, updated_citations: updated })
}

pub async fn remove(state: &AppState, project_id: ProjectId, citekeys: Vec<String>) -> AppResult<RemovedPapers> {
    let (ctx, root) = open(state, project_id).await?;
    let keys = citekeys.clone();
    let token = with_svc(&root, move |s| s.remove(&keys)).await?;
    ctx.lib.removals.lock().expect("removals lock").insert(token.clone(), project_id);
    let count = citekeys.len() as u32;
    changed(&ctx, project_id, &root, Kind::Removed, citekeys, true).await;
    Ok(RemovedPapers { token, count })
}

pub async fn undo_remove(state: &AppState, project_id: ProjectId, token: String) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let known = ctx.lib.removals.lock().expect("removals lock").remove(&token);
    if known.is_some_and(|p| p != project_id) {
        return Err(AppError::invalid("This undo belongs to another project"));
    }
    let keys = with_svc(&root, move |s| s.undo_remove(&token)).await?;
    changed(&ctx, project_id, &root, Kind::Updated, keys, true).await;
    Ok(())
}

pub async fn set_collections(
    state: &AppState,
    project_id: ProjectId,
    citekeys: Vec<String>,
    add: Vec<String>,
    remove: Vec<String>,
) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let keys = with_svc(&root, move |s| s.set_collections(&citekeys, &add, &remove)).await?;
    changed(&ctx, project_id, &root, Kind::Collections, keys, false).await;
    Ok(())
}

pub async fn collections(state: &AppState, project_id: ProjectId) -> AppResult<Vec<CollectionDto>> {
    let (_, root) = open(state, project_id).await?;
    let defs = with_svc(&root, |s| s.collections()).await?;
    let counts = state.store.library_collection_counts(project_id)?;
    Ok(defs.into_iter().map(|d| collection_dto(&d, counts.get(&d.id).copied().unwrap_or(0))).collect())
}

fn collection_dto(d: &tw_core::project::CollectionDef, count: u32) -> CollectionDto {
    CollectionDto {
        id: d.id.clone(),
        name: d.name.clone(),
        color: d.color.clone(),
        queue: d.special == Some(tw_core::project::CollectionSpecial::Queue),
        count,
    }
}

async fn collections_changed(state: &AppState, ctx: &Ctx, project: ProjectId, root: &Path) -> AppResult<()> {
    let defs = with_svc(root, |s| s.collections()).await?;
    state.store.library_set_collections(project, defs)?;
    ctx.emit(project, Kind::Collections, Vec::new());
    Ok(())
}

pub async fn collection_create(
    state: &AppState,
    project_id: ProjectId,
    name: String,
    color: Option<String>,
) -> AppResult<CollectionDto> {
    let (ctx, root) = open(state, project_id).await?;
    let def = with_svc(&root, move |s| s.collection_create(&name, color)).await?;
    collections_changed(state, &ctx, project_id, &root).await?;
    Ok(collection_dto(&def, 0))
}

pub async fn collection_update(
    state: &AppState,
    project_id: ProjectId,
    id: String,
    name: Option<String>,
    color: Option<String>,
) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    with_svc(&root, move |s| s.collection_update(&id, name, color)).await?;
    collections_changed(state, &ctx, project_id, &root).await
}

pub async fn collection_delete(state: &AppState, project_id: ProjectId, id: String) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let touched = with_svc(&root, move |s| s.collection_delete(&id)).await?;
    let store = ctx.store.clone();
    let r = root.clone();
    blocking(move || reindex_keys(&store, project_id, &r, &touched)).await?;
    collections_changed(state, &ctx, project_id, &root).await
}

pub async fn export_bibtex(state: &AppState, project_id: ProjectId, citekeys: Vec<String>) -> AppResult<String> {
    let (_, root) = open(state, project_id).await?;
    with_svc(&root, move |s| {
        let mut out = Vec::new();
        for k in &citekeys {
            out.push(library::bib::entry_bibtex(&s.paper(k)?));
        }
        Ok(out.join("\n\n") + "\n")
    })
    .await
}

pub async fn add_to_project(state: &AppState, from: ProjectId, citekeys: Vec<String>, to: ProjectId) -> AppResult<u32> {
    if from == to {
        return Ok(0);
    }
    let (_, from_root) = open(state, from).await?;
    let (ctx, to_root) = open(state, to).await?;
    let pattern = pattern(state);
    let now = state.now();
    let added = blocking(move || {
        let src = LibraryService::new(&from_root);
        let dst = LibraryService::new(&to_root);
        let mut added = Vec::new();
        for key in &citekeys {
            let mut p = src.paper(key)?;
            let pdf = p.primary_pdf().map(|a| src.pdf_path(&a.sha)).filter(|p| p.is_file());
            let others: Vec<_> = p.attachments.iter().filter(|a| !a.primary).cloned().collect();
            // Collections are per project; the reading state travels with the paper.
            p.collections.clear();
            p.reading.queue_position = None;
            p.added = now;
            // PDFs are re-added (cloned) below; `add_paper_with` records the primary one.
            p.attachments.clear();
            if let library::service::Added::Added { citekey } = dst.add_paper_with(p, pdf.as_deref(), &pattern)? {
                for a in others {
                    let path = src.pdf_path(&a.sha);
                    if path.is_file() {
                        dst.store_pdf(&path)?;
                        dst.update(&citekey, |p| {
                            p.attachments.push(a.clone());
                            Ok(())
                        })?;
                    }
                }
                added.push(citekey);
            }
        }
        Ok(added)
    })
    .await?;
    let n = added.len() as u32;
    ctx.lib.mark_fresh(to, &added);
    changed(&ctx, to, &ctx_root(state, to)?, Kind::Added, added, true).await;
    Ok(n)
}

/// Add one paper to another project; returns its cite key there (newly added or
/// the existing duplicate under whichever key that project already has).
pub async fn add_to_project_key(
    state: &AppState,
    from: ProjectId,
    citekey: String,
    to: ProjectId,
) -> AppResult<String> {
    if from == to {
        let (_, root) = open(state, from).await?;
        return with_svc(&root, move |s| Ok(s.paper(&citekey)?.citekey)).await;
    }
    let (_, from_root) = open(state, from).await?;
    let (ctx, to_root) = open(state, to).await?;
    let pattern = pattern(state);
    let now = state.now();
    let (key, added) = blocking(move || {
        let src = LibraryService::new(&from_root);
        let dst = LibraryService::new(&to_root);
        let mut p = src.paper(&citekey)?;
        let pdf = p.primary_pdf().map(|a| src.pdf_path(&a.sha)).filter(|p| p.is_file());
        let others: Vec<_> = p.attachments.iter().filter(|a| !a.primary).cloned().collect();
        // Collections are per project; the reading state travels with the paper.
        p.collections.clear();
        p.reading.queue_position = None;
        p.added = now;
        // PDFs are re-added (cloned) below; `add_paper_with` records the primary one.
        p.attachments.clear();
        match dst.add_paper_with(p, pdf.as_deref(), &pattern)? {
            library::service::Added::Added { citekey } => {
                for a in others {
                    let path = src.pdf_path(&a.sha);
                    if path.is_file() {
                        dst.store_pdf(&path)?;
                        dst.update(&citekey, |p| {
                            p.attachments.push(a.clone());
                            Ok(())
                        })?;
                    }
                }
                Ok((citekey, true))
            }
            library::service::Added::Duplicate { citekey } => Ok((citekey, false)),
        }
    })
    .await?;
    if added {
        ctx.lib.mark_fresh(to, std::slice::from_ref(&key));
        changed(&ctx, to, &ctx_root(state, to)?, Kind::Added, vec![key.clone()], true).await;
    }
    Ok(key)
}

fn ctx_root(state: &AppState, project: ProjectId) -> AppResult<PathBuf> {
    Ok(state.store.require_project(project)?.path)
}

pub async fn merge(state: &AppState, project_id: ProjectId, keep: String, merge: String) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let (k, m) = (keep.clone(), merge.clone());
    with_svc(&root, move |s| s.merge(&k, &m)).await?;
    rewrite_citations(state, project_id, &merge, &keep).await?;
    changed(&ctx, project_id, &root, Kind::Removed, vec![merge], false).await;
    changed(&ctx, project_id, &root, Kind::Updated, vec![keep], true).await;
    Ok(())
}

// ── Reading queue (01D) ────────────────────────────────────────────────────

pub async fn reading_queue(state: &AppState, project_id: ProjectId) -> AppResult<ReadingQueue> {
    let (ctx, root) = open(state, project_id).await?;
    let queue = with_svc(&root, |s| s.queue_collection()).await?;
    let (in_progress, up_next) = state.store.library_reading_keys(project_id, queue)?;
    let rows = |keys: Vec<String>| {
        let ctx = ctx.clone();
        let root = root.clone();
        let state_rows = state.store.library_rows(project_id, &keys);
        async move {
            let mut rows = state_rows?;
            for r in &mut rows {
                r.is_new = ctx.lib.is_fresh(project_id, &r.citekey);
            }
            let keys2 = keys.clone();
            let papers =
                with_svc(&root, move |s| Ok(keys2.iter().filter_map(|k| s.paper(k).ok()).collect::<Vec<_>>())).await?;
            Ok::<_, AppError>(
                rows.into_iter()
                    .filter_map(|row| {
                        let p = papers.iter().find(|p| p.citekey == row.citekey)?;
                        Some(ReadingRow {
                            reading: dto::reading_dto(&p.reading),
                            page_count: p.primary_pdf().map(|a| a.pages).filter(|n| *n > 0),
                            highlight_hints: dto::sorted_highlights(p).iter().take(6).map(|h| h.color).collect(),
                            paper: row,
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        }
    };
    let to_read_total = up_next.len() as u32;
    Ok(ReadingQueue { in_progress: rows(in_progress).await?, up_next: rows(up_next).await?, to_read_total })
}

pub async fn reading_reorder(state: &AppState, project_id: ProjectId, citekeys: Vec<String>) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let keys = with_svc(&root, move |s| s.reading_reorder(&citekeys)).await?;
    changed(&ctx, project_id, &root, Kind::Updated, keys, false).await;
    Ok(())
}

pub async fn reading_set_state(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    reading: ReadingState,
) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let k = citekey.clone();
    with_svc(&root, move |s| {
        s.update(&k, |p| {
            p.reading.state = reading;
            match reading {
                ReadingState::Done => p.reading.percent = 100,
                ReadingState::Unread => {
                    p.reading.percent = 0;
                    p.reading.page = 0;
                    p.reading.max_page = 0;
                }
                ReadingState::InProgress => {}
            }
            Ok(())
        })
    })
    .await?;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey], false).await;
    Ok(())
}

pub async fn dismiss_version_notice(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let k = citekey.clone();
    with_svc(&root, move |s| {
        s.update(&k, |p| {
            for a in &mut p.attachments {
                a.version_changed = false;
            }
            Ok(())
        })
    })
    .await?;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey], false).await;
    Ok(())
}

pub async fn reading_progress(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    page: u32,
    seconds: u32,
) -> AppResult<()> {
    let (ctx, root) = open(state, project_id).await?;
    let now = state.now();
    let k = citekey.clone();
    with_svc(&root, move |s| s.reading_progress(&k, page, seconds, now)).await?;
    changed(&ctx, project_id, &root, Kind::Updated, vec![citekey], false).await;
    Ok(())
}

// ── Highlights + paper note (02A, 02B) ─────────────────────────────────────

pub async fn highlights(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<Vec<HighlightDto>> {
    let (_, root) = open(state, project_id).await?;
    let paper = with_svc(&root, move |s| s.paper(&citekey)).await?;
    Ok(highlight_dtos(state, project_id, &root, &paper).await)
}

fn rect(r: &pdf::Rect) -> [f32; 4] {
    [r.x0.min(r.x1), r.y0.min(r.y1), r.x0.max(r.x1), r.y0.max(r.y1)]
}

pub async fn highlight_create(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    h: NewHighlight,
) -> AppResult<HighlightDto> {
    let (ctx, root) = open(state, project_id).await?;
    let now = state.now();
    let k = citekey.clone();
    let highlight = Highlight {
        id: ulid::Ulid::new().to_string(),
        color: h.color,
        kind: h.kind,
        page: h.page,
        created: now,
        edited: None,
        text: h.text.split_whitespace().collect::<Vec<_>>().join(" "),
        rects: h.rects.iter().map(rect).collect(),
        anchor: (!h.prefix.is_empty() || !h.suffix.is_empty())
            .then(|| QuoteAnchor { prefix: h.prefix.clone(), suffix: h.suffix.clone() }),
        section: h.section.filter(|s| !s.trim().is_empty()),
        note: h.note.filter(|n| !n.trim().is_empty()),
        used_in: Vec::new(),
        not_found: false,
    };
    let saved = highlight.clone();
    with_svc(&root, move |s| {
        s.update(&k, |p| {
            p.highlights.push(saved);
            Ok(())
        })
    })
    .await?;
    state.vcs.note_activity(state, project_id, Activity::Highlight { citekey: citekey.clone() });
    changed(&ctx, project_id, &root, Kind::Highlights, vec![citekey.clone()], false).await;
    Ok(dto::highlight_dto(&highlight, &citekey, Vec::new()))
}

pub async fn highlight_update(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    id: String,
    patch: HighlightPatch,
) -> AppResult<HighlightDto> {
    let (ctx, root) = open(state, project_id).await?;
    let now = state.now();
    let (k, hid) = (citekey.clone(), id.clone());
    let (_, h) = with_svc(&root, move |s| {
        s.update(&k, |p| {
            let h = p
                .highlights
                .iter_mut()
                .find(|h| h.id == hid)
                .ok_or_else(|| AppError::not_found("Highlight not found").with_detail(hid.clone()))?;
            if let Some(c) = patch.color {
                h.color = c;
            }
            if let Some(n) = patch.note {
                h.note = (!n.trim().is_empty()).then_some(n);
            }
            if let Some(a) = patch.add_used_in
                && !h.used_in.contains(&a)
            {
                h.used_in.push(a);
            }
            h.edited = Some(now);
            Ok(h.clone())
        })
    })
    .await?;
    state.vcs.note_activity(state, project_id, Activity::Highlight { citekey: citekey.clone() });
    changed(&ctx, project_id, &root, Kind::Highlights, vec![citekey.clone()], false).await;
    let mut used = Vec::new();
    for a in &h.used_in {
        used.push(resolve_anchor(state, project_id, &root, a).await);
    }
    Ok(dto::highlight_dto(&h, &citekey, used))
}

/// Removes the highlight and returns its snapshot for [`highlight_restore`] (undo).
pub async fn highlight_delete(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    id: String,
) -> AppResult<String> {
    let (ctx, root) = open(state, project_id).await?;
    let k = citekey.clone();
    let (_, removed) = with_svc(&root, move |s| {
        s.update(&k, |p| {
            let i = p
                .highlights
                .iter()
                .position(|h| h.id == id)
                .ok_or_else(|| AppError::not_found("Highlight not found").with_detail(id.clone()))?;
            Ok(p.highlights.remove(i))
        })
    })
    .await?;
    state.vcs.note_activity(state, project_id, Activity::Highlight { citekey: citekey.clone() });
    changed(&ctx, project_id, &root, Kind::Highlights, vec![citekey], false).await;
    removed
        .to_snapshot()
        .map_err(|e| AppError::internal("Couldn't keep the highlight for undo").with_detail(e.to_string()))
}

/// Puts a deleted highlight back exactly as it was (undo / redo of create).
/// Restoring a highlight that already exists changes nothing.
pub async fn highlight_restore(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    snapshot: String,
) -> AppResult<HighlightDto> {
    let h = Highlight::from_snapshot(&snapshot)
        .map_err(|e| AppError::invalid("Couldn't restore the highlight").with_detail(e.to_string()))?;
    let (ctx, root) = open(state, project_id).await?;
    let (k, saved) = (citekey.clone(), h.clone());
    with_svc(&root, move |s| {
        s.update(&k, |p| {
            if !p.highlights.iter().any(|x| x.id == saved.id) {
                p.highlights.push(saved);
            }
            Ok(())
        })
    })
    .await?;
    state.vcs.note_activity(state, project_id, Activity::Highlight { citekey: citekey.clone() });
    changed(&ctx, project_id, &root, Kind::Highlights, vec![citekey.clone()], false).await;
    let mut used = Vec::new();
    for a in &h.used_in {
        used.push(resolve_anchor(state, project_id, &root, a).await);
    }
    Ok(dto::highlight_dto(&h, &citekey, used))
}

pub async fn paper_note_update(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    patch: PaperNotePatch,
) -> AppResult<PaperNoteDto> {
    crate::services::notes::paper_note_update(state, project_id, citekey, patch).await
}

pub async fn cite_candidates(state: &AppState, project_id: ProjectId) -> AppResult<Vec<CiteCandidate>> {
    open(state, project_id).await?;
    state.store.library_cite_candidates(project_id)
}

// ── Citations (08A, 08B) ────────────────────────────────────────────────────

pub async fn citations(
    state: &AppState,
    project_id: ProjectId,
    filter: CitationFilter,
    search: Option<String>,
) -> AppResult<CitationsPage> {
    crate::services::library_citations::list(state, project_id, filter, search).await
}
pub async fn citation_detail(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<CitationDetail> {
    crate::services::library_citations::detail(state, project_id, citekey).await
}
pub async fn citation_fix(state: &AppState, project_id: ProjectId, citekey: String, fix: CitationFix) -> AppResult<()> {
    crate::services::library_citations::fix(state, project_id, citekey, fix).await
}
pub async fn entry_get(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<EntryForm> {
    crate::services::library_citations::entry_get(state, project_id, citekey).await
}
pub async fn entry_save(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    save: EntrySave,
) -> AppResult<EntryForm> {
    crate::services::library_citations::entry_save(state, project_id, citekey, save).await
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
