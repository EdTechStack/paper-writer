//! Notes index (Issue 3 §6; owner: slice `notes`): the `notes` table + `fts_notes`
//! (migration 0003). A rebuildable cache of `notes/*.md`; the `notes` crate parses the
//! files and the app's notes service keeps this in sync (file hash per row).
//!
//! For ⌘K (slice `search`): [`Store::notes_search`] runs an FTS5 prefix query.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, Row, params};
use tw_core::AppResult;

use crate::db::{DbResult, Store};
use crate::registry::ts;

/// One indexed note. JSON columns are kept as strings (the store does not depend on
/// the `notes` / `library` crates).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NoteRow {
    pub project_id: String,
    pub id: String,
    pub path: String,
    pub title: String,
    /// `paper` | `idea` | `supervisor` | `general`.
    pub kind: String,
    pub paper: Option<String>,
    pub page: Option<u32>,
    pub highlight: Option<String>,
    pub pinned: bool,
    pub tags: Vec<String>,
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
    pub excerpt: String,
    pub body: String,
    pub plain: String,
    /// `[ManuscriptAnchor]` as JSON.
    pub links_json: String,
    pub wikilinks: Vec<String>,
    pub cites: Vec<String>,
    pub file_hash: String,
}

/// An FTS hit for ⌘K.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteHit {
    pub project_id: String,
    pub id: String,
    pub title: String,
    /// FTS5 `snippet()` of the body with `\u{2}` / `\u{3}` around matches.
    pub snippet: String,
    /// bm25 (lower = better).
    pub rank: f64,
}

const COLUMNS: &str = "project_id, id, path, title, kind, paper, page, highlight, pinned, tags_json, created, \
    updated, excerpt, body, plain, links_json, wikilinks_json, cites_json, file_hash";

fn parse_ts(s: String) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)).unwrap_or_default()
}

fn json_vec(s: String) -> Vec<String> {
    serde_json::from_str(&s).unwrap_or_default()
}

fn row(r: &Row<'_>) -> rusqlite::Result<NoteRow> {
    Ok(NoteRow {
        project_id: r.get(0)?,
        id: r.get(1)?,
        path: r.get(2)?,
        title: r.get(3)?,
        kind: r.get(4)?,
        paper: r.get(5)?,
        page: r.get(6)?,
        highlight: r.get(7)?,
        pinned: r.get::<_, i64>(8)? != 0,
        tags: json_vec(r.get(9)?),
        created: parse_ts(r.get(10)?),
        updated: parse_ts(r.get(11)?),
        excerpt: r.get(12)?,
        body: r.get(13)?,
        plain: r.get(14)?,
        links_json: r.get(15)?,
        wikilinks: json_vec(r.get(16)?),
        cites: json_vec(r.get(17)?),
        file_hash: r.get(18)?,
    })
}

fn upsert_tx(c: &Connection, n: &NoteRow) -> rusqlite::Result<()> {
    c.execute(
        &format!(
            "INSERT OR REPLACE INTO notes ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, \
             ?14, ?15, ?16, ?17, ?18, ?19)"
        ),
        params![
            n.project_id,
            n.id,
            n.path,
            n.title,
            n.kind,
            n.paper,
            n.page,
            n.highlight,
            n.pinned as i64,
            serde_json::to_string(&n.tags).unwrap_or_else(|_| "[]".into()),
            ts(n.created),
            ts(n.updated),
            n.excerpt,
            n.body,
            n.plain,
            n.links_json,
            serde_json::to_string(&n.wikilinks).unwrap_or_else(|_| "[]".into()),
            serde_json::to_string(&n.cites).unwrap_or_else(|_| "[]".into()),
            n.file_hash,
        ],
    )?;
    c.execute("DELETE FROM fts_notes WHERE project_id = ?1 AND note_id = ?2", params![n.project_id, n.id])?;
    c.execute(
        "INSERT INTO fts_notes (project_id, note_id, title, body) VALUES (?1, ?2, ?3, ?4)",
        params![n.project_id, n.id, n.title, n.plain],
    )?;
    Ok(())
}

