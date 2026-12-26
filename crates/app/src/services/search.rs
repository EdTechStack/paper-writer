//! ⌘K research providers (Issue 3 §8; owner: slice `search`): Papers, Highlights,
//! Notes and Manuscript (FTS5 queries in `store::search`), merged with Issue 1's
//! Actions + Projects (nucleo).
//!
//! - Ranking: each provider returns its top 3 (`scope = None`) or top 50 (a Tab scope),
//!   sections in 00F order, an exact cite-key hit's section first; `total` counts all.
//! - Streaming: the UI asks every section separately (`scope = Some(section)`), so each
//!   provider's rows show as soon as they are ready. With `scope = None` the providers
//!   run in parallel and are merged here.
//! - Stale queries: each section is a `store::search::Latest` slot — a newer query of the
//!   same section interrupts the older one (it returns `ErrorKind::Cancelled`).
//! - Queries run on the store's read connections. Indexes are prepared once per project
//!   and session (library reconcile, notes sync, manuscript lines); the manuscript index
//!   then follows `fs://changed` (saves included) via [`on_fs_changed`].

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use search::{PaletteExtra, PaletteItem, PaletteResults, PaletteSection, SectionResults, StaticProvider};
use store::Store;
use store::search::{
    Hits, Latest, ManuscriptSource, PaperReason, SearchQuery, search_highlights, search_manuscript, search_notes,
    search_papers, word_matches,
};
use tw_core::project::{MANIFEST_FILE, Project};
use tw_core::{AppError, AppResult, ErrorKind, ProjectId};

use crate::services::blocking;
use crate::state::AppState;

/// Items per section in the "All" view (00F).
pub const PER_SECTION: usize = 3;
/// Items when a Tab scope is active.
pub const SCOPED_LIMIT: usize = 50;

const RESEARCH: [PaletteSection; 4] =
    [PaletteSection::Papers, PaletteSection::Highlights, PaletteSection::Notes, PaletteSection::Manuscript];

/// Provider state (slice-owned).
#[derive(Default)]
pub struct SearchState {
    /// Newest-query-wins slots (one per research section).
    latest: Latest,
    /// Projects whose indexes were prepared this session.
    prepared: tokio::sync::Mutex<HashSet<ProjectId>>,
    /// `file → chapter number` from `thesis.toml` (cleared when it changes).
    chapters: Mutex<HashMap<ProjectId, Arc<HashMap<String, u32>>>>,
}

impl SearchState {
    fn chapters(&self, project: ProjectId, root: &Path) -> Arc<HashMap<String, u32>> {
        if let Some(c) = self.chapters.lock().expect("chapters lock").get(&project) {
            return c.clone();
        }
        let map: HashMap<String, u32> = Project::open(root)
            .map(|p| {
                p.manifest.outline.chapters.iter().enumerate().map(|(i, c)| (c.file.clone(), i as u32 + 1)).collect()
            })
            .unwrap_or_default();
        let map = Arc::new(map);
        self.chapters.lock().expect("chapters lock").insert(project, map.clone());
        map
    }

    /// Forget a project's prepared state ("Rebuild search index", project moved).
    pub async fn invalidate(&self, project: ProjectId) {
        self.prepared.lock().await.remove(&project);
        self.chapters.lock().expect("chapters lock").remove(&project);
    }
}

fn slot(s: PaletteSection) -> u8 {
    match s {
        PaletteSection::Papers => 0,
        PaletteSection::Highlights => 1,
        PaletteSection::Notes => 2,
        PaletteSection::Manuscript => 3,
        PaletteSection::Projects => 4,
        PaletteSection::Actions => 5,
    }
}

// ── Entry point ────────────────────────────────────────────────────────────

