//! History cache (Issue 4 §2.1; owner: slice `vcs`): parsed commits keyed by
//! `(project_id, commit_id)` (migration 0005). The store does not depend on `vcs`;
//! the app keeps the parsed entry as JSON in `data_json`.

use rusqlite::{Row, params};
use tw_core::AppResult;

use crate::db::{DbResult, Store};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryRow {
    pub project_id: String,
    pub commit_id: String,
    /// `writing` | `notes` | `papers`.
    pub area: String,
    pub kind: String,
    pub version: Option<u32>,
    /// RFC 3339 (UTC).
    pub time: String,
    pub title: String,
    pub data_json: String,
}

const COLUMNS: &str = "project_id, commit_id, area, kind, version, time, title, data_json";

fn row(r: &Row<'_>) -> rusqlite::Result<HistoryRow> {
    Ok(HistoryRow {
        project_id: r.get(0)?,
        commit_id: r.get(1)?,
        area: r.get(2)?,
        kind: r.get(3)?,
        version: r.get(4)?,
        time: r.get(5)?,
        title: r.get(6)?,
        data_json: r.get(7)?,
    })
}

impl Store {
    /// Insert or replace cached entries (one transaction).
    pub fn history_put(&self, rows: Vec<HistoryRow>) -> AppResult<()> {
        if rows.is_empty() {
            return Ok(());
        }
        self.write(move |c| {
            let tx = c.transaction().db()?;
            {
                let mut st = tx
                    .prepare_cached(&format!(
                        "INSERT OR REPLACE INTO history ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"
                    ))
                    .db()?;
                for r in &rows {
                    st.execute(params![
                        r.project_id,
                        r.commit_id,
                        r.area,
                        r.kind,
                        r.version,
                        r.time,
                        r.title,
                        r.data_json
                    ])
                    .db()?;
                }
            }
            tx.commit().db()
        })
    }

    pub fn history_get(&self, project_id: &str, commit_id: &str) -> AppResult<Option<HistoryRow>> {
        let (p, id) = (project_id.to_string(), commit_id.to_string());
        self.read(move |c| {
            let mut st = c
                .prepare_cached(&format!("SELECT {COLUMNS} FROM history WHERE project_id = ?1 AND commit_id = ?2"))
                .db()?;
            let mut rows = st.query_map(params![p, id], row).db()?;
            rows.next().transpose().db()
        })
    }

    /// Every cached entry of a project (loaded into memory once per History session).
    pub fn history_all(&self, project_id: &str) -> AppResult<Vec<HistoryRow>> {
        let p = project_id.to_string();
        self.read(move |c| {
            let mut st = c.prepare_cached(&format!("SELECT {COLUMNS} FROM history WHERE project_id = ?1")).db()?;
            st.query_map([p], row).db()?.collect::<rusqlite::Result<Vec<_>>>().db()
        })
    }

    /// Highest cached milestone number of a project.
    pub fn history_max_version(&self, project_id: &str) -> AppResult<Option<u32>> {
        let p = project_id.to_string();
        self.read(move |c| {
            c.query_row("SELECT MAX(version) FROM history WHERE project_id = ?1", [p], |r| r.get(0)).db()
        })
    }

    pub fn history_clear(&self, project_id: &str) -> AppResult<()> {
        let p = project_id.to_string();
        self.write(move |c| c.execute("DELETE FROM history WHERE project_id = ?1", [p]).map(|_| ()).db())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn put_get_max_clear() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("app.db")).unwrap();
        let r = |id: &str, v: Option<u32>| HistoryRow {
            project_id: "p".into(),
            commit_id: id.into(),
            area: "writing".into(),
            kind: "autosave".into(),
            version: v,
            time: "2026-11-05T13:32:00Z".into(),
            title: "t".into(),
            data_json: "{}".into(),
        };
        store.history_put(vec![r("a", Some(23)), r("b", Some(24)), r("c", None)]).unwrap();
        assert_eq!(store.history_get("p", "b").unwrap().unwrap().version, Some(24));
        assert_eq!(store.history_get("p", "zz").unwrap(), None);
        assert_eq!(store.history_max_version("p").unwrap(), Some(24));
        assert_eq!(store.history_max_version("q").unwrap(), None);
        assert_eq!(store.history_all("p").unwrap().len(), 3);
        store.history_clear("p").unwrap();
        assert!(store.history_all("p").unwrap().is_empty());
    }
}
