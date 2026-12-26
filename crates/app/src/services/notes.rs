//! Notes backend (Issue 3 §6; owner: slice `notes`): `crates/notes` + `store::notes`,
//! anchors re-resolved against open buffers, `notes://changed` via
//! `Notifier::research_event`, and the Notes window (same lifecycle as
//! `services::files::preview_window_*`, see `crate::window`).
//!
//! Files are the truth: every read first syncs the project's `notes/*.md` into the
//! index (size + mtime stamp per file, so only changed files are parsed). Writes go
//! through one lock ([`NotesState`]) and update file + index together. The project
//! watcher calls [`on_fs_changed`]: external note edits → `notes://changed`; saved
//! chapters → anchors that drifted (fuzzy match, or moved far from their line hint)
//! get a fresh selector written back.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, Local, Offset, TimeZone, Timelike, Utc};
use library::view::{PaperNoteDto, PaperNotePatch, UsageDto};
use library::{LibraryService, ManuscriptAnchor, PaperFile};
use notes::view::*;
use notes::{NoteFile, NoteKind, NoteMeta, ParseError, anchor, list, markdown, slugify};
use store::Store;
use store::notes::NoteRow;
use tw_core::{AppError, AppResult, ProjectId};

use crate::commands::notes::NotesChanged;
use crate::events::ResearchEvent;
use crate::services::blocking;
use crate::state::{AppState, Notifier};

/// An anchor found verbatim is rewritten only when it moved this far from its hint.
const MOORING_DRIFT_LINES: u32 = 20;
const NOTES_DIR: &str = "notes";

/// Write lock + the delete stash (undo toast → `note_restore`). Slice-owned.
#[derive(Default)]
pub struct NotesState {
    io: Mutex<()>,
    trash: Mutex<HashMap<(ProjectId, String), Trashed>>,
}

struct Trashed {
    path: String,
    text: String,
}

impl NotesState {
    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.io.lock().unwrap_or_else(|e| e.into_inner())
    }
}

// ── small helpers ───────────────────────────────────────────────────────────

fn now_s(state: &AppState) -> DateTime<Utc> {
    let n = state.now();
    n.with_nanosecond(0).unwrap_or(n)
}

fn local_offset(now: DateTime<Utc>) -> FixedOffset {
    Local.from_utc_datetime(&now.naive_utc()).offset().fix()
}

fn kind_str(k: NoteKind) -> String {
    store::registry::enum_str(&k)
}

fn kind_of(s: &str) -> NoteKind {
    serde_json::from_value(serde_json::Value::String(s.to_string())).unwrap_or_default()
}

fn links_of(row: &NoteRow) -> Vec<ManuscriptAnchor> {
    serde_json::from_str(&row.links_json).unwrap_or_default()
}

fn not_found(id: &str) -> AppError {
    AppError::not_found("Note not found").with_detail(id.to_string())
}

fn project_root(state: &AppState, project_id: ProjectId) -> AppResult<PathBuf> {
    Ok(state.store.require_project(project_id)?.path)
}

fn emit(notifier: &dyn Notifier, project_id: ProjectId, ids: Vec<String>, removed: Vec<String>) {
    if ids.is_empty() && removed.is_empty() {
        return;
    }
    notifier.research_event(ResearchEvent::NotesChanged(NotesChanged {
        project_id: project_id.to_string(),
        ids,
        removed,
    }));
}

/// Size + mtime: cheap change detection for the index.
fn stamp(path: &Path) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    let mtime = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{}-{mtime}", m.len()))
}

// ── files ↔ index ───────────────────────────────────────────────────────────

fn row_for(project_id: ProjectId, rel: &str, note: &NoteFile, file_hash: String) -> NoteRow {
    let ix = markdown::analyze(&note.body);
    let m = &note.meta;
    NoteRow {
        project_id: project_id.to_string(),
        id: m.id.clone(),
        path: rel.to_string(),
        title: m.title.clone(),
        kind: kind_str(m.kind),
        paper: m.paper.clone(),
        page: m.page,
        highlight: m.highlight.clone(),
        pinned: m.pinned,
        tags: m.tags.clone(),
        created: m.created,
        updated: m.updated,
        excerpt: ix.excerpt,
        body: note.body.clone(),
        plain: ix.plain,
        links_json: serde_json::to_string(&m.links).unwrap_or_else(|_| "[]".into()),
        wikilinks: ix.wikilinks,
        cites: ix.cites,
        file_hash,
    }
}

/// Write a note file atomically; returns its new stamp.
fn write_note(root: &Path, rel: &str, note: &NoteFile) -> AppResult<String> {
    let abs = root.join(rel);
    if let Some(dir) = abs.parent() {
        std::fs::create_dir_all(dir)?;
    }
    tw_core::fsutil::write_atomic(&abs, note.to_text().as_bytes())?;
    Ok(stamp(&abs).unwrap_or_default())
}

/// Write + index one note.
fn store_note(store: &Store, project_id: ProjectId, root: &Path, rel: &str, note: &NoteFile) -> AppResult<NoteRow> {
    let hash = write_note(root, rel, note)?;
    let row = row_for(project_id, rel, note, hash);
    store.notes_upsert(row.clone())?;
    Ok(row)
}