/// `palette_search`: Actions + Projects + (with a query) the research sections of
/// `project_id` (`None` = all projects). `scope` = the Tab filter chip.
pub async fn palette(
    state: &AppState,
    query: &str,
    project_id: Option<ProjectId>,
    scope: Option<PaletteSection>,
) -> AppResult<PaletteResults> {
    if let Some(s) = scope.filter(|s| !RESEARCH.contains(s)) {
        return fuzzy_section(state, query, s, SCOPED_LIMIT);
    }
    let Some(q) = SearchQuery::parse(query) else {
        // Empty query (the palette just opened): Issue 1's lists (recent projects,
        // actions). The command warms the research indexes meanwhile ([`warm`]).
        let mut r = crate::services::projects::palette(state, query)?;
        if let Some(s) = scope {
            r.items.clear();
            r.total = 0;
            r.scope = Some(s);
        }
        return Ok(r);
    };
    let sections: Vec<PaletteSection> = match scope {
        Some(s) => vec![s],
        None => RESEARCH.to_vec(),
    };
    let limit = if scope.is_some() { SCOPED_LIMIT } else { PER_SECTION };
    let projects = prepare(state, project_id).await?;
    let roots: Arc<HashMap<ProjectId, PathBuf>> = Arc::new(projects.into_iter().collect());

    let tasks: Vec<_> = sections
        .into_iter()
        .map(|section| {
            let (store, search, q, roots) = (state.store.clone(), state.search.clone(), q.clone(), roots.clone());
            let now = state.now();
            tauri::async_runtime::spawn_blocking(move || {
                research_section(&store, &search, section, project_id, &q, limit, &roots, now)
            })
        })
        .collect();
    let mut results = Vec::new();
    for t in tasks {
        let r = t.await.map_err(|e| AppError::internal("Search failed").with_detail(e.to_string()))??;
        results.push(r);
    }
    let exact = results
        .iter()
        .find(|r| r.section == PaletteSection::Papers)
        .and_then(|r| r.items.first())
        .filter(|i| i.score == u32::MAX)
        .map(|i| i.id.clone());
    if scope.is_none() {
        for s in [PaletteSection::Projects, PaletteSection::Actions] {
            let r = fuzzy_section(state, query, s, PER_SECTION)?;
            results.push(SectionResults { section: s, items: r.items, total: r.total });
        }
    }
    Ok(search::merge(query, scope, results, limit, exact.as_deref()))
}

/// Actions or Projects alone (nucleo), at most `limit` items.
fn fuzzy_section(state: &AppState, query: &str, section: PaletteSection, limit: usize) -> AppResult<PaletteResults> {
    static ACTIONS: std::sync::LazyLock<StaticProvider> = std::sync::LazyLock::new(search::actions_provider);
    let mut r = match section {
        PaletteSection::Actions => search::search_limited(query, &[&*ACTIONS], limit),
        _ => {
            let cached = state.palette_projects.read().expect("palette lock").clone();
            let projects = match cached {
                Some(p) => p,
                None => {
                    let p = Arc::new(search::projects_provider(&state.store.all_projects()?));
                    *state.palette_projects.write().expect("palette lock") = Some(p.clone());
                    p
                }
            };
            search::search_limited(query, &[&*projects], limit)
        }
    };
    r.scope = Some(section);
    Ok(r)
}

// ── Preparation (once per project and session) ─────────────────────────────

/// Prepare the indexes in the background when the palette opens (first keystroke fast).
pub async fn warm(state: &AppState, project_id: Option<ProjectId>) {
    if let Err(e) = prepare(state, project_id).await {
        tracing::debug!(error = %e, "palette: preparing the indexes failed");
    }
}

/// Make sure the library, notes and manuscript indexes of the searched projects are
/// current. Returns `(project, root)` of every searched project.
async fn prepare(state: &AppState, project_id: Option<ProjectId>) -> AppResult<Vec<(ProjectId, PathBuf)>> {
    let projects: Vec<(ProjectId, PathBuf)> = match project_id {
        Some(id) => vec![(id, state.store.require_project(id)?.path)],
        None => state.store.all_projects()?.into_iter().filter(|p| !p.missing).map(|p| (p.id, p.path)).collect(),
    };
    let mut prepared = state.search.prepared.lock().await;
    for (id, root) in &projects {
        if prepared.contains(id) {
            continue;
        }
        let ctx = crate::services::library_index::Ctx::from_state(state);
        if let Err(e) = crate::services::library_index::ensure_indexed(&ctx, *id, root).await {
            tracing::warn!(project = %id, error = %e, "palette: library index unavailable");
        }
        if let Err(e) = crate::services::notes::list(state, Some(*id), Default::default()).await {
            tracing::warn!(project = %id, error = %e, "palette: notes index unavailable");
        }
        let (store, root2, pid) = (state.store.clone(), root.clone(), *id);
        if let Err(e) = blocking(move || index_manuscript(&store, pid, &root2, None)).await {
            tracing::warn!(project = %id, error = %e, "palette: manuscript index unavailable");
        }
        prepared.insert(*id);
    }
    Ok(projects)
}

/// Every prose file (`.typ`, `.tex`) of a project (relative, `/`-separated),
/// skipping ignored and hidden dirs.
fn source_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&rel)) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || store::reindex::IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            let child = rel.join(&name);
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(child),
                Ok(_) if doc_tools::Lang::is_prose_path(&name) => out.push(child.to_string_lossy().replace('\\', "/")),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// Bring the manuscript lines of a project in line with its prose files (`only` =
