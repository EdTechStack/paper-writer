//! Library index (Issue 3 §1, §3; owner: slice `library`): `papers`, `highlights`,
//! `collections` and the FTS5 tables `fts_papers` / `fts_highlights` of migration 0002.
//! A cache of `library/papers/*.toml` (files are the truth); `crates/app`
//! (`services::library`) feeds it. FTS rows share the rowid of their base row
//! (`papers.rowid` = `fts_papers.rowid`, `highlights.rowid` = `fts_highlights.rowid`), so
//! upserts and deletes are point operations.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use library::dto::{authors_search_text, authors_short};
use library::model::{PaperFile, ReadingState};
use library::view::{
    AttachmentStatus, CiteCandidate, CitedChip, FilterCounts, HighlightMatch, LibraryFilter, LibraryPage, LibraryQuery,
    LibrarySort, PaperRow, SearchMatch, SearchScope,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use tw_core::project::CollectionDef;
use tw_core::{AppResult, ProjectId};

use crate::db::{DbResult, Store};
use crate::registry::{enum_str, ts};

/// One paper to index.
#[derive(Debug, Clone)]
pub struct IndexEntry {
    pub paper: PaperFile,
    /// Content hash of the `.toml` (unchanged files are skipped by the caller).
    pub file_hash: String,
}

const ROW_COLUMNS: &str = "p.project_id, p.citekey, p.title, p.authors_text, p.year, p.venue, p.reading_state, \
    p.percent, p.cited_in_json, p.highlight_count, p.note_count, p.added, p.pdf_sha, p.needs_review, pr.title";

impl Store {
    /// `citekey → file hash` of the indexed papers of a project.
    pub fn library_hashes(&self, project: ProjectId) -> AppResult<HashMap<String, String>> {
        self.read(|c| {
            let mut st = c.prepare_cached("SELECT citekey, file_hash FROM papers WHERE project_id = ?1").db()?;
            let rows = st.query_map([project.to_string()], |r| Ok((r.get(0)?, r.get(1)?))).db()?;
            rows.collect::<Result<_, _>>().db()
        })
    }

    /// Insert or update papers (row, highlights, FTS). Full text already indexed is kept.
    pub fn library_upsert(&self, project: ProjectId, entries: Vec<IndexEntry>) -> AppResult<()> {
        if entries.is_empty() {
            return Ok(());
        }
        self.write(move |c| {
            let tx = c.transaction().db()?;
            for e in &entries {
                upsert_paper(&tx, project, e)?;
            }
            tx.commit().db()
        })
    }

    /// Remove papers (row, highlights, FTS).
    pub fn library_delete(&self, project: ProjectId, citekeys: Vec<String>) -> AppResult<()> {
        if citekeys.is_empty() {
            return Ok(());
        }
        self.write(move |c| {
            let tx = c.transaction().db()?;
            for key in &citekeys {
                delete_paper(&tx, project, key)?;
            }
            tx.commit().db()
        })
    }

    /// Drop the whole library index of a project (rebuild).
    pub fn library_clear(&self, project: ProjectId) -> AppResult<()> {
        self.write(move |c| {
            let tx = c.transaction().db()?;
            let p = project.to_string();
            tx.execute("DELETE FROM fts_papers WHERE rowid IN (SELECT rowid FROM papers WHERE project_id = ?1)", [&p])
                .db()?;
            tx.execute(
                "DELETE FROM fts_highlights WHERE rowid IN (SELECT rowid FROM highlights WHERE project_id = ?1)",
                [&p],
            )
            .db()?;
            tx.execute("DELETE FROM papers WHERE project_id = ?1", [&p]).db()?;
            tx.execute("DELETE FROM highlights WHERE project_id = ?1", [&p]).db()?;
            tx.execute("DELETE FROM collections WHERE project_id = ?1", [&p]).db()?;
            tx.commit().db()
        })
    }

    /// Papers with a PDF whose full text is not indexed yet: `(citekey, sha16)`.
    pub fn library_missing_fulltext(&self, project: ProjectId) -> AppResult<Vec<(String, String)>> {
        self.read(|c| {
            let mut st = c
                .prepare_cached(
                    "SELECT p.citekey, p.pdf_sha FROM papers p JOIN fts_papers f ON f.rowid = p.rowid
                     WHERE p.project_id = ?1 AND p.pdf_sha IS NOT NULL AND f.fulltext = ''",
                )
                .db()?;
            let rows = st.query_map([project.to_string()], |r| Ok((r.get(0)?, r.get(1)?))).db()?;
            rows.collect::<Result<_, _>>().db()
        })
    }

    /// Store the extracted PDF text of a paper (`fts_papers.fulltext`).
    pub fn library_set_fulltext(&self, project: ProjectId, citekey: String, text: String) -> AppResult<()> {
        self.write(move |c| {
            let tx = c.transaction().db()?;
            let rowid: Option<i64> = tx
                .query_row(
                    "SELECT rowid FROM papers WHERE project_id = ?1 AND citekey = ?2",
                    params![project.to_string(), citekey],
                    |r| r.get(0),
                )
                .optional()
                .db()?;
            if let Some(rowid) = rowid {
                let cols: Option<(String, String, String, String, String)> = tx
                    .query_row(
                        "SELECT project_id, citekey, title, authors, abstract FROM fts_papers WHERE rowid = ?1",
                        [rowid],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                    )
                    .optional()
                    .db()?;
                if let Some((p, k, t, a, ab)) = cols {
                    tx.execute("DELETE FROM fts_papers WHERE rowid = ?1", [rowid]).db()?;
                    tx.execute(
                        "INSERT INTO fts_papers (rowid, project_id, citekey, title, authors, abstract, fulltext)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![rowid, p, k, t, a, ab, text],
                    )
                    .db()?;
                }
            }
            tx.commit().db()
        })
    }

    /// Replace the "Cited in" chips of every paper of a project (keys not in `cited` → none).
    pub fn library_set_cited(&self, project: ProjectId, cited: HashMap<String, Vec<CitedChip>>) -> AppResult<()> {
        self.write(move |c| {
            let tx = c.transaction().db()?;
            let p = project.to_string();
            let current: Vec<(String, String)> = {
                let mut st = tx.prepare("SELECT citekey, cited_in_json FROM papers WHERE project_id = ?1").db()?;
                let rows = st.query_map([&p], |r| Ok((r.get(0)?, r.get(1)?))).db()?;
                rows.collect::<Result<_, _>>().db()?
            };
            for (key, old) in current {
                let new = serde_json::to_string(cited.get(&key).map(Vec::as_slice).unwrap_or(&[])).unwrap_or_default();
                if new != old {
                    tx.execute(
                        "UPDATE papers SET cited_in_json = ?3 WHERE project_id = ?1 AND citekey = ?2",
                        params![p, key, new],
                    )
                    .db()?;
                }
            }
            tx.commit().db()
        })
    }

    /// Mirror `thesis.toml [[collections]]` (sidebar order).
    pub fn library_set_collections(&self, project: ProjectId, defs: Vec<CollectionDef>) -> AppResult<()> {
        self.write(move |c| {
            let tx = c.transaction().db()?;
            let p = project.to_string();
            tx.execute("DELETE FROM collections WHERE project_id = ?1", [&p]).db()?;
            for (i, d) in defs.iter().enumerate() {
                tx.execute(
                    "INSERT INTO collections (project_id, id, name, color, special, position) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![p, d.id, d.name, d.color, d.special.map(|s| enum_str(&s)), i as i64],
                )
                .db()?;
            }
            tx.commit().db()
        })
    }

    /// Papers per collection id.
    pub fn library_collection_counts(&self, project: ProjectId) -> AppResult<HashMap<String, u32>> {
        self.read(|c| {
            let mut st = c
                .prepare_cached(
                    "SELECT j.value, COUNT(*) FROM papers p, json_each(p.collections_json) j
                     WHERE p.project_id = ?1 GROUP BY j.value",
                )
                .db()?;
            let rows = st.query_map([project.to_string()], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u32))).db()?;
            rows.collect::<Result<_, _>>().db()
        })
    }

    /// Papers across every registered project (00B "All Papers" count).
    pub fn library_count_all(&self) -> AppResult<u32> {
        self.read(|c| {
            c.query_row(
                "SELECT COUNT(DISTINCT p.citekey) FROM papers p JOIN projects pr ON pr.id = p.project_id WHERE pr.missing = 0",
                [],
                |r| r.get::<_, i64>(0),
            )
            .db()
            .map(|n| n as u32)
        })
    }

    /// Notes across every registered project (00B "All Notes"; `notes` is filled by the notes slice).
    pub fn library_all_notes_count(&self) -> AppResult<u32> {
        self.read(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM notes n JOIN projects pr ON pr.id = n.project_id WHERE pr.missing = 0",
                [],
                |r| r.get::<_, i64>(0),
            )
            .db()
            .map(|n| n as u32)
        })
    }

    /// Rows of the given papers (order of `citekeys`; unknown keys skipped).
    pub fn library_rows(&self, project: ProjectId, citekeys: &[String]) -> AppResult<Vec<PaperRow>> {
        self.read(|c| {
            let mut st = c
                .prepare_cached(&format!(
                    "SELECT {ROW_COLUMNS} FROM papers p LEFT JOIN projects pr ON pr.id = p.project_id
                     WHERE p.project_id = ?1 AND p.citekey = ?2"
                ))
                .db()?;
            let mut out = Vec::with_capacity(citekeys.len());
            for k in citekeys {
                if let Some(row) = st.query_row(params![project.to_string(), k], row_to_paper).optional().db()? {
                    out.push(row);
                }
            }
            Ok(out)
        })
    }

    /// `@` candidates (03I) in recently-added order.
    pub fn library_cite_candidates(&self, project: ProjectId) -> AppResult<Vec<CiteCandidate>> {
        self.read(|c| {
            let mut st = c
                .prepare_cached(
                    "SELECT p.citekey, p.title, p.authors_text, p.year, p.venue, p.highlight_count, p.pdf_sha,
                            f.authors, p.reading_state
                     FROM papers p LEFT JOIN fts_papers f ON f.rowid = p.rowid
                     WHERE p.project_id = ?1 ORDER BY p.added DESC, p.citekey",
                )
                .db()?;
            let rows = st
                .query_map([project.to_string()], |r| {
                    let authors_short: String = r.get(2)?;
                    let all: Option<String> = r.get(7)?;
                    Ok(CiteCandidate {
                        citekey: r.get(0)?,
                        title: r.get(1)?,
                        authors_short: etal_from_short(&authors_short),
                        authors: family_names(all.as_deref().unwrap_or(&authors_short)),
                        year: r.get(3)?,
                        venue: r.get(4)?,
                        highlight_count: r.get::<_, i64>(5)? as u32,
                        has_pdf: r.get::<_, Option<String>>(6)?.is_some(),
                        reading: serde_json::from_value(serde_json::Value::String(r.get(8)?))
                            .unwrap_or(ReadingState::Unread),
                    })
                })
                .db()?;
            rows.collect::<Result<_, _>>().db()
        })
    }

    /// 01D: (in progress, most recently opened first; Up next = unread papers of the queue
    /// collection in `queue_position` order).
    pub fn library_reading_keys(
        &self,
        project: ProjectId,
        queue: Option<String>,
    ) -> AppResult<(Vec<String>, Vec<String>)> {
        self.read(|c| {
            let collect = |sql: &str, args: &[&dyn rusqlite::ToSql]| -> AppResult<Vec<String>> {
                let mut st = c.prepare_cached(sql).db()?;
                let rows = st.query_map(args, |r| r.get(0)).db()?;
                rows.collect::<Result<_, _>>().db()
            };
            let p = project.to_string();
            let in_progress = collect(
                "SELECT citekey FROM papers WHERE project_id = ?1 AND reading_state = 'in_progress'
                 ORDER BY last_opened IS NULL, last_opened DESC, added DESC",
                &[&p],
            )?;
            let up_next = match queue {
                Some(q) => collect(
                    "SELECT citekey FROM papers p WHERE project_id = ?1 AND reading_state = 'unread'
                       AND EXISTS (SELECT 1 FROM json_each(p.collections_json) j WHERE j.value = ?2)
                     ORDER BY queue_position IS NULL, queue_position, added DESC",
                    &[&p, &q],
                )?,
                None => Vec::new(),
            };
            Ok((in_progress, up_next))
        })
    }

    /// Notes about a paper (`notes.paper`, filled by the notes slice): `(id, title)`.
    pub fn library_paper_notes(&self, project: ProjectId, citekey: &str) -> AppResult<Vec<(String, String)>> {
        self.read(|c| {
            let mut st = c
                .prepare_cached(
                    "SELECT id, title FROM notes WHERE project_id = ?1 AND paper = ?2 ORDER BY updated DESC",
                )
                .db()?;
            let rows = st.query_map(params![project.to_string(), citekey], |r| Ok((r.get(0)?, r.get(1)?))).db()?;
            rows.collect::<Result<_, _>>().db()
        })
    }

    /// Library table / grid / 01E search; `project: None` = All Papers (00G).
    pub fn library_list(&self, project: Option<ProjectId>, q: &LibraryQuery) -> AppResult<LibraryPage> {
        self.read(|c| list(c, project, q))
    }
}

