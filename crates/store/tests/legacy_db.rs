//! Compatibility with `app.db` files written by 0.9.0 (rusqlite 0.37, SQLite 3.50.2):
//! the fixture was made through `Store` and kept with its uncheckpointed WAL file.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use store::Store;
use store::db::MIGRATIONS;
use store::search::{Latest, SearchQuery, search_highlights, search_manuscript, search_notes, search_papers};
use tw_core::ProjectId;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/legacy-0.9.0");
const PROJECT: &str = "01J9X7Z5Q8K3M2N4P6R8T0V2W4";

fn copy_fixture() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    for name in ["app.db", "app.db-wal"] {
        let src = PathBuf::from(FIXTURE).join(name);
        assert!(src.is_file(), "missing fixture file {name}");
        std::fs::copy(&src, dir.path().join(name)).unwrap();
    }
    let path = dir.path().join("app.db");
    (dir, path)
}

fn opts(c: &rusqlite::Connection) -> Vec<String> {
    c.prepare("PRAGMA compile_options").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

#[test]
fn legacy_database_opens_migrates_nothing_and_keeps_rows_and_search() {
    // The fixture's main file is only the header: the schema and rows live in the WAL.
    assert!(std::fs::metadata(Path::new(FIXTURE).join("app.db-wal")).unwrap().len() > 0);

    let (_dir, path) = copy_fixture();
    let store = Store::open(&path).unwrap();
    let id = ProjectId::from_str(PROJECT).unwrap();
    let pid = id.to_string();

    // All 10 migrations were already applied: opening it and running migrate again changes nothing.
    let latest = MIGRATIONS.last().unwrap().0;
    assert_eq!(latest, 10);
    assert_eq!(store.schema_version().unwrap(), latest);
    let mut raw = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(store::db::migrate(&mut raw).unwrap(), latest);
    assert_eq!(raw.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0)).unwrap(), latest);

    // Registry rows survived.
    let projects = store.all_projects().unwrap();
    assert_eq!(projects.len(), 2);
    let project = store.get_project(id).unwrap().unwrap();
    assert_eq!(project.title, "Legacy Fixture Thesis");
    assert_eq!(project.short_title.as_deref(), Some("Legacy"));
    assert_eq!(project.page_count, Some(42));
    assert_eq!(project.word_count, Some(1234));
    assert_eq!(project.chapter_progress, vec![0.5, 0.25]);
    assert_eq!(project.current_chapter, Some(2));
    assert_eq!(project.thumbnail_url.as_deref(), Some(format!("twthumb://project/{pid}?h=rev-1").as_str()));

    // Library rows, highlights, collections and full text.
    let rows = store.library_rows(id, &["abernathy2020selecting".into(), "corrigan2024segmentlevel".into()]).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].title, "Selecting Evidence before Writing Grounded Answers");
    assert_eq!(rows[0].authors_short, "Abernathy, Ferraro, Hargrove, et al.");
    assert_eq!(rows[0].highlight_count, 2);
    assert_eq!(rows[0].pdf_sha.as_deref(), Some("3f9a1c00000000e2"));
    assert_eq!(rows[1].title, "Tessera: Learning to Retrieve, Generate, and Critique");
    assert_eq!(rows[1].cited_in.len(), 1);
    assert_eq!(rows[1].cited_in[0].label, "Ch 3");
    assert_eq!(rows[1].cited_in[0].lines, vec![12, 40]);
    let counts = store.library_collection_counts(id).unwrap();
    assert_eq!(counts.get("retrieval"), Some(&1));

    // Notes and history rows.
    let notes = store.notes_list(Some(&pid)).unwrap();
    assert_eq!(notes.len(), 2);
    let history = store.history_all(&pid).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(store.history_max_version(&pid).unwrap(), Some(1));
    assert_eq!(store.history_get(&pid, "2222222222222222222222222222222222222222").unwrap().unwrap().title, "Autosave");

    // Full-text search: each FTS table answers from the existing index.
    let latest_query = Latest::default();
    let q = SearchQuery::parse("granularity").unwrap();
    let papers = store.read_latest(&latest_query, 0, |c, t| search_papers(c, Some(&pid), &q, 5, t)).unwrap();
    assert_eq!(papers.total, 2);
    assert_eq!(papers.items[0].citekey, "abernathy2020selecting");
    let highlights = store.read_latest(&latest_query, 1, |c, t| search_highlights(c, Some(&pid), &q, 5, t)).unwrap();
    assert_eq!(highlights.total, 2);
    assert_eq!(highlights.items[0].id, "h1");
    let note_hits = store.read_latest(&latest_query, 2, |c, t| search_notes(c, Some(&pid), &q, 5, t)).unwrap();
    assert_eq!(note_hits.total, 1);
    assert_eq!(note_hits.items[0].title, "Sequence vs. token retrieval");
    let lines = store.read_latest(&latest_query, 3, |c, t| search_manuscript(c, Some(&pid), &q, 5, t)).unwrap();
    assert_eq!(lines.total, 3);
    let sub = SearchQuery::parse("ularity").unwrap();
    let tri = store.read_latest(&latest_query, 4, |c, t| search_manuscript(c, Some(&pid), &sub, 5, t)).unwrap();
    assert_eq!(tri.total, 3, "trigram index rows still match");

    // Integrity, bundled SQLite version and the compile options we rely on.
    let check: String = store.read(|c| Ok(c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap())).unwrap();
    assert_eq!(check, "ok");
    let version: String =
        store.read(|c| Ok(c.query_row("SELECT sqlite_version()", [], |r| r.get(0)).unwrap())).unwrap();
    let (major, minor) = version.split_once('.').unwrap();
    let (minor, _) = minor.split_once('.').unwrap();
    assert!(
        major.parse::<u32>().unwrap() > 3
            || (major.parse::<u32>().unwrap() == 3 && minor.parse::<u32>().unwrap() >= 54),
        "SQLite {version} must include the WAL page-size fix (3.54.0)"
    );
    let options = store.read(|c| Ok(opts(c))).unwrap();
    assert!(options.iter().any(|o| o == "ENABLE_FTS5"), "FTS5 must stay on: {options:?}");
    // JSON1 is built into SQLite: prove the JSON functions used by the library queries work.
    let json: i64 = store
        .read(|c| {
            Ok(c.query_row("SELECT json_extract('{\"a\":[1,2]}', '$.a[1]')", [], |r| r.get::<_, i64>(0)).unwrap())
        })
        .unwrap();
    assert_eq!(json, 2);
}