/// these changed paths; `None` = scan the folder). Unchanged files are skipped by hash.
pub fn index_manuscript(store: &Store, project: ProjectId, root: &Path, only: Option<&[String]>) -> AppResult<()> {
    let pid = project.to_string();
    let indexed = store.manuscript_hashes(&pid)?;
    let candidates: Vec<String> = match only {
        Some(paths) => paths.iter().filter(|p| doc_tools::Lang::is_prose_path(p)).cloned().collect(),
        None => source_files(root),
    };
    let mut upserts = Vec::new();
    let mut removed = Vec::new();
    let mut seen = HashSet::new();
    for file in candidates {
        seen.insert(file.clone());
        match tw_core::fsutil::read_text(root.join(&file)) {
            Ok(text) => {
                let hash = library::service::content_hash(text.as_bytes());
                if indexed.get(&file) != Some(&hash) {
                    upserts.push(ManuscriptSource { file, hash, text });
                }
            }
            Err(_) if indexed.contains_key(&file) => removed.push(file),
            Err(_) => {}
        }
    }
    if only.is_none() {
        removed.extend(indexed.keys().filter(|f| !seen.contains(*f)).cloned());
    }
    store.manuscript_apply(&pid, upserts, removed)
}

/// Watcher hook (`fs://changed`, our own saves included): re-index changed prose files
/// of a prepared project; `thesis.toml` refreshes the chapter numbers.
pub fn on_fs_changed(search: &SearchState, store: &Store, project: ProjectId, root: &Path, paths: &[String]) {
    if paths.iter().any(|p| p == MANIFEST_FILE) {
        search.chapters.lock().expect("chapters lock").remove(&project);
    }
    if !paths.iter().any(|p| doc_tools::Lang::is_prose_path(p)) {
        return;
    }
    // Not prepared yet: the first search scans the whole folder anyway.
    if !search.prepared.try_lock().is_ok_and(|p| p.contains(&project)) {
        return;
    }
    if let Err(e) = index_manuscript(store, project, root, Some(paths)) {
        tracing::warn!(project = %project, error = %e, "manuscript index update failed");
    }
}

// ── Research sections → palette items ─────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn research_section(
    store: &Store,
    search: &SearchState,
    section: PaletteSection,
    project_id: Option<ProjectId>,
    q: &SearchQuery,
    limit: usize,
    roots: &HashMap<ProjectId, PathBuf>,
    now: DateTime<Utc>,
) -> AppResult<SectionResults> {
    let pid = project_id.map(|p| p.to_string());
    let p = pid.as_deref();
    let (items, total) = store.read_latest(&search.latest, slot(section), |c, t| {
        Ok(match section {
            PaletteSection::Papers => {
                let h = search_papers(c, p, q, limit, t)?;
                (h.items.into_iter().map(|x| paper_item(x, q)).collect(), h.total)
            }
            PaletteSection::Highlights => {
                let h = search_highlights(c, p, q, limit, t)?;
                (h.items.into_iter().map(highlight_item).collect(), h.total)
            }
            PaletteSection::Notes => {
                let h = search_notes(c, p, q, limit, t)?;
                (h.items.into_iter().map(|x| note_item(x, now)).collect(), h.total)
            }
            PaletteSection::Manuscript => {
                let Hits { items, total } = search_manuscript(c, p, q, limit, t)?;
                let items = items
                    .into_iter()
                    .map(|h| {
                        let chapter = h
                            .project_id
                            .parse::<ProjectId>()
                            .ok()
                            .and_then(|id| roots.get(&id).map(|root| search.chapters(id, root)))
                            .and_then(|m| m.get(&h.file).copied());
                        manuscript_item(h, chapter)
                    })
                    .collect();
                (items, total)
            }
            PaletteSection::Actions | PaletteSection::Projects => (Vec::new(), 0),
        })
    })?;
    Ok(SectionResults { section, items, total })
}

fn base_item(id: String, section: PaletteSection, title: String, matches: Vec<u32>, icon: &str) -> PaletteItem {
    PaletteItem {
        id,
        section,
        title,
        subtitle: None,
        icon: Some(icon.into()),
        shortcut: None,
        matches,
        score: 0,
        extra: None,
    }
}

fn char_range(text: &str, part: &str) -> Vec<u32> {
    match text.rfind(part) {
        Some(b) => {
            let start = text[..b].chars().count() as u32;
            (start..start + part.chars().count() as u32).collect()
        }
        None => Vec::new(),
    }
}