fn upsert_paper(tx: &Transaction, project: ProjectId, e: &IndexEntry) -> AppResult<()> {
    let p = &e.paper;
    let pid = project.to_string();
    let issues: Vec<String> = library::health::paper_issues(p).iter().map(|i| enum_str(&i.kind)).collect();
    let highlight_notes =
        p.highlights.iter().filter(|h| h.note.as_deref().is_some_and(|n| !n.trim().is_empty())).count();
    let pdf = p.primary_pdf();
    tx.execute(
        "INSERT INTO papers (project_id, citekey, title, authors_text, year, venue, entry_type, doi, arxiv, pdf_sha,
            page_count, reading_state, percent, last_opened, queue_position, added, highlight_count, note_count,
            collections_json, needs_fix_json, needs_review, file_hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)
         ON CONFLICT(project_id, citekey) DO UPDATE SET
            title = excluded.title, authors_text = excluded.authors_text, year = excluded.year,
            venue = excluded.venue, entry_type = excluded.entry_type, doi = excluded.doi, arxiv = excluded.arxiv,
            pdf_sha = excluded.pdf_sha, page_count = excluded.page_count, reading_state = excluded.reading_state,
            percent = excluded.percent, last_opened = excluded.last_opened, queue_position = excluded.queue_position,
            added = excluded.added, highlight_count = excluded.highlight_count, note_count = excluded.note_count,
            collections_json = excluded.collections_json, needs_fix_json = excluded.needs_fix_json,
            needs_review = excluded.needs_review, file_hash = excluded.file_hash",
        params![
            pid,
            p.citekey,
            p.title,
            authors_short(&p.authors),
            p.year,
            p.venue,
            p.entry_type,
            p.doi,
            p.arxiv,
            pdf.map(|a| a.sha.clone()),
            pdf.map(|a| a.pages).filter(|n| *n > 0),
            enum_str(&p.reading.state),
            p.reading.percent,
            p.reading.last_opened.map(ts),
            p.reading.queue_position,
            ts(p.added),
            p.highlights.len() as i64,
            highlight_notes as i64,
            serde_json::to_string(&p.collections).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&issues).unwrap_or_else(|_| "[]".into()),
            p.needs_review,
            e.file_hash,
        ],
    )
    .db()?;
    let rowid: i64 = tx
        .query_row("SELECT rowid FROM papers WHERE project_id = ?1 AND citekey = ?2", params![pid, p.citekey], |r| {
            r.get(0)
        })
        .db()?;
    let fulltext: String = tx
        .query_row("SELECT fulltext FROM fts_papers WHERE rowid = ?1", [rowid], |r| r.get(0))
        .optional()
        .db()?
        .unwrap_or_default();
    tx.execute("DELETE FROM fts_papers WHERE rowid = ?1", [rowid]).db()?;
    tx.execute(
        "INSERT INTO fts_papers (rowid, project_id, citekey, title, authors, abstract, fulltext)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            rowid,
            pid,
            p.citekey,
            p.title,
            authors_search_text(&p.authors),
            p.abstract_text.clone().unwrap_or_default(),
            fulltext
        ],
    )
    .db()?;

    tx.execute(
        "DELETE FROM fts_highlights WHERE rowid IN (SELECT rowid FROM highlights WHERE project_id = ?1 AND citekey = ?2)",
        params![pid, p.citekey],
    )
    .db()?;
    tx.execute("DELETE FROM highlights WHERE project_id = ?1 AND citekey = ?2", params![pid, p.citekey]).db()?;
    for h in &p.highlights {
        tx.execute(
            "INSERT OR REPLACE INTO highlights (project_id, citekey, id, color, page, text, note, section, created)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![pid, p.citekey, h.id, enum_str(&h.color), h.page, h.text, h.note, h.section, ts(h.created)],
        )
        .db()?;
        let hid = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO fts_highlights (rowid, project_id, citekey, highlight_id, text, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![hid, pid, p.citekey, h.id, h.text, h.note.clone().unwrap_or_default()],
        )
        .db()?;
    }
    Ok(())
}