/// A markdown file without frontmatter dropped into `notes/`: give it one.
fn adopt(abs: &Path, name: &str, text: &str) -> NoteFile {
    let mtime: DateTime<Utc> =
        std::fs::metadata(abs).and_then(|m| m.modified()).map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now());
    let mtime = mtime.with_nanosecond(0).unwrap_or(mtime);
    let id = NoteFile::id_from_file_name(name).map(str::to_string).unwrap_or_else(|| ulid::Ulid::new().to_string());
    let title = text
        .lines()
        .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| {
            let stem = name.trim_end_matches(".md");
            let stem = match NoteFile::id_from_file_name(name) {
                Some(id) => stem.strip_prefix(id).unwrap_or(stem).trim_start_matches('-'),
                None => stem,
            };
            let t = stem.replace(['-', '_'], " ").trim().to_string();
            if t.is_empty() { "Untitled".into() } else { t }
        });
    NoteFile {
        meta: NoteMeta {
            id,
            title,
            kind: NoteKind::General,
            paper: None,
            page: None,
            highlight: None,
            pinned: false,
            tags: Vec::new(),
            created: mtime,
            updated: mtime,
            links: Vec::new(),
            headline: None,
            relevance: library::Relevance::None,
            questions: Vec::new(),
            extra: Default::default(),
        },
        body: text.to_string(),
    }
}

/// Bring the index of one project in line with its `notes/` folder. Returns the
/// (changed, removed) note ids. Call with the [`NotesState`] lock held.
///
/// Paper notes (`notes/papers/<citekey>.md`, 02A) are Notes-area data for history and
/// restore but are not listable notes: they are not indexed here.
pub fn sync_project(store: &Store, project_id: ProjectId, root: &Path) -> AppResult<(Vec<String>, Vec<String>)> {
    let pid = project_id.to_string();
    let indexed = store.notes_hashes(&pid)?;
    let by_path: HashMap<&str, (&str, &str)> =
        indexed.iter().map(|(id, path, hash)| (path.as_str(), (id.as_str(), hash.as_str()))).collect();
    let mut names: Vec<String> = match std::fs::read_dir(root.join(NOTES_DIR)) {
        Ok(rd) => rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".md") && !n.starts_with('.'))
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();

    let mut seen: HashSet<String> = HashSet::new();
    let mut upserts = Vec::new();
    let mut changed = Vec::new();
    for name in names {
        let rel = format!("{NOTES_DIR}/{name}");
        let abs = root.join(&rel);
        let Some(st) = stamp(&abs) else { continue };
        if let Some((id, hash)) = by_path.get(rel.as_str())
            && *hash == st
            && !seen.contains(*id)
        {
            seen.insert(id.to_string());
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&abs) else { continue };
        let (mut note, mut dirty) = match NoteFile::parse(&text) {
            Ok(n) => (n, false),
            Err(ParseError::NoFrontmatter) => (adopt(&abs, &name, &text), true),
            Err(e) => {
                tracing::warn!(file = %rel, error = %e, "skipping unreadable note");
                continue;
            }
        };
        if note.meta.id.is_empty() || seen.contains(&note.meta.id) {
            // A copied file: give the copy its own id.
            note.meta.id = ulid::Ulid::new().to_string();
            dirty = true;
        }
        let hash = if dirty { write_note(root, &rel, &note)? } else { st };
        seen.insert(note.meta.id.clone());
        changed.push(note.meta.id.clone());
        upserts.push(row_for(project_id, &rel, &note, hash));
    }
    let removed: Vec<String> = indexed.iter().map(|(id, _, _)| id.clone()).filter(|id| !seen.contains(id)).collect();
    store.notes_apply(upserts, removed.iter().map(|id| (pid.clone(), id.clone())).collect())?;
    Ok((changed, removed))
}

/// The note's row + parsed file (syncing once if the index does not know it).
fn locate(store: &Store, project_id: ProjectId, root: &Path, id: &str) -> AppResult<(NoteRow, NoteFile)> {
    let pid = project_id.to_string();
    let row = match store.notes_get(&pid, id)? {
        Some(r) if root.join(&r.path).is_file() => r,
        _ => {
            sync_project(store, project_id, root)?;
            store.notes_get(&pid, id)?.ok_or_else(|| not_found(id))?
        }
    };
    let text = std::fs::read_to_string(root.join(&row.path)).map_err(|_| not_found(id))?;
    let note = NoteFile::parse(&text)
        .map_err(|e| AppError::invalid("This note's frontmatter can't be read").with_detail(e.to_string()))?;
    Ok((row, note))
}

// ── views ───────────────────────────────────────────────────────────────────

struct Manu {
    text: String,
    headings: Vec<(u8, u32)>,
    chapter: Option<usize>,
}

struct ProjectInfo {
    root: PathBuf,
    title: String,
    chapters: Vec<String>,
    /// Open editor buffers (path → text), newer than the disk.
    open: HashMap<String, String>,
}

/// Per-request caches (papers, chapter texts) for building list items / details.
struct Ctx {
    now: DateTime<Utc>,
    tz: FixedOffset,
    projects: HashMap<String, ProjectInfo>,
    papers: HashMap<(String, String), Option<Arc<PaperFile>>>,
    manus: HashMap<(String, String), Option<Arc<Manu>>>,
}

impl Ctx {
    fn new(now: DateTime<Utc>) -> Self {
        Ctx { now, tz: local_offset(now), projects: HashMap::new(), papers: HashMap::new(), manus: HashMap::new() }
    }

