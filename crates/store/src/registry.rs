//! Project registry: the `projects` table (overview §5.3). Rows are a cache of each
//! project's `thesis.toml` (re-derivable via `reindex_project`) plus registry-only
//! state: last opened, engine page count, missing flag.

use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Serialize, de::DeserializeOwned};
use tw_core::{
    AppError, AppResult, ProjectId,
    project::{ProjectCounts, ProjectFilter, ProjectKind, ProjectSort, ProjectStatus, ProjectSummary},
};

use crate::db::{DbResult, Store};

const COLUMNS: &str = "id, path, title, short_title, kind, status, engine, engine_version, template_id, \
    template_variant, language, field, due, last_opened, last_edited, thumbnail_rev, word_count, page_count, \
    chapter_progress_json, current_chapter, missing, read_only";

/// "Recent" = most recently opened or edited, whichever is later.
const RECENT: &str = "MAX(COALESCE(last_opened, ''), COALESCE(last_edited, added)) DESC";

/// RFC 3339 with second precision and `Z`, so stored timestamps sort as strings.
pub fn ts(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn parse_ts(s: Option<String>) -> Option<DateTime<Utc>> {
    s.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|d| d.with_timezone(&Utc))
}

/// Serde name of a unit enum variant (`ProjectKind::MastersThesis` → `masters-thesis`).
pub fn enum_str<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

fn parse_enum<T: DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