fn delete_paper(tx: &Transaction, project: ProjectId, key: &str) -> AppResult<()> {
    let pid = project.to_string();
    tx.execute(
        "DELETE FROM fts_papers WHERE rowid IN (SELECT rowid FROM papers WHERE project_id = ?1 AND citekey = ?2)",
        params![pid, key],
    )
    .db()?;
    tx.execute(
        "DELETE FROM fts_highlights WHERE rowid IN (SELECT rowid FROM highlights WHERE project_id = ?1 AND citekey = ?2)",
        params![pid, key],
    )
    .db()?;
    tx.execute("DELETE FROM highlights WHERE project_id = ?1 AND citekey = ?2", params![pid, key]).db()?;
    tx.execute("DELETE FROM papers WHERE project_id = ?1 AND citekey = ?2", params![pid, key]).db()?;
    Ok(())
}

fn parse_ts(s: Option<String>) -> Option<DateTime<Utc>> {
    s.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|d| d.with_timezone(&Utc))
}

fn row_to_paper(r: &Row) -> rusqlite::Result<PaperRow> {
    let pid: String = r.get(0)?;
    let state: String = r.get(6)?;
    let cited: String = r.get(8)?;
    let sha: Option<String> = r.get(12)?;
    let project_id: ProjectId = pid.parse().unwrap_or_default();
    Ok(PaperRow {
        project_id,
        citekey: r.get(1)?,
        title: r.get(2)?,
        authors_short: r.get(3)?,
        year: r.get(4)?,
        venue: r.get(5)?,
        reading: serde_json::from_value(serde_json::Value::String(state)).unwrap_or(ReadingState::Unread),
        percent: r.get::<_, i64>(7)? as u32,
        cited_in: if cited == "[]" { Vec::new() } else { serde_json::from_str(&cited).unwrap_or_default() },
        highlight_count: r.get::<_, i64>(9)? as u32,
        note_count: r.get::<_, i64>(10)? as u32,
        added: parse_ts(r.get(11)?).unwrap_or_default(),
        thumb_url: sha.as_ref().map(|s| format!("twthumb://paper/{pid}/{s}")),
        has_pdf: sha.is_some(),
        attachment_status: AttachmentStatus::Present,
        pdf_sha: sha,
        is_new: false,
        needs_review: r.get(13)?,
        project_title: r.get(14)?,
        search_match: None,
    })
}