    fn add_project(&mut self, project_id: ProjectId, root: PathBuf, title: String, open: HashMap<String, String>) {
        let chapters = tw_core::project::Project::open(&root)
            .map(|p| p.manifest.outline.chapters.iter().map(|c| c.file.clone()).collect())
            .unwrap_or_default();
        self.projects.insert(project_id.to_string(), ProjectInfo { root, title, chapters, open });
    }

    fn paper(&mut self, pid: &str, key: &str) -> Option<Arc<PaperFile>> {
        let k = (pid.to_string(), key.to_string());
        if let Some(p) = self.papers.get(&k) {
            return p.clone();
        }
        let p = self
            .projects
            .get(pid)
            .and_then(|info| library::LibraryService::new(&info.root).paper(key).ok().map(Arc::new));
        self.papers.insert(k, p.clone());
        p
    }

    fn manu(&mut self, pid: &str, file: &str) -> Option<Arc<Manu>> {
        let k = (pid.to_string(), file.to_string());
        if let Some(m) = self.manus.get(&k) {
            return m.clone();
        }
        let m = self.projects.get(pid).and_then(|info| {
            let text = match info.open.get(file) {
                Some(t) => t.clone(),
                None => {
                    let abs = crate::services::files::resolve(&info.root, file).ok()?;
                    std::fs::read_to_string(abs).ok()?
                }
            };
            let headings = if doc_tools::Lang::is_prose_path(file) {
                let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
                doc_tools::headings(lang, &text).iter().map(|h| (h.level, h.line)).collect()
            } else {
                Vec::new()
            };
            let chapter = info.chapters.iter().position(|c| c == file).map(|i| i + 1);
            Some(Arc::new(Manu { text, headings, chapter }))
        });
        self.manus.insert(k, m.clone());
        m
    }

    fn usage(&mut self, pid: &str, a: &ManuscriptAnchor) -> UsageDto {
        let lost = |m: Option<&Manu>| UsageDto {
            label: anchor::usage_label(
                &a.file,
                m.and_then(|m| m.chapter),
                m.map(|m| &m.headings[..]).unwrap_or(&[]),
                a.line_hint,
            ),
            file: a.file.clone(),
            line: a.line_hint,
            offset: 0,
            lost: true,
        };
        let Some(m) = self.manu(pid, &a.file) else { return lost(None) };
        match anchor::resolve(&m.text, a) {
            Some(r) => UsageDto {
                label: anchor::usage_label(&a.file, m.chapter, &m.headings, r.line),
                file: a.file.clone(),
                line: r.line,
                offset: anchor::utf16_of_byte(&m.text, r.start),
                lost: false,
            },
            None => lost(Some(&m)),
        }
    }

    fn note_paper(&mut self, row: &NoteRow) -> Option<NotePaper> {
        let key = row.paper.as_deref()?;
        let p = self.paper(&row.project_id, key);
        Some(NotePaper {
            citekey: key.to_string(),
            title: p.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| key.to_string()),
            short: p.as_ref().map(|p| list::short_label(&p.authors, p.year)).unwrap_or_default(),
            page: row.page,
        })
    }

    fn item(&mut self, row: &NoteRow, tokens: &[String], with_project: bool) -> AppResult<NoteListItem> {
        let excerpt = list::search_excerpt(&row.excerpt, &row.plain, tokens);
        let anchor = links_of(row).first().map(|a| self.usage(&row.project_id, a));
        Ok(NoteListItem {
            project_id: row.project_id.parse()?,
            id: row.id.clone(),
            title: row.title.clone(),
            kind: kind_of(&row.kind),
            pinned: row.pinned,
            bucket: list::bucket(row.pinned, row.updated, self.now, self.tz),
            updated: row.updated,
            title_matches: list::match_ranges(&row.title, tokens),
            excerpt_matches: list::match_ranges(&excerpt, tokens),
            excerpt,
            paper: self.note_paper(row),
            anchor,
            project_title: if with_project {
                self.projects.get(&row.project_id).map(|p| p.title.clone())
            } else {
                None
            },
        })
    }

    fn detail(&mut self, store: &Store, row: &NoteRow, note: &NoteFile) -> AppResult<NoteDetail> {
        let item = self.item(row, &[], false)?;
        let links: Vec<UsageDto> = note.meta.links.iter().map(|a| self.usage(&row.project_id, a)).collect();
        let title = row.title.to_lowercase();
        let mut backlinks: Vec<Backlink> = store
            .notes_list(Some(&row.project_id))?
            .into_iter()
            .filter(|r| r.id != row.id && r.wikilinks.iter().any(|w| w.to_lowercase() == title))
            .map(|r| Backlink::Note { id: r.id, title: r.title })
            .collect();
        backlinks.extend(links.iter().filter(|u| !u.lost).map(|u| Backlink::Manuscript {
            file: u.file.clone(),
            line: u.line,
            offset: u.offset,
        }));
        let highlight = match (&note.meta.paper, &note.meta.highlight) {
            (Some(key), Some(hid)) => self.paper(&row.project_id, key).and_then(|p| {
                let h = p.highlights.iter().find(|h| &h.id == hid)?;
                let quotes = markdown::analyze(&note.body).quotes;
                let want = normalize_quote(&h.text);
                Some(QuotedHighlight {
                    citekey: key.clone(),
                    highlight_id: hid.clone(),
                    page: h.page,
                    matches_pdf: !want.is_empty() && quotes.iter().any(|q| normalize_quote(q) == want),
                })
            }),
            _ => None,
        };
        Ok(NoteDetail {
            item,
            path: row.path.clone(),
            body: note.body.clone(),
            tags: note.meta.tags.clone(),
            created: note.meta.created,
            links,
            backlinks,
            highlight,
        })
    }
}