fn delete_tx(c: &Connection, project_id: &str, id: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM notes WHERE project_id = ?1 AND id = ?2", params![project_id, id])?;
    c.execute("DELETE FROM fts_notes WHERE project_id = ?1 AND note_id = ?2", params![project_id, id])?;
    Ok(())
}

/// `granularity token` → `"granularity"* "token"*` (every token, prefix match).
pub fn fts_query(query: &str) -> Option<String> {
    let parts: Vec<String> = query
        .split_whitespace()
        .map(|t| t.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect::<String>())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

impl Store {
    /// Insert/replace notes and remove `removed` ids, in one transaction.
    pub fn notes_apply(&self, upserts: Vec<NoteRow>, removed: Vec<(String, String)>) -> AppResult<()> {
        if upserts.is_empty() && removed.is_empty() {
            return Ok(());
        }
        self.write(move |c| {
            let tx = c.transaction().db()?;
            for n in &upserts {
                upsert_tx(&tx, n).db()?;
            }
            for (p, id) in &removed {
                delete_tx(&tx, p, id).db()?;
            }
            tx.commit().db()
        })
    }

    pub fn notes_upsert(&self, n: NoteRow) -> AppResult<()> {
        self.notes_apply(vec![n], Vec::new())
    }

    pub fn notes_remove(&self, project_id: &str, id: &str) -> AppResult<()> {
        self.notes_apply(Vec::new(), vec![(project_id.to_string(), id.to_string())])
    }

    /// Every note of a project (`None` = all projects), pinned first, newest first.
    pub fn notes_list(&self, project_id: Option<&str>) -> AppResult<Vec<NoteRow>> {
        let p = project_id.map(str::to_string);
        self.read(move |c| {
            let order = "ORDER BY pinned DESC, updated DESC, id DESC";
            let rows = match &p {
                Some(p) => {
                    let mut st =
                        c.prepare_cached(&format!("SELECT {COLUMNS} FROM notes WHERE project_id = ?1 {order}")).db()?;
                    st.query_map([p], row).db()?.collect::<rusqlite::Result<Vec<_>>>()
                }
                None => {
                    let mut st = c.prepare_cached(&format!("SELECT {COLUMNS} FROM notes {order}")).db()?;
                    st.query_map([], row).db()?.collect::<rusqlite::Result<Vec<_>>>()
                }
            };
            rows.db()
        })
    }

    pub fn notes_get(&self, project_id: &str, id: &str) -> AppResult<Option<NoteRow>> {
        let (p, id) = (project_id.to_string(), id.to_string());
        self.read(move |c| {
            let mut st =
                c.prepare_cached(&format!("SELECT {COLUMNS} FROM notes WHERE project_id = ?1 AND id = ?2")).db()?;
            let mut rows = st.query_map(params![p, id], row).db()?;
            rows.next().transpose().db()
        })
    }

    /// `(id, path, file_hash)` of every indexed note of a project (sync with the folder).
    pub fn notes_hashes(&self, project_id: &str) -> AppResult<Vec<(String, String, String)>> {
        let p = project_id.to_string();
        self.read(move |c| {
            let mut st = c.prepare_cached("SELECT id, path, file_hash FROM notes WHERE project_id = ?1").db()?;
            st.query_map([p], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .db()?
                .collect::<rusqlite::Result<Vec<_>>>()
                .db()
        })
    }

    /// FTS5 prefix search over titles and bodies (⌘K Notes section). `None` = all projects.
    pub fn notes_search(&self, project_id: Option<&str>, query: &str, limit: u32) -> AppResult<Vec<NoteHit>> {
        let Some(q) = fts_query(query) else { return Ok(Vec::new()) };
        let p = project_id.map(str::to_string);
        self.read(move |c| {
            let sql = "SELECT f.project_id, f.note_id, n.title, snippet(fts_notes, 3, char(2), char(3), '…', 12), \
                       bm25(fts_notes, 0.0, 0.0, 5.0, 1.0) AS rank
                       FROM fts_notes f JOIN notes n ON n.project_id = f.project_id AND n.id = f.note_id
                       WHERE fts_notes MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)
                       ORDER BY rank LIMIT ?3";
            let mut st = c.prepare_cached(sql).db()?;
            st.query_map(params![q, p, limit], |r| {
                Ok(NoteHit {
                    project_id: r.get(0)?,
                    id: r.get(1)?,
                    title: r.get(2)?,
                    snippet: r.get(3)?,
                    rank: r.get(4)?,
                })
            })
            .db()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .db()
        })
    }

    /// Drop the index of a project (forgotten / reindex from scratch).
    pub fn notes_clear(&self, project_id: &str) -> AppResult<()> {
        let p = project_id.to_string();
        self.write(move |c| {
            c.execute("DELETE FROM notes WHERE project_id = ?1", [&p]).db()?;
            c.execute("DELETE FROM fts_notes WHERE project_id = ?1", [&p]).db()?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(p: &str, id: &str, title: &str, plain: &str, pinned: bool, updated: &str) -> NoteRow {
        let t = DateTime::parse_from_rfc3339(updated).unwrap().with_timezone(&Utc);
        NoteRow {
            project_id: p.into(),
            id: id.into(),
            path: format!("notes/{id}-x.md"),
            title: title.into(),
            kind: "general".into(),
            pinned,
            created: t,
            updated: t,
            plain: plain.into(),
            body: plain.into(),
            links_json: "[]".into(),
            wikilinks: vec!["Other".into()],
            ..Default::default()
        }
    }

    #[test]
    fn upsert_list_search_remove() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::open(&tmp.path().join("app.db")).unwrap();
        s.notes_apply(
            vec![
                note(
                    "P1",
                    "A",
                    "Sequence vs. token retrieval",
                    "Retrieval granularity matters",
                    false,
                    "2026-11-07T12:00:00Z",
                ),
                note("P1", "B", "Supervisor meeting", "Ask Prof. Weber about Table 3.1", true, "2026-11-01T12:00:00Z"),
                note("P2", "C", "Granularité", "accents are folded", false, "2026-11-08T12:00:00Z"),
            ],
            vec![],
        )
        .unwrap();
        let p1 = s.notes_list(Some("P1")).unwrap();
        assert_eq!(p1.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["B", "A"]);
        assert_eq!(p1[1].wikilinks, vec!["Other"]);
        assert_eq!(s.notes_list(None).unwrap().len(), 3);

        let hits = s.notes_search(None, "granul", 10).unwrap();
        let ids: Vec<_> = hits.iter().map(|h| h.id.as_str()).collect();
        assert!(ids.contains(&"A") && ids.contains(&"C"), "{ids:?}");
        assert_eq!(s.notes_search(Some("P1"), "weber table", 10).unwrap()[0].id, "B");
        assert!(s.notes_search(Some("P1"), "nothing-here", 10).unwrap().is_empty());

        // Re-upsert replaces the FTS row too.
        let mut a = s.notes_get("P1", "A").unwrap().unwrap();
        a.plain = "now about chunking".into();
        s.notes_upsert(a).unwrap();
        assert!(s.notes_search(Some("P1"), "granularity", 10).unwrap().is_empty());
        assert_eq!(s.notes_search(Some("P1"), "chunk", 10).unwrap().len(), 1);

        s.notes_remove("P1", "A").unwrap();
        assert!(s.notes_get("P1", "A").unwrap().is_none());
        assert!(s.notes_search(Some("P1"), "chunk", 10).unwrap().is_empty());
        assert_eq!(s.notes_hashes("P1").unwrap().len(), 1);
        s.notes_clear("P1").unwrap();
        assert!(s.notes_list(Some("P1")).unwrap().is_empty());
    }

    #[test]
    fn fts_queries_are_sanitized() {
        assert_eq!(fts_query("gran token").unwrap(), "\"gran\"* \"token\"*");
        assert_eq!(fts_query("\"OR (x"), Some("\"OR\"* \"x\"*".into()));
        assert!(fts_query("  ()  ").is_none());
    }
}