/// "Abernathy, Ferraro, Hargrove, et al." → "Abernathy et al.".
pub(crate) fn etal_from_short(s: &str) -> String {
    let names: Vec<&str> = s.split(", ").filter(|n| *n != "et al.").collect();
    match names.as_slice() {
        [] => String::new(),
        [a] => (*a).to_string(),
        [a, b] if !s.contains("et al.") => format!("{a} and {b}"),
        [a, ..] => format!("{a} et al."),
    }
}

/// Family names from the FTS authors column ("Dario Abernathy, Sven Ferraro").
fn family_names(s: &str) -> Vec<String> {
    s.split(", ")
        .filter(|n| !n.is_empty() && *n != "et al.")
        .map(|n| n.rsplit(' ').next().unwrap_or(n).to_string())
        .collect()
}

// ── Listing & search ───────────────────────────────────────────────────────

fn list(c: &Connection, project: Option<ProjectId>, q: &LibraryQuery) -> AppResult<LibraryPage> {
    let mut wheres: Vec<String> = vec!["pr.missing = 0".into()];
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(p) = project {
        args.push(p.to_string().into());
        wheres.push(format!("p.project_id = ?{}", args.len()));
    }
    if let Some(col) = q.collection.as_deref().filter(|c| !c.is_empty()) {
        args.push(col.to_string().into());
        wheres.push(format!("EXISTS (SELECT 1 FROM json_each(p.collections_json) j WHERE j.value = ?{})", args.len()));
    }
    let base_where = wheres.join(" AND ");

    // Segmented counts for the current scope (collection), ignoring filter + search.
    let counts = c
        .query_row(
            &format!(
                "SELECT COUNT(DISTINCT p.citekey),
                    COUNT(DISTINCT CASE WHEN p.reading_state = 'unread' THEN p.citekey END),
                    COUNT(DISTINCT CASE WHEN p.highlight_count > 0 THEN p.citekey END),
                    COUNT(DISTINCT CASE WHEN p.cited_in_json != '[]' THEN p.citekey END)
                 FROM papers p JOIN projects pr ON pr.id = p.project_id WHERE {base_where}"
            ),
            rusqlite::params_from_iter(args.iter()),
            |r| {
                Ok(FilterCounts {
                    all: r.get::<_, i64>(0)? as u32,
                    unread: r.get::<_, i64>(1)? as u32,
                    annotated: r.get::<_, i64>(2)? as u32,
                    cited: r.get::<_, i64>(3)? as u32,
                })
            },
        )
        .db()?;
    let highlight_count: u32 = {
        let (w, a): (String, Vec<rusqlite::types::Value>) = match project {
            Some(p) => ("p.project_id = ?1 AND pr.missing = 0".into(), vec![p.to_string().into()]),
            None => ("pr.missing = 0".into(), vec![]),
        };
        c.query_row(
            &format!("SELECT COALESCE(SUM(p.highlight_count), 0) FROM papers p JOIN projects pr ON pr.id = p.project_id WHERE {w}"),
            rusqlite::params_from_iter(a.iter()),
            |r| r.get::<_, i64>(0),
        )
        .db()? as u32
    };

    let mut filtered = wheres.clone();
    match q.filter {
        LibraryFilter::All => {}
        LibraryFilter::Unread => filtered.push("p.reading_state = 'unread'".into()),
        LibraryFilter::Annotated => filtered.push("p.highlight_count > 0".into()),
        LibraryFilter::Cited => filtered.push("p.cited_in_json != '[]'".into()),
    }

    let search = q.search.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let tokens = search.map(search_tokens).unwrap_or_default();
    if search.is_some() && tokens.is_empty() {
        return Ok(LibraryPage {
            rows: Vec::new(),
            total: counts.all,
            highlight_count,
            counts,
            importing: 0,
            missing_pdfs: 0,
        });
    }

    let order = match (q.sort, q.reverse) {
        (LibrarySort::Added, false) => "p.added DESC, p.citekey",
        (LibrarySort::Added, true) => "p.added ASC, p.citekey",
        (LibrarySort::Title, false) => "p.title COLLATE NOCASE ASC, p.citekey",
        (LibrarySort::Title, true) => "p.title COLLATE NOCASE DESC, p.citekey",
        (LibrarySort::Year, false) => "p.year IS NULL, p.year DESC, p.added DESC",
        (LibrarySort::Year, true) => "p.year IS NULL, p.year ASC, p.added DESC",
        (LibrarySort::Read, false) => {
            "CASE p.reading_state WHEN 'done' THEN 2 WHEN 'in_progress' THEN 1 ELSE 0 END DESC, p.percent DESC, p.added DESC"
        }
        (LibrarySort::Read, true) => {
            "CASE p.reading_state WHEN 'done' THEN 2 WHEN 'in_progress' THEN 1 ELSE 0 END ASC, p.percent ASC, p.added DESC"
        }
    };

    // Search: FTS first, then only the matching rows are loaded.
    let hits = match search {
        Some(_) => {
            let hits = search_hits(c, project, &tokens, &q.scopes)?;
            if hits.fields.is_empty() && hits.highlights.is_empty() {
                return Ok(LibraryPage {
                    rows: Vec::new(),
                    total: counts.all,
                    highlight_count,
                    counts,
                    importing: 0,
                    missing_pdfs: 0,
                });
            }
            let ids: Vec<i64> = hits.fields.keys().chain(hits.highlights.keys()).copied().collect();
            args.push(serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into()).into());
            filtered.push(format!("p.rowid IN (SELECT value FROM json_each(?{}))", args.len()));
            Some(hits)
        }
        None => None,
    };

    let sql = format!(
        "SELECT {ROW_COLUMNS}, p.rowid FROM papers p JOIN projects pr ON pr.id = p.project_id
         WHERE {} ORDER BY {order}",
        filtered.join(" AND ")
    );
    let mut st = c.prepare_cached(&sql).db()?;
    let rows: Vec<(PaperRow, i64)> = st
        .query_map(rusqlite::params_from_iter(args.iter()), |r| Ok((row_to_paper(r)?, r.get::<_, i64>(15)?)))
        .db()?
        .collect::<Result<_, _>>()
        .db()?;

    let mut rows = match hits {
        Some(hits) => rank_search(rows, hits, &tokens, &q.scopes),
        None => rows.into_iter().map(|(r, _)| r).collect(),
    };
    if project.is_none() {
        // All Papers (00G): one row per paper (cite key); the first project in sort order wins.
        let mut seen = std::collections::HashSet::new();
        rows.retain(|r| seen.insert(r.citekey.clone()));
    }
    Ok(LibraryPage { rows, total: counts.all, highlight_count, counts, importing: 0, missing_pdfs: 0 })
}