/// Whitespace-collapsed, without surrounding quote marks / ellipses, ligatures and
/// soft hyphens resolved (PDF text vs. the quote typed into a note).
pub fn normalize_quote(s: &str) -> String {
    let s = s.replace('\u{fb01}', "fi").replace('\u{fb02}', "fl").replace('\u{ad}', "");
    let c = markdown::collapse_ws(&s);
    c.trim_matches(|ch: char| matches!(ch, '"' | '\'' | '“' | '”' | '„' | '‘' | '’' | '…' | ' ')).to_string()
}

async fn open_buffers(state: &AppState, project_id: ProjectId) -> HashMap<String, String> {
    match state.write.existing(project_id) {
        Some(s) => s.open_texts().await.into_iter().collect(),
        None => HashMap::new(),
    }
}

/// Current text of a project file (open buffer, else disk).
async fn text_of(state: &AppState, project_id: ProjectId, root: &Path, file: &str) -> AppResult<String> {
    let abs = crate::services::files::resolve(root, file)?;
    if let Some(s) = state.write.existing(project_id)
        && let Some(t) = s.text_opt(file).await
    {
        return Ok(t);
    }
    tw_core::fsutil::read_text(abs).map_err(|_| AppError::not_found("File not found").with_detail(file.to_string()))
}

// ── commands ────────────────────────────────────────────────────────────────

pub async fn list(state: &AppState, project_id: Option<ProjectId>, query: NotesQuery) -> AppResult<NotesPage> {
    let projects: Vec<(ProjectId, PathBuf, String)> = match project_id {
        Some(id) => {
            let p = state.store.require_project(id)?;
            vec![(id, p.path, p.title)]
        }
        None => {
            state.store.all_projects()?.into_iter().filter(|p| !p.missing).map(|p| (p.id, p.path, p.title)).collect()
        }
    };
    let mut open = HashMap::new();
    for (id, _, _) in &projects {
        open.insert(*id, open_buffers(state, *id).await);
    }
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    blocking(move || {
        let mut ctx = Ctx::new(now);
        {
            let _g = notes.lock();
            for (id, root, _) in &projects {
                if let Err(e) = sync_project(&store, *id, root) {
                    tracing::warn!(project = %id, error = %e, "notes sync failed");
                }
            }
        }
        for (id, root, title) in projects {
            ctx.add_project(id, root, title, open.remove(&id).unwrap_or_default());
        }
        let rows: Vec<NoteRow> = store
            .notes_list(project_id.map(|p| p.to_string()).as_deref())?
            .into_iter()
            .filter(|r| ctx.projects.contains_key(&r.project_id))
            .collect();
        build_page(&mut ctx, rows, &query, project_id.is_none())
    })
    .await
}

fn build_page(ctx: &mut Ctx, rows: Vec<NoteRow>, query: &NotesQuery, all_projects: bool) -> AppResult<NotesPage> {
    let mut counts = NotesCounts::default();
    for r in &rows {
        let kind = kind_of(&r.kind);
        counts.all += 1;
        counts.on_papers += list::filter_matches(NotesFilter::OnPapers, kind, r.paper.as_deref()) as u32;
        counts.ideas += (kind == NoteKind::Idea) as u32;
        counts.supervisor += (kind == NoteKind::Supervisor) as u32;
        counts.linked_to_papers += r.paper.is_some() as u32;
    }
    // 03B "This chapter": linked to the file, or about a paper the file cites.
    let chapter = query.chapter.as_deref().filter(|c| !c.is_empty());
    let in_chapter: Option<HashSet<String>> = chapter.map(|file| {
        let cited: HashSet<String> = rows
            .first()
            .and_then(|r| ctx.manu(&r.project_id, file))
            .map(|m| {
                let lang = doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst);
                doc_tools::references(lang, &m.text).into_iter().map(|r| r.key).collect()
            })
            .unwrap_or_default();
        rows.iter()
            .filter(|r| {
                links_of(r).iter().any(|a| a.file == file) || r.paper.as_ref().is_some_and(|p| cited.contains(p))
            })
            .map(|r| format!("{}/{}", r.project_id, r.id))
            .collect()
    });
    counts.this_chapter = in_chapter.as_ref().map(|s| s.len() as u32).unwrap_or(0);

    let tokens = query.search.as_deref().map(list::tokens).unwrap_or_default();
    let mut items = Vec::new();
    for r in &rows {
        if let Some(set) = &in_chapter
            && !set.contains(&format!("{}/{}", r.project_id, r.id))
        {
            continue;
        }
        if let Some(p) = query.paper.as_deref()
            && r.paper.as_deref() != Some(p)
        {
            continue;
        }
        if !list::filter_matches(query.filter, kind_of(&r.kind), r.paper.as_deref()) {
            continue;
        }
        if !tokens.is_empty() && !list::matches_all(&r.title, &r.plain, &tokens) {
            continue;
        }
        items.push(ctx.item(r, &tokens, all_projects)?);
    }
    Ok(NotesPage { items, counts })
}