/// Papers row: title + "@key · Abernathy et al. 2020 · granularity in 4 highlights".
fn paper_item(h: store::search::PaperHit, q: &SearchQuery) -> PaletteItem {
    let mut text = match h.year {
        Some(y) if !h.authors.is_empty() => format!("{} {y}", h.authors),
        Some(y) => y.to_string(),
        None => h.authors.clone(),
    };
    let mut matches = Vec::new();
    let mut score = 1;
    match &h.reason {
        PaperReason::Key => score = u32::MAX,
        PaperReason::Authors => matches = word_matches(&text, &q.tokens),
        PaperReason::Highlights { count, word } => {
            let s = if *count == 1 { "" } else { "s" };
            text.push_str(&format!(" · {word} in {count} highlight{s}"));
            matches = char_range(&text, &format!("{word} in"))[..word.chars().count()].to_vec();
        }
        PaperReason::Abstract { word } | PaperReason::FullText { word } => {
            let place = if matches!(h.reason, PaperReason::Abstract { .. }) { "abstract" } else { "full text" };
            text.push_str(&format!(" · {word} in {place}"));
            matches = char_range(&text, &format!("{word} in"))[..word.chars().count()].to_vec();
        }
        PaperReason::Title | PaperReason::KeyPrefix => {}
    }
    let mut item = base_item(
        format!("paper:{}/{}", h.project_id, h.citekey),
        PaletteSection::Papers,
        h.title,
        h.title_matches,
        "doc",
    );
    item.score = score;
    item.subtitle = Some(format!("@{} · {text}", h.citekey));
    item.extra = Some(PaletteExtra::Paper { citekey: h.citekey, text, matches });
    item
}

/// Highlights row: serif quote with its color bar + "p. 4 · Abernathy et al. 2020".
fn highlight_item(h: store::search::HighlightHit) -> PaletteItem {
    let who = match h.year {
        Some(y) => format!("{} {y}", h.authors),
        None => h.authors.clone(),
    };
    let mut item = base_item(
        format!("highlight:{}/{}/{}", h.project_id, h.citekey, h.id),
        PaletteSection::Highlights,
        h.text.clone(),
        h.matches.clone(),
        "quote",
    );
    item.subtitle = Some(format!("p. {} · {who}", h.page + 1));
    item.extra = Some(PaletteExtra::Quote { text: h.text, color: h.color, matches: h.matches, page: h.page });
    item
}

/// "edited just now" · "edited 5 min ago" · "edited 3 h ago" · "edited 2 d ago" · "edited 3 w ago" · "edited 12 Mar".
pub fn edited_ago(then: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let secs = (now - then).num_seconds().max(0);
    match secs {
        s if s < 60 => "edited just now".into(),
        s if s < 3600 => format!("edited {} min ago", s / 60),
        s if s < 86_400 => format!("edited {} h ago", s / 3600),
        s if s < 14 * 86_400 => format!("edited {} d ago", s / 86_400),
        s if s < 56 * 86_400 => format!("edited {} w ago", s / (7 * 86_400)),
        _ => format!("edited {}", then.format("%-d %b %Y")),
    }
}

/// Notes row: title + "…which granularity works better… · edited 2 d ago".
fn note_item(h: store::search::NoteSearchHit, now: DateTime<Utc>) -> PaletteItem {
    let mut item =
        base_item(format!("note:{}/{}", h.project_id, h.id), PaletteSection::Notes, h.title, h.title_matches, "notes");
    item.subtitle = Some(edited_ago(h.updated, now));
    item.extra = Some(PaletteExtra::Excerpt { text: h.excerpt, matches: h.excerpt_matches });
    item
}

/// Manuscript row: "03-retrieval.typ · line 16 · Chapter 3" + the code line.
fn manuscript_item(h: store::search::ManuscriptHit, chapter: Option<u32>) -> PaletteItem {
    let name = h.file.rsplit('/').next().unwrap_or(&h.file).to_string();
    let mut item = base_item(
        format!("manuscript:{}/{}:{}", h.project_id, h.file, h.line),
        PaletteSection::Manuscript,
        name,
        Vec::new(),
        "pen",
    );
    item.subtitle = Some(match chapter {
        Some(n) => format!("line {} · Chapter {n}", h.line),
        None => format!("line {}", h.line),
    });
    item.extra = Some(PaletteExtra::Code { text: h.text, matches: h.matches });
    item
}

/// Cancelled = a newer query replaced this one (the UI drops it silently).
pub fn is_cancelled(e: &AppError) -> bool {
    e.kind == ErrorKind::Cancelled
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