/// FTS hits by paper rowid: field score (bm25, lower = better) and best highlight.
struct SearchHits {
    fields: HashMap<i64, f64>,
    highlights: HashMap<i64, (f64, HighlightMatch)>,
}

fn scope_on(scopes: &[SearchScope], s: SearchScope) -> bool {
    scopes.is_empty() || scopes.contains(&s)
}

/// Lowercased search words (letters/digits).
pub fn search_tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(str::to_lowercase).collect()
}

/// FTS5 MATCH expression: every token as a prefix phrase, AND-ed, optionally column-filtered.
pub fn fts_query(tokens: &[String], columns: &[&str]) -> String {
    let body = tokens.iter().map(|t| format!("\"{}\"*", t.replace('"', "\"\""))).collect::<Vec<_>>().join(" ");
    if columns.is_empty() { body } else { format!("{{{}}} : ({body})", columns.join(" ")) }
}

fn search_hits(
    c: &Connection,
    project: Option<ProjectId>,
    tokens: &[String],
    scopes: &[SearchScope],
) -> AppResult<SearchHits> {
    let mut hits = SearchHits { fields: HashMap::new(), highlights: HashMap::new() };
    let mut columns = Vec::new();
    for (scope, col) in
        [(SearchScope::Title, "title"), (SearchScope::Authors, "authors"), (SearchScope::Abstract, "abstract")]
    {
        if scope_on(scopes, scope) {
            columns.push(col);
        }
    }
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    let project_filter = |alias: &str| match project {
        Some(_) => format!("AND {alias}project_id = ?2"),
        None => String::new(),
    };

    if !columns.is_empty() {
        args.push(fts_query(tokens, &columns).into());
        if let Some(p) = project {
            args.push(p.to_string().into());
        }
        let sql = format!(
            "SELECT rowid, bm25(fts_papers, 0, 0, 10.0, 4.0, 1.0, 0.0) FROM fts_papers WHERE fts_papers MATCH ?1 {}",
            project_filter("")
        );
        let mut st = c.prepare_cached(&sql).db()?;
        let rows = st
            .query_map(rusqlite::params_from_iter(args.iter()), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))
            .db()?;
        for row in rows {
            let (id, score) = row.db()?;
            hits.fields.insert(id, score);
        }
    }

    if scope_on(scopes, SearchScope::Highlights) {
        args.clear();
        args.push(fts_query(tokens, &["text", "note"]).into());
        if let Some(p) = project {
            args.push(p.to_string().into());
        }
        let sql = format!(
            "SELECT p.rowid, f.highlight_id, f.text, bm25(fts_highlights, 0, 0, 0, 2.0, 1.0), h.page, h.color
             FROM fts_highlights f
             JOIN highlights h ON h.rowid = f.rowid
             JOIN papers p ON p.project_id = h.project_id AND p.citekey = h.citekey
             WHERE fts_highlights MATCH ?1 {}",
            project_filter("f.")
        );
        let mut st = c.prepare_cached(&sql).db()?;
        let rows = st
            .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .db()?;
        // Best (lowest bm25) highlight per paper; snippets only for the winners.
        let mut best: HashMap<i64, (f64, String, String, u32, String)> = HashMap::new();
        for row in rows {
            let (id, hid, text, score, page, color) = row.db()?;
            if best.get(&id).is_none_or(|b| score < b.0) {
                best.insert(id, (score, hid, text, page as u32, color));
            }
        }
        for (id, (score, hid, text, page, color)) in best {
            // Snippet + ranges are made in `rank_search`, only for rows that show the line.
            let color = serde_json::from_value(serde_json::Value::String(color)).unwrap_or_default();
            hits.highlights
                .insert(id, (score, HighlightMatch { highlight_id: hid, text, ranges: Vec::new(), page, color }));
        }
    }
    Ok(hits)
}