pub async fn get(state: &AppState, project_id: ProjectId, id: String) -> AppResult<NoteDetail> {
    let p = state.store.require_project(project_id)?;
    let open = open_buffers(state, project_id).await;
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    blocking(move || {
        let (row, note) = {
            let _g = notes.lock();
            locate(&store, project_id, &p.path, &id)?
        };
        let mut ctx = Ctx::new(now);
        ctx.add_project(project_id, p.path, p.title, open);
        ctx.detail(&store, &row, &note)
    })
    .await
}

// ── Paper notes (02A): one note file per paper ──────────────────────────────

fn paper_note_dto(note: &NoteFile) -> PaperNoteDto {
    let n = notes::PaperNote::from_note(note);
    PaperNoteDto {
        headline: n.headline,
        relevance: n.relevance,
        summary: n.summary,
        questions: n.questions,
        edited: n.edited,
    }
}

/// "Abernathy et al. 2020" (the paper note's title, used by the Notes list/history).
fn paper_note_title(root: &Path, citekey: &str) -> String {
    LibraryService::new(root)
        .paper(citekey)
        .ok()
        .map(|p| list::short_label(&p.authors, p.year))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| citekey.to_string())
}

fn note_parse_error(e: ParseError) -> AppError {
    AppError::invalid("This paper note can't be read").with_detail(e.to_string())
}

/// The 02A paper note of `citekey` (`notes/papers/<citekey>.md`); empty when none yet.
pub async fn paper_note(state: &AppState, project_id: ProjectId, citekey: String) -> AppResult<PaperNoteDto> {
    let root = project_root(state, project_id)?;
    let notes = state.notes.clone();
    blocking(move || {
        let _g = notes.lock();
        let abs = root.join(notes::PaperNote::rel_path(&citekey));
        let text = match std::fs::read_to_string(&abs) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(PaperNoteDto::default()),
            Err(e) => return Err(e.into()),
        };
        NoteFile::parse(&text).map(|n| paper_note_dto(&n)).map_err(note_parse_error)
    })
    .await
}

/// Field-level update of the 02A paper note. The first edit creates the note file (as
/// Notes-area data, so it appears in History → Notes); a file that exists stays even
/// when every field is cleared.
pub async fn paper_note_update(
    state: &AppState,
    project_id: ProjectId,
    citekey: String,
    patch: PaperNotePatch,
) -> AppResult<PaperNoteDto> {
    let root = project_root(state, project_id)?;
    let now = now_s(state);
    let notes = state.notes.clone();
    let (dto, id, changed) = blocking(move || {
        let _g = notes.lock();
        let rel = notes::PaperNote::rel_path(&citekey);
        let abs = root.join(&rel);
        let exists = abs.is_file();
        let mut file = match std::fs::read_to_string(&abs) {
            Ok(t) => NoteFile::parse(&t).map_err(note_parse_error)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => NoteFile {
                meta: NoteMeta {
                    id: notes::new_id(),
                    title: paper_note_title(&root, &citekey),
                    kind: NoteKind::Paper,
                    paper: Some(citekey.clone()),
                    page: None,
                    highlight: None,
                    pinned: false,
                    tags: Vec::new(),
                    created: now,
                    updated: now,
                    links: Vec::new(),
                    headline: None,
                    relevance: library::Relevance::None,
                    questions: Vec::new(),
                    extra: Default::default(),
                },
                body: String::new(),
            },
            Err(e) => return Err(e.into()),
        };
        let mut pn = notes::PaperNote::from_note(&file);
        if let Some(h) = patch.headline {
            pn.headline = (!h.trim().is_empty()).then_some(h);
        }
        if let Some(r) = patch.relevance {
            pn.relevance = r;
        }
        if let Some(s) = patch.summary {
            pn.summary = (!s.trim().is_empty()).then_some(s);
        }
        if let Some(q) = patch.questions {
            pn.questions = q.into_iter().filter(|q| !q.text.trim().is_empty()).collect();
        }
        if pn.is_empty() && !exists {
            return Ok((PaperNoteDto::default(), file.meta.id, false));
        }
        pn.write_into(&mut file.meta, &mut file.body);
        file.meta.updated = now;
        // Not indexed: paper notes are history/restore data, not 07A list rows.
        write_note(&root, &rel, &file)?;
        Ok((paper_note_dto(&file), file.meta.id, true))
    })
    .await?;
    if changed {
        emit(&*state.notifier(), project_id, vec![id], Vec::new());
        state.vcs.note_edited(project_id);
    }
    Ok(dto)
}

pub async fn create(state: &AppState, project_id: ProjectId, note: NewNote) -> AppResult<NoteDetail> {
    let root = project_root(state, project_id)?;
    let link = match &note.link {
        Some(l) => {
            let text = text_of(state, project_id, &root, &l.file).await?;
            Some(anchor::anchor_from_input(&l.file, &text, l.offset, &l.exact))
        }
        None => None,
    };
    let now = now_s(state);
    let title = match note.title.trim() {
        "" => "Untitled".to_string(),
        t => t.to_string(),
    };
    let id = ulid::Ulid::new().to_string();
    let file = NoteFile {
        meta: NoteMeta {
            id: id.clone(),
            title: title.clone(),
            kind: note.kind,
            paper: note.paper.filter(|p| !p.is_empty()),
            page: note.page,
            highlight: note.highlight.filter(|h| !h.is_empty()),
            pinned: false,
            tags: Vec::new(),
            created: now,
            updated: now,
            links: link.into_iter().collect(),
            headline: None,
            relevance: library::Relevance::None,
            questions: Vec::new(),
            extra: Default::default(),
        },
        body: note.body,
    };
    let rel = NoteFile::rel_path(&id, &slugify(&title));
    let (store, notes) = (state.store.clone(), state.notes.clone());
    let root2 = root.clone();
    blocking(move || {
        let _g = notes.lock();
        store_note(&store, project_id, &root2, &rel, &file).map(|_| ())
    })
    .await?;
    emit(&*state.notifier(), project_id, vec![id.clone()], Vec::new());
    state.vcs.note_edited(project_id);
    get(state, project_id, id).await
}