fn thesis_kinds_sql() -> String {
    ProjectKind::ALL
        .iter()
        .filter(|k| k.is_thesis())
        .map(|k| format!("'{}'", enum_str(k)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn filter_sql(filter: ProjectFilter) -> String {
    let archived = format!("status = '{}'", enum_str(&ProjectStatus::Archived));
    let active = format!("status != '{}'", enum_str(&ProjectStatus::Archived));
    match filter {
        ProjectFilter::All => active,
        ProjectFilter::Theses => format!("{active} AND kind IN ({})", thesis_kinds_sql()),
        ProjectFilter::PapersReports => format!("{active} AND kind NOT IN ({})", thesis_kinds_sql()),
        ProjectFilter::Archive => archived,
    }
}

fn sort_sql(sort: ProjectSort) -> String {
    match sort {
        ProjectSort::Recent => format!("{RECENT}, title COLLATE NOCASE"),
        ProjectSort::DueDate => format!("due IS NULL, due ASC, {RECENT}"),
        ProjectSort::Alphabetical => "title COLLATE NOCASE ASC, id".into(),
    }
}

fn row_to_summary(r: &Row<'_>) -> rusqlite::Result<ProjectSummary> {
    let id: String = r.get("id")?;
    let path: String = r.get("path")?;
    let kind: String = r.get("kind")?;
    let status: String = r.get("status")?;
    let engine: String = r.get("engine")?;
    let language: String = r.get("language")?;
    let due: Option<String> = r.get("due")?;
    let thumbnail_rev: Option<String> = r.get("thumbnail_rev")?;
    let progress: String = r.get("chapter_progress_json")?;
    let status: ProjectStatus = parse_enum(&status).unwrap_or_default();
    let engine = parse_enum(&engine).unwrap_or_default();
    let id: ProjectId = id.parse().map_err(|_| rusqlite::Error::InvalidColumnName("id".into()))?;
    Ok(ProjectSummary {
        thumbnail_url: thumbnail_rev.map(|rev| format!("twthumb://project/{id}?h={rev}")),
        id,
        path: PathBuf::from(path),
        title: r.get("title")?,
        short_title: r.get("short_title")?,
        kind: parse_enum(&kind).unwrap_or(ProjectKind::Paper),
        status,
        engine,
        engine_version: r.get("engine_version")?,
        template_id: r.get("template_id")?,
        template_variant: r.get("template_variant")?,
        language: parse_enum(&language).unwrap_or_default(),
        field: r.get("field")?,
        due: due.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()),
        last_opened: parse_ts(r.get("last_opened")?),
        last_edited: parse_ts(r.get("last_edited")?),
        word_count: r.get("word_count")?,
        page_count: r.get("page_count")?,
        chapter_progress: serde_json::from_str(&progress).unwrap_or_default(),
        current_chapter: r.get("current_chapter")?,
        missing: r.get::<_, i64>("missing")? != 0,
        archived: status == ProjectStatus::Archived,
        read_only: r.get::<_, i64>("read_only")? != 0,
    })
}

fn query_list(c: &Connection, where_sql: &str, order_sql: &str) -> AppResult<Vec<ProjectSummary>> {
    let sql = format!("SELECT {COLUMNS} FROM projects WHERE {where_sql} ORDER BY {order_sql}");
    let mut stmt = c.prepare_cached(&sql).db()?;
    let rows = stmt.query_map([], row_to_summary).db()?;
    rows.collect::<rusqlite::Result<Vec<_>>>().db()
}

impl Store {
    /// Insert or refresh a project from its (re)indexed summary. Manifest-derived and
    /// index fields are overwritten; registry-only state (`last_opened`, `page_count`
    /// unless given) is only taken from `s` on first insert.
    pub fn upsert_project(&self, s: &ProjectSummary, thumbnail_rev: Option<String>) -> AppResult<()> {
        self.upsert(s, thumbnail_rev, false).map(|_| ())
    }

    /// Like [`Self::upsert_project`], but only for a project that is still registered: a
    /// background refresh (thumbnail, pull) that finishes after the user removed the project
    /// must not bring it back. Returns whether the row was refreshed.
    pub fn refresh_project(&self, s: &ProjectSummary, thumbnail_rev: Option<String>) -> AppResult<bool> {
        self.upsert(s, thumbnail_rev, true)
    }

    fn upsert(&self, s: &ProjectSummary, thumbnail_rev: Option<String>, only_existing: bool) -> AppResult<bool> {
        let s = s.clone();
        let now = ts(Utc::now());
        self.write(move |c| {
            let tx = c.transaction().db()?;
            if only_existing {
                let exists = tx
                    .query_row("SELECT 1 FROM projects WHERE id = ?1", [s.id.to_string()], |_| Ok(()))
                    .optional()
                    .db()?
                    .is_some();
                if !exists {
                    return Ok(false);
                }
            }
            let path = s.path.to_string_lossy().to_string();
            // A folder can only be one project: drop stale rows for the same path.
            tx.execute("DELETE FROM projects WHERE path = ?1 AND id != ?2", params![path, s.id.to_string()]).db()?;
            tx.execute(
                "INSERT INTO projects (id, path, title, short_title, kind, status, engine, engine_version, template_id,
                    template_variant, language, field, due, added, last_opened, last_edited, thumbnail_rev, word_count,
                    page_count, chapter_progress_json, current_chapter, missing, read_only)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, 0, ?22)
                 ON CONFLICT(id) DO UPDATE SET
                    path = excluded.path, title = excluded.title, short_title = excluded.short_title,
                    kind = excluded.kind, status = excluded.status, engine = excluded.engine,
                    engine_version = excluded.engine_version, template_id = excluded.template_id,
                    template_variant = excluded.template_variant, language = excluded.language,
                    field = excluded.field, due = excluded.due, last_edited = excluded.last_edited,
                    thumbnail_rev = excluded.thumbnail_rev, word_count = excluded.word_count,
                    page_count = COALESCE(excluded.page_count, projects.page_count),
                    chapter_progress_json = excluded.chapter_progress_json,
                    current_chapter = excluded.current_chapter, missing = 0, read_only = excluded.read_only",
                params![
                    s.id.to_string(),
                    path,
                    s.title,
                    s.short_title,
                    enum_str(&s.kind),
                    enum_str(&s.status),
                    enum_str(&s.engine),
                    s.engine_version,
                    s.template_id,
                    s.template_variant,
                    enum_str(&s.language),
                    s.field,
                    s.due.map(|d| d.format("%Y-%m-%d").to_string()),
                    now,
                    s.last_opened.map(ts),
                    s.last_edited.map(ts),
                    thumbnail_rev,
                    s.word_count,
                    s.page_count,
                    serde_json::to_string(&s.chapter_progress).unwrap_or_else(|_| "[]".into()),
                    s.current_chapter,
                    s.read_only as i64,
                ],
            )
            .db()?;
            tx.commit().db()?;
            Ok(true)
        })
    }

    /// Remove from the list (never deletes files).
    pub fn remove_project(&self, id: ProjectId) -> AppResult<bool> {
        self.write(move |c| Ok(c.execute("DELETE FROM projects WHERE id = ?1", [id.to_string()]).db()? > 0))
    }

    pub fn get_project(&self, id: ProjectId) -> AppResult<Option<ProjectSummary>> {
        self.read(|c| {
            c.query_row(&format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"), [id.to_string()], row_to_summary)
                .optional()
                .db()
        })
    }

    pub fn require_project(&self, id: ProjectId) -> AppResult<ProjectSummary> {
        self.get_project(id)?.ok_or_else(|| AppError::not_found("Project not found"))
    }

    pub fn project_by_path(&self, path: &Path) -> AppResult<Option<ProjectSummary>> {
        let p = path.to_string_lossy().to_string();
        self.read(|c| {
            c.query_row(&format!("SELECT {COLUMNS} FROM projects WHERE path = ?1"), [p], row_to_summary).optional().db()
        })
    }

    pub fn list_projects(&self, filter: ProjectFilter, sort: ProjectSort) -> AppResult<Vec<ProjectSummary>> {
        self.read(|c| query_list(c, &filter_sql(filter), &sort_sql(sort)))
    }

    /// Every row including archived ones (palette, path verification).
    pub fn all_projects(&self) -> AppResult<Vec<ProjectSummary>> {
        self.read(|c| query_list(c, "1 = 1", &sort_sql(ProjectSort::Recent)))
    }

    /// The "Continue where you left off" project: most recently opened, not archived, not missing.
    pub fn recent_project(&self) -> AppResult<Option<ProjectSummary>> {
        let where_sql = format!("{} AND last_opened IS NOT NULL AND missing = 0", filter_sql(ProjectFilter::All));
        self.read(|c| Ok(query_list(c, &where_sql, "last_opened DESC")?.into_iter().next()))
    }

    /// The project created last (highest `added`), archived allowed, missing skipped.
    pub fn last_created_project(&self) -> AppResult<Option<ProjectSummary>> {
        self.read(|c| Ok(query_list(c, "missing = 0", "added DESC")?.into_iter().next()))
    }

    /// Sidebar counts. ACROSS PROJECTS counts stay 0 here (Issue 3 fills papers/notes).
    pub fn project_counts(&self) -> AppResult<ProjectCounts> {
        let sql = format!(
            "SELECT
                COALESCE(SUM(CASE WHEN {all} THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN {theses} THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN {papers} THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN {archive} THEN 1 ELSE 0 END), 0)
             FROM projects",
            all = filter_sql(ProjectFilter::All),
            theses = filter_sql(ProjectFilter::Theses),
            papers = filter_sql(ProjectFilter::PapersReports),
            archive = filter_sql(ProjectFilter::Archive),
        );
        self.read(|c| {
            c.query_row(&sql, [], |r| {
                Ok(ProjectCounts {
                    all: r.get(0)?,
                    theses: r.get(1)?,
                    papers_reports: r.get(2)?,
                    archive: r.get(3)?,
                    ..Default::default()
                })
            })
            .db()
        })
    }

    /// Record that the project was opened now (drives "Recent" and the hero card).
    pub fn touch_project(&self, id: ProjectId, at: DateTime<Utc>) -> AppResult<()> {
        self.exec_one("UPDATE projects SET last_opened = ?2 WHERE id = ?1", id, ts(at))
    }

    /// Registry side of `projects_set_status` / `projects_archive` (the caller also writes thesis.toml).
    pub fn set_project_status(&self, id: ProjectId, status: ProjectStatus) -> AppResult<()> {
        self.exec_one("UPDATE projects SET status = ?2 WHERE id = ?1", id, enum_str(&status))
    }

    /// Page count reported by the engine after a compile.
    pub fn set_page_count(&self, id: ProjectId, pages: Option<u32>) -> AppResult<()> {
        self.exec_one("UPDATE projects SET page_count = ?2 WHERE id = ?1", id, pages)
    }

    pub fn set_thumbnail_rev(&self, id: ProjectId, rev: Option<String>) -> AppResult<()> {
        self.exec_one("UPDATE projects SET thumbnail_rev = ?2 WHERE id = ?1", id, rev)
    }

    /// Point a moved project at its new folder ("Locate…").
    pub fn set_project_path(&self, id: ProjectId, path: &Path) -> AppResult<()> {
        self.exec_one(
            "UPDATE projects SET path = ?2, missing = 0 WHERE id = ?1",
            id,
            path.to_string_lossy().to_string(),
        )
    }

    /// Startup check: flag rows whose folder (or thesis.toml) disappeared, unflag ones that came back.
    /// Returns how many rows changed state.
    pub fn verify_project_paths(&self) -> AppResult<usize> {
        let rows: Vec<(String, String, bool)> = self.read(|c| {
            let mut stmt = c.prepare("SELECT id, path, missing FROM projects").db()?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0))).db()?;
            rows.collect::<rusqlite::Result<Vec<_>>>().db()
        })?;
        let changes: Vec<(String, bool)> = rows
            .into_iter()
            .filter_map(|(id, path, was_missing)| {
                let missing = !Path::new(&path).join(tw_core::project::MANIFEST_FILE).is_file();
                (missing != was_missing).then_some((id, missing))
            })
            .collect();
        let n = changes.len();
        if n > 0 {
            self.write(move |c| {
                let tx = c.transaction().db()?;
                for (id, missing) in changes {
                    tx.execute("UPDATE projects SET missing = ?2 WHERE id = ?1", params![id, missing as i64]).db()?;
                }
                tx.commit().db()
            })?;
        }
        Ok(n)
    }

    fn exec_one<V: rusqlite::ToSql + Send + 'static>(&self, sql: &'static str, id: ProjectId, v: V) -> AppResult<()> {
        let changed = self.write(move |c| c.execute(sql, params![id.to_string(), v]).db())?;
        if changed == 0 { Err(AppError::not_found("Project not found")) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::project::{EngineKind, Language};

    fn summary(n: u8, title: &str, kind: ProjectKind, status: ProjectStatus) -> ProjectSummary {
        ProjectSummary {
            id: format!("01JC8ZK6Q3MZ2T5YH0A1B2C3D{n}").parse().unwrap(),
            path: format!("/nonexistent/p{n}").into(),
            title: title.into(),
            short_title: None,
            kind,
            status,
            engine: EngineKind::Typst,
            engine_version: "0.15.1".into(),
            template_id: "plain-report".into(),
            template_variant: None,
            language: Language::En,
            field: None,
            due: None,
            last_opened: None,
            last_edited: None,
            word_count: None,
            page_count: None,
            chapter_progress: vec![],
            current_chapter: None,
            thumbnail_url: None,
            missing: false,
            archived: status == ProjectStatus::Archived,
            read_only: false,
        }
    }

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    fn seeded() -> (tempfile::TempDir, Store) {
        use ProjectKind::*;
        use ProjectStatus::*;
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("app.db")).unwrap();
        let mut rows = vec![
            summary(1, "When to Retrieve", MastersThesis, Writing),
            summary(2, "Sparse vs. Dense Retrieval", SeminarReport, Writing),
            summary(3, "evaluating RAG", Paper, Writing),
            summary(4, "Neural Ranking", BachelorsThesis, Submitted),
            summary(5, "Exposé", Expose, Submitted),
            summary(6, "Old lab report", SeminarReport, Archived),
        ];
        rows[0].due = NaiveDate::from_ymd_opt(2027, 2, 14);
        rows[2].due = NaiveDate::from_ymd_opt(2026, 12, 1);
        rows[0].last_edited = Some(at("2026-11-05T09:40:00Z"));
        rows[1].last_edited = Some(at("2026-11-03T15:00:00Z"));
        rows[2].last_edited = Some(at("2026-10-28T11:00:00Z"));
        rows[3].last_edited = Some(at("2024-07-15T12:00:00Z"));
        rows[4].last_edited = Some(at("2026-09-20T12:00:00Z"));
        rows[5].last_edited = Some(at("2024-02-01T12:00:00Z"));
        rows[1].engine = EngineKind::Latex;
        rows[1].read_only = true; // foreign folder without [engine.latex]
        for r in &rows {
            store.upsert_project(r, None).unwrap();
        }
        (tmp, store)
    }

    fn titles(v: &[ProjectSummary]) -> Vec<&str> {
        v.iter().map(|p| p.title.as_str()).collect()
    }

    #[test]
    fn filters_and_counts() {
        let (_tmp, s) = seeded();
        let c = s.project_counts().unwrap();
        assert_eq!((c.all, c.theses, c.papers_reports, c.archive), (5, 3, 2, 1));
        let list = |f| s.list_projects(f, ProjectSort::Alphabetical).unwrap();
        assert_eq!(list(ProjectFilter::All).len(), 5);
        assert_eq!(titles(&list(ProjectFilter::Theses)), ["Exposé", "Neural Ranking", "When to Retrieve"]);
        assert_eq!(titles(&list(ProjectFilter::PapersReports)), ["evaluating RAG", "Sparse vs. Dense Retrieval"]);
        let archive = list(ProjectFilter::Archive);
        assert_eq!(titles(&archive), ["Old lab report"]);
        assert!(archive[0].archived);
        assert!(list(ProjectFilter::PapersReports)[1].read_only, "foreign LaTeX folder is read-only");

        let mut editable = summary(7, "LaTeX thesis", ProjectKind::MastersThesis, ProjectStatus::Writing);
        editable.engine = EngineKind::Latex;
        editable.read_only = false;
        s.upsert_project(&editable, None).unwrap();
        let row = s.require_project(editable.id).unwrap();
        assert!(!row.read_only, "app-made LaTeX stays editable");
    }

    #[test]
    fn sorts() {
        let (_tmp, s) = seeded();
        let recent = s.list_projects(ProjectFilter::All, ProjectSort::Recent).unwrap();
        assert_eq!(
            titles(&recent),
            ["When to Retrieve", "Sparse vs. Dense Retrieval", "evaluating RAG", "Exposé", "Neural Ranking"]
        );
        let due = s.list_projects(ProjectFilter::All, ProjectSort::DueDate).unwrap();
        assert_eq!(titles(&due)[..3], ["evaluating RAG", "When to Retrieve", "Sparse vs. Dense Retrieval"]);
        let az = s.list_projects(ProjectFilter::All, ProjectSort::Alphabetical).unwrap();
        assert_eq!(titles(&az)[0], "evaluating RAG", "case-insensitive");

        // Opening a project moves it to the top of Recent.
        let expose = recent[3].id;
        s.touch_project(expose, at("2026-11-06T08:00:00Z")).unwrap();
        let recent = s.list_projects(ProjectFilter::All, ProjectSort::Recent).unwrap();
        assert_eq!(recent[0].id, expose);
        assert_eq!(s.recent_project().unwrap().unwrap().id, expose);
    }

    #[test]
    fn status_archive_remove() {
        let (_tmp, s) = seeded();
        let all = s.list_projects(ProjectFilter::All, ProjectSort::Recent).unwrap();
        let id = all[0].id;
        s.set_project_status(id, ProjectStatus::Archived).unwrap();
        assert_eq!(s.project_counts().unwrap().archive, 2);
        assert!(s.get_project(id).unwrap().unwrap().archived);
        s.set_project_status(id, ProjectStatus::Submitted).unwrap();
        assert_eq!(s.get_project(id).unwrap().unwrap().status, ProjectStatus::Submitted);
        assert!(s.remove_project(id).unwrap());
        assert!(s.get_project(id).unwrap().is_none());
        assert_eq!(s.project_counts().unwrap().all, 4);
        assert!(s.touch_project(id, Utc::now()).is_err());
    }

    #[test]
    fn refresh_never_resurrects_a_removed_project() {
        let (_tmp, s) = seeded();
        let mut p = s.list_projects(ProjectFilter::All, ProjectSort::Recent).unwrap().remove(0);
        p.title = "Refreshed".into();
        assert!(s.refresh_project(&p, None).unwrap());
        assert_eq!(s.get_project(p.id).unwrap().unwrap().title, "Refreshed");
        assert!(s.remove_project(p.id).unwrap());
        // A background job (thumbnail, pull) finishing after the removal must not re-add it.
        assert!(!s.refresh_project(&p, None).unwrap());
        assert!(s.get_project(p.id).unwrap().is_none());
    }

    #[test]
    fn upsert_keeps_registry_state() {
        let (_tmp, s) = seeded();
        let mut p = s.list_projects(ProjectFilter::All, ProjectSort::Recent).unwrap().remove(0);
        s.touch_project(p.id, at("2026-11-01T00:00:00Z")).unwrap();
        s.set_page_count(p.id, Some(12)).unwrap();
        p.title = "Evaluating RAG under Distribution Shift".into();
        p.last_opened = None;
        p.page_count = None;
        s.upsert_project(&p, Some("abc".into())).unwrap();
        let got = s.get_project(p.id).unwrap().unwrap();
        assert_eq!(got.title, "Evaluating RAG under Distribution Shift");
        assert_eq!(got.page_count, Some(12));
        assert_eq!(got.last_opened, Some(at("2026-11-01T00:00:00Z")));
        assert_eq!(got.thumbnail_url.as_deref(), Some(format!("twthumb://project/{}?h=abc", p.id).as_str()));
        assert_eq!(s.project_by_path(&p.path).unwrap().unwrap().id, p.id);
    }

    #[test]
    fn verifies_paths() {
        let (tmp, s) = seeded();
        // All seeded paths are bogus → all flagged missing.
        assert_eq!(s.verify_project_paths().unwrap(), 6);
        assert!(s.all_projects().unwrap().iter().all(|p| p.missing));
        // Re-locate one to a real folder.
        let dir = tmp.path().join("real");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("thesis.toml"), "").unwrap();
        let id = s.all_projects().unwrap()[0].id;
        s.set_project_path(id, &dir).unwrap();
        assert!(!s.get_project(id).unwrap().unwrap().missing);
        assert_eq!(s.verify_project_paths().unwrap(), 0);
    }
}