/// Order search results: exact title-word hits first, then bm25; rows found only through
/// a highlight come after field hits and carry the highlight line (01E).
fn rank_search(
    rows: Vec<(PaperRow, i64)>,
    mut hits: SearchHits,
    tokens: &[String],
    scopes: &[SearchScope],
) -> Vec<PaperRow> {
    let mut out: Vec<(f64, usize, PaperRow)> = Vec::with_capacity(rows.len());
    for (i, (mut row, rowid)) in rows.into_iter().enumerate() {
        let field = hits.fields.get(&rowid).copied();
        let high = hits.highlights.remove(&rowid);
        if field.is_none() && high.is_none() {
            continue;
        }
        let title = if scope_on(scopes, SearchScope::Title) { match_ranges(&row.title, tokens) } else { Vec::new() };
        let authors =
            if scope_on(scopes, SearchScope::Authors) { match_ranges(&row.authors_short, tokens) } else { Vec::new() };
        let score = match field {
            Some(s) if !title.is_empty() => s - 1000.0,
            Some(s) => s,
            None => 1000.0 + high.as_ref().map_or(0.0, |h| h.0),
        };
        let highlight = if title.is_empty() {
            high.map(|(_, mut h)| {
                (h.text, h.ranges) = snippet(&h.text, tokens);
                h
            })
        } else {
            None
        };
        row.search_match = Some(SearchMatch { title, authors, highlight });
        out.push((score, i, row));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out.into_iter().map(|(_, _, r)| r).collect()
}

/// `[start, end)` UTF-16 ranges where a token matches at the start of a word
/// (case- and diacritics-insensitive), merged.
pub fn match_ranges(hay: &str, tokens: &[String]) -> Vec<[u32; 2]> {
    let toks: Vec<Vec<char>> = tokens.iter().map(|t| t.chars().map(fold_char).collect()).collect();
    let mut folded: Vec<char> = Vec::with_capacity(hay.len());
    let mut utf16_at: Vec<u32> = Vec::with_capacity(hay.len() + 1);
    let mut n = 0u32;
    for c in hay.chars() {
        folded.push(fold_char(c));
        utf16_at.push(n);
        n += c.len_utf16() as u32;
    }
    utf16_at.push(n);
    let mut ranges: Vec<[u32; 2]> = Vec::new();
    for i in 0..folded.len() {
        if i > 0 && folded[i - 1].is_alphanumeric() {
            continue; // matches start at word starts
        }
        for tc in &toks {
            if i + tc.len() <= folded.len() && folded[i..i + tc.len()] == tc[..] {
                ranges.push([utf16_at[i], utf16_at[i + tc.len()]]);
            }
        }
    }
    ranges.sort();
    let mut merged: Vec<[u32; 2]> = Vec::new();
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r[0] <= last[1] => last[1] = last[1].max(r[1]),
            _ => merged.push(r),
        }
    }
    merged
}