pub async fn save(state: &AppState, project_id: ProjectId, id: String, body: String) -> AppResult<NoteSaved> {
    let root = project_root(state, project_id)?;
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    let id2 = id.clone();
    let (saved, changed) = blocking(move || {
        let _g = notes.lock();
        let (row, mut note) = locate(&store, project_id, &root, &id2)?;
        if note.body == body {
            return Ok((NoteSaved { id: id2, updated: note.meta.updated }, false));
        }
        note.body = body;
        note.meta.updated = now;
        store_note(&store, project_id, &root, &row.path, &note)?;
        Ok((NoteSaved { id: id2, updated: now }, true))
    })
    .await?;
    if changed {
        emit(&*state.notifier(), project_id, vec![id], Vec::new());
        state.vcs.note_edited(project_id);
    }
    Ok(saved)
}

/// A library cite key was renamed (`library_rename_citekey`): rewrite `@old` in note
/// bodies and move paper notes of `old` to `new`. Returns the ids of rewritten notes.
pub async fn rename_cite(state: &AppState, project_id: ProjectId, old: String, new: String) -> AppResult<Vec<String>> {
    let root = project_root(state, project_id)?;
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    let ids = blocking(move || {
        let _g = notes.lock();
        sync_project(&store, project_id, &root)?;
        let needle = format!("@{old}");
        let mut ids = Vec::new();
        for row in store.notes_list(Some(&project_id.to_string()))? {
            if !row.body.contains(&needle) && row.paper.as_deref() != Some(old.as_str()) {
                continue;
            }
            let Ok((row, mut note)) = locate(&store, project_id, &root, &row.id) else { continue };
            let body = library::service::replace_cite_mentions(&note.body, &old, &new);
            let paper = note.meta.paper.as_deref() == Some(old.as_str());
            if body == note.body && !paper {
                continue;
            }
            note.body = body;
            if paper {
                note.meta.paper = Some(new.clone());
            }
            // A new `updated` so open editors take the change instead of treating it as their echo.
            note.meta.updated = now;
            store_note(&store, project_id, &root, &row.path, &note)?;
            ids.push(row.id);
        }
        // The 02A paper note follows its paper's cite key.
        let from = notes::PaperNote::rel_path(&old);
        let to = notes::PaperNote::rel_path(&new);
        if let Ok(text) = std::fs::read_to_string(root.join(&from))
            && let Ok(mut note) = NoteFile::parse(&text)
        {
            note.meta.paper = Some(new.clone());
            note.meta.updated = now;
            note.body = library::service::replace_cite_mentions(&note.body, &old, &new);
            write_note(&root, &to, &note)?;
            let _ = std::fs::remove_file(root.join(&from));
            ids.push(note.meta.id);
        }
        Ok(ids)
    })
    .await?;
    emit(&*state.notifier(), project_id, ids.clone(), Vec::new());
    if !ids.is_empty() {
        state.vcs.note_edited(project_id);
    }
    Ok(ids)
}

pub async fn update(
    state: &AppState,
    project_id: ProjectId,
    id: String,
    patch: NoteMetaPatch,
) -> AppResult<NoteListItem> {
    let p = state.store.require_project(project_id)?;
    let open = open_buffers(state, project_id).await;
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    let id2 = id.clone();
    let (item, changed) = blocking(move || {
        let _g = notes.lock();
        let root = p.path.clone();
        let (row, mut note) = locate(&store, project_id, &root, &id2)?;
        let mut changed = vec![id2.clone()];
        let mut bump = false;
        let mut rel = row.path.clone();
        if let Some(t) = patch.title.as_deref().map(str::trim).filter(|t| !t.is_empty() && *t != note.meta.title) {
            let old = std::mem::replace(&mut note.meta.title, t.to_string());
            bump = true;
            // Keep the file name's slug in step with the title.
            let next = NoteFile::rel_path(&note.meta.id, &slugify(t));
            if next != rel && !root.join(&next).exists() {
                rel = next;
            }
            // `[[Old title]]` links in other notes follow the rename.
            for other in store.notes_list(Some(&project_id.to_string()))? {
                if other.id == id2 || !other.wikilinks.iter().any(|w| w == &old) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(root.join(&other.path)) else { continue };
                let Ok(mut on) = NoteFile::parse(&text) else { continue };
                if let Some(body) = markdown::rename_wikilinks(&on.body, &old, t) {
                    on.body = body;
                    store_note(&store, project_id, &root, &other.path, &on)?;
                    changed.push(other.id);
                }
            }
        }
        if let Some(k) = patch.kind
            && k != note.meta.kind
        {
            note.meta.kind = k;
            bump = true;
        }
        if let Some(tags) = patch.tags
            && tags != note.meta.tags
        {
            note.meta.tags = tags;
            bump = true;
        }
        if let Some(pinned) = patch.pinned {
            note.meta.pinned = pinned;
        }
        if bump {
            note.meta.updated = now;
        }
        let new_row = store_note(&store, project_id, &root, &rel, &note)?;
        if rel != row.path {
            let _ = std::fs::remove_file(root.join(&row.path));
        }
        let mut ctx = Ctx::new(now);
        ctx.add_project(project_id, root, p.title, open);
        Ok((ctx.item(&new_row, &[], false)?, changed))
    })
    .await?;
    emit(&*state.notifier(), project_id, changed, Vec::new());
    state.vcs.note_edited(project_id);
    Ok(item)
}

pub async fn delete(state: &AppState, project_id: ProjectId, id: String) -> AppResult<()> {
    let root = project_root(state, project_id)?;
    let (store, notes) = (state.store.clone(), state.notes.clone());
    let id2 = id.clone();
    blocking(move || {
        let _g = notes.lock();
        let (row, _) = locate(&store, project_id, &root, &id2)?;
        let abs = root.join(&row.path);
        let text = std::fs::read_to_string(&abs)?;
        crate::services::write::fileops::move_to_trash(&abs)?;
        store.notes_remove(&project_id.to_string(), &id2)?;
        notes
            .trash
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert((project_id, id2), Trashed { path: row.path, text });
        Ok(())
    })
    .await?;
    emit(&*state.notifier(), project_id, Vec::new(), vec![id]);
    state.vcs.note_edited(project_id);
    Ok(())
}

pub async fn restore(state: &AppState, project_id: ProjectId, id: String) -> AppResult<()> {
    let root = project_root(state, project_id)?;
    let (store, notes) = (state.store.clone(), state.notes.clone());
    let id2 = id.clone();
    blocking(move || {
        let _g = notes.lock();
        let t = notes
            .trash
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&(project_id, id2.clone()))
            .ok_or_else(|| AppError::not_found("This note can no longer be restored").with_detail(id2.clone()))?;
        let mut rel = t.path.clone();
        if root.join(&rel).exists() {
            let dir = root.join(NOTES_DIR);
            let name = crate::services::files::unique_name(&dir, rel.rsplit('/').next().unwrap_or(&rel));
            rel = format!("{NOTES_DIR}/{name}");
        }
        let abs = root.join(&rel);
        std::fs::create_dir_all(root.join(NOTES_DIR))?;
        tw_core::fsutil::write_atomic(&abs, t.text.as_bytes())?;
        sync_project(&store, project_id, &root).map(|_| ())
    })
    .await?;
    emit(&*state.notifier(), project_id, vec![id], Vec::new());
    state.vcs.note_edited(project_id);
    Ok(())
}

pub async fn move_to(state: &AppState, project_id: ProjectId, id: String, to: ProjectId) -> AppResult<String> {
    if to == project_id {
        return Ok(id);
    }
    let from_root = project_root(state, project_id)?;
    let to_root = project_root(state, to)?;
    let (store, notes, now) = (state.store.clone(), state.notes.clone(), now_s(state));
    let id2 = id.clone();
    let new_id = blocking(move || {
        let _g = notes.lock();
        let (row, mut note) = locate(&store, project_id, &from_root, &id2)?;
        sync_project(&store, to, &to_root)?;
        if store.notes_get(&to.to_string(), &note.meta.id)?.is_some() {
            note.meta.id = ulid::Ulid::new().to_string();
        }
        // Manuscript anchors point into the old project's chapters.
        note.meta.links.clear();
        note.meta.updated = now;
        let rel = NoteFile::rel_path(&note.meta.id, &slugify(&note.meta.title));
        store_note(&store, to, &to_root, &rel, &note)?;
        std::fs::remove_file(from_root.join(&row.path))?;
        store.notes_remove(&project_id.to_string(), &id2)?;
        Ok(note.meta.id)
    })
    .await?;
    let n = state.notifier();
    emit(&*n, project_id, Vec::new(), vec![id]);
    emit(&*n, to, vec![new_id.clone()], Vec::new());
    state.vcs.note_edited(project_id);
    state.vcs.note_edited(to);
    Ok(new_id)
}

/// Plain markdown for sharing: `# Title` + body (no frontmatter).
pub async fn export(state: &AppState, project_id: ProjectId, id: String, dest: String) -> AppResult<()> {
    let root = project_root(state, project_id)?;
    let dest = PathBuf::from(dest);
    if !dest.is_absolute() {
        return Err(AppError::invalid("Choose where to save the note").with_detail(dest.display().to_string()));
    }
    let (store, notes) = (state.store.clone(), state.notes.clone());
    blocking(move || {
        let (_, note) = {
            let _g = notes.lock();
            locate(&store, project_id, &root, &id)?
        };
        let body = note.body.trim_start_matches('\n');
        let text = format!("# {}\n\n{}", note.meta.title, body);
        tw_core::fsutil::write_atomic(&dest, text.as_bytes())?;
        Ok(())
    })
    .await
}

pub async fn titles(state: &AppState, project_id: ProjectId) -> AppResult<Vec<NoteTitle>> {
    let root = project_root(state, project_id)?;
    let (store, notes) = (state.store.clone(), state.notes.clone());
    blocking(move || {
        {
            let _g = notes.lock();
            sync_project(&store, project_id, &root)?;
        }
        let mut out: Vec<NoteTitle> = store
            .notes_list(Some(&project_id.to_string()))?
            .into_iter()
            .map(|r| NoteTitle { id: r.id, title: r.title })
            .collect();
        out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then(a.id.cmp(&b.id)));
        Ok(out)
    })
    .await
}