pub(crate) fn fold_char(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let f = library::citekey::fold(&c.to_string());
    f.chars().next().map(|c| c.to_ascii_lowercase()).unwrap_or_else(|| c.to_lowercase().next().unwrap_or(c))
}

/// Snippet around the first match ("…retrieval over a document index…") + its ranges.
pub fn snippet(text: &str, tokens: &[String]) -> (String, Vec<[u32; 2]>) {
    const BEFORE: usize = 40;
    const AFTER: usize = 90;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let ranges = match_ranges(&text, tokens);
    let Some(first) = ranges.first() else {
        let s: String = text.chars().take(BEFORE + AFTER).collect();
        let more = text.chars().count() > BEFORE + AFTER;
        return (if more { format!("{s}…") } else { s }, Vec::new());
    };
    // Work in chars (UTF-16 ranges are recomputed on the snippet).
    let units: Vec<char> = text.chars().collect();
    let mut u16_to_char = Vec::new();
    for (i, c) in units.iter().enumerate() {
        for _ in 0..c.len_utf16() {
            u16_to_char.push(i);
        }
    }
    let start_char = u16_to_char.get(first[0] as usize).copied().unwrap_or(0);
    let mut from = start_char.saturating_sub(BEFORE);
    // Start at a word boundary.
    if from > 0 {
        while from < start_char && units[from - 1] != ' ' {
            from += 1;
        }
    }
    let to = (start_char + AFTER).min(units.len());
    let mut s: String = units[from..to].iter().collect();
    if from > 0 {
        s.insert(0, '…');
    }
    if to < units.len() {
        s.push('…');
    }
    let r = match_ranges(&s, tokens);
    (s, r)
}

#[cfg(test)]
mod tests;