/// Relink (or, with `index == links.len()`, add) a manuscript anchor.
pub async fn relink(
    state: &AppState,
    project_id: ProjectId,
    id: String,
    index: u32,
    link: NoteLinkInput,
) -> AppResult<NoteDetail> {
    let root = project_root(state, project_id)?;
    let text = text_of(state, project_id, &root, &link.file).await?;
    let a = anchor::anchor_from_input(&link.file, &text, link.offset, &link.exact);
    let (store, notes) = (state.store.clone(), state.notes.clone());
    let id2 = id.clone();
    blocking(move || {
        let _g = notes.lock();
        let (row, mut note) = locate(&store, project_id, &root, &id2)?;
        let i = index as usize;
        match i.cmp(&note.meta.links.len()) {
            std::cmp::Ordering::Less => note.meta.links[i] = a,
            std::cmp::Ordering::Equal => note.meta.links.push(a),
            std::cmp::Ordering::Greater => return Err(AppError::invalid("No such link").with_detail(index.to_string())),
        }
        store_note(&store, project_id, &root, &row.path, &note).map(|_| ())
    })
    .await?;
    emit(&*state.notifier(), project_id, vec![id.clone()], Vec::new());
    state.vcs.note_edited(project_id);
    get(state, project_id, id).await
}

// ── watcher hook ────────────────────────────────────────────────────────────

/// Project watcher callback (`services::projects::watch`): external edits under
/// `notes/` re-sync the index; saved `.typ` files refresh drifted anchors. Emits
/// `notes://changed` for what changed.
pub fn on_fs_changed(
    notes: &NotesState,
    store: &Store,
    notifier: &dyn Notifier,
    project_id: ProjectId,
    root: &Path,
    paths: &[String],
) {
    let touches_notes = paths.iter().any(|p| p == NOTES_DIR || (p.starts_with("notes/") && p.ends_with(".md")));
    let docs: Vec<&str> = paths.iter().map(String::as_str).filter(|p| doc_tools::Lang::is_prose_path(p)).collect();
    if !touches_notes && docs.is_empty() {
        return;
    }
    let _g = notes.lock();
    let (mut changed, mut removed) = (Vec::new(), Vec::new());
    if touches_notes {
        match sync_project(store, project_id, root) {
            Ok((c, r)) => (changed, removed) = (c, r),
            Err(e) => tracing::warn!(error = %e, "notes sync failed"),
        }
    }
    if !docs.is_empty() {
        match refresh_anchors(store, project_id, root, &docs) {
            Ok(ids) => {
                for i in ids {
                    if !changed.contains(&i) {
                        changed.push(i);
                    }
                }
            }
            Err(e) => tracing::warn!(error = %e, "refreshing note anchors failed"),
        }
    }
    emit(notifier, project_id, changed, removed);
}

/// Re-resolve the anchors into `files` (as saved on disk); rewrite the selectors of
/// those found fuzzily or far from their hint. Returns the ids of rewritten notes.
pub fn refresh_anchors(store: &Store, project_id: ProjectId, root: &Path, files: &[&str]) -> AppResult<Vec<String>> {
    let mut texts: HashMap<&str, Option<String>> = HashMap::new();
    let mut out = Vec::new();
    for row in store.notes_list(Some(&project_id.to_string()))? {
        let links = links_of(&row);
        if !links.iter().any(|a| files.contains(&a.file.as_str())) {
            continue;
        }
        let mut next = links.clone();
        for (i, a) in links.iter().enumerate() {
            let Some(&file) = files.iter().find(|f| **f == a.file) else { continue };
            let text = texts.entry(file).or_insert_with(|| tw_core::fsutil::read_text(root.join(file)).ok());
            let Some(text) = text.as_deref() else { continue };
            let Some(r) = anchor::resolve(text, a) else { continue };
            if (r.exact && r.line.abs_diff(a.line_hint) <= MOORING_DRIFT_LINES) || r.end <= r.start {
                continue;
            }
            if let Some(fresh) = anchor::refreshed(a, text, &r) {
                next[i] = fresh;
            }
        }
        if next == links {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&row.path)) else { continue };
        let Ok(mut note) = NoteFile::parse(&text) else { continue };
        if note.meta.links != links {
            continue; // The index is behind the file; the next sync handles it.
        }
        note.meta.links = next;
        store_note(store, project_id, root, &row.path, &note)?;
        out.push(row.id);
    }
    Ok(out)
}

// ── Notes window (03D) ──────────────────────────────────────────────────────

pub async fn window_open(
    app: &tauri::AppHandle,
    state: &AppState,
    project_id: ProjectId,
    note_id: Option<String>,
) -> AppResult<()> {
    crate::window::open_notes_window(app, state, project_id, note_id)
}

pub async fn window_close(app: &tauri::AppHandle, project_id: ProjectId) -> AppResult<()> {
    crate::window::close_notes_window(app, project_id);
    Ok(())
}

pub async fn window_is_open(app: &tauri::AppHandle, project_id: ProjectId) -> AppResult<bool> {
    Ok(crate::window::notes_window(app, project_id).is_some())
}

#[cfg(test)]
#[path = "notes_tests.rs"]
mod tests;
