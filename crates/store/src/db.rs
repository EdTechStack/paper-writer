//! SQLite plumbing: WAL, `foreign_keys=ON`, embedded migrations, one writer actor
//! thread owning the write connection and a pool of 4 read connections
//! (overview §4.1).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Condvar, Mutex};
use std::thread::JoinHandle;

use rusqlite::{Connection, OpenFlags};
use tw_core::{AppError, AppResult};

/// Embedded migrations, applied in order at startup. Never edit a shipped
/// migration; add `NNNN_name.sql` instead. `PRAGMA user_version` = last applied.
pub const MIGRATIONS: &[(u32, &str, &str)] = &[
    (1, "projects", include_str!("../migrations/0001_projects.sql")),
    // Issue 3 (numbers reserved per slice: library, notes, search).
    (2, "library", include_str!("../migrations/0002_library.sql")),
    (3, "notes", include_str!("../migrations/0003_notes.sql")),
    (4, "search", include_str!("../migrations/0004_search.sql")),
    // Issue 4.
    (5, "history", include_str!("../migrations/0005_history.sql")),
    (6, "sharing", include_str!("../migrations/0006_sharing.sql")),
    // Issue 4 revised: sharing removed (0006 stays untouched; this drops its table).
    (7, "unshare", include_str!("../migrations/0007_unshare.sql")),
    // Issue 4 revised: history gains its area.
    (8, "history_area", include_str!("../migrations/0008_history_area.sql")),
    // Issue 4 revised: the unused per-area index goes; the column stays.
    (9, "drop_history_area_index", include_str!("../migrations/0009_drop_history_area_index.sql")),
    // Issue 6: foreign LaTeX folders stay read-only; app-made ones are editable.
    (10, "project_read_only", include_str!("../migrations/0010_project_read_only.sql")),
];

pub const READ_POOL_SIZE: usize = 4;

pub(crate) trait DbResult<T> {
    fn db(self) -> AppResult<T>;
}

impl<T> DbResult<T> for rusqlite::Result<T> {
    fn db(self) -> AppResult<T> {
        self.map_err(|e| AppError::internal("Database error").with_detail(e.to_string()))
    }
}

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// Handle to `app.db`. Cheap to share behind an `Arc`; all methods take `&self`.
pub struct Store {
    path: PathBuf,
    writer: Mutex<Option<mpsc::Sender<Job>>>,
    writer_thread: Mutex<Option<JoinHandle<()>>>,
    readers: Mutex<Vec<Connection>>,
    reader_returned: Condvar,
}

impl Store {
    /// Open (creating if needed) the database at `path` and apply pending migrations.
    pub fn open(path: &Path) -> AppResult<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path).db()?;
        configure(&conn)?;
        migrate(&mut conn)?;

        let mut readers = Vec::with_capacity(READ_POOL_SIZE);
        for _ in 0..READ_POOL_SIZE {
            let r = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_URI,
            )
            .db()?;
            r.busy_timeout(std::time::Duration::from_secs(5)).db()?;
            r.pragma_update(None, "foreign_keys", "ON").db()?;
            readers.push(r);
        }

        let (tx, rx) = mpsc::channel::<Job>();
        let handle = std::thread::Builder::new()
            .name("tw-db-writer".into())
            .spawn(move || {
                let mut conn = conn;
                while let Ok(job) = rx.recv() {
                    job(&mut conn);
                }
            })
            .map_err(|e| AppError::internal("Could not start database thread").with_detail(e.to_string()))?;

        Ok(Store {
            path: path.to_path_buf(),
            writer: Mutex::new(Some(tx)),
            writer_thread: Mutex::new(Some(handle)),
            readers: Mutex::new(readers),
            reader_returned: Condvar::new(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Run `f` on the writer thread (serialized with every other write) and wait for its result.
    pub fn write<T, F>(&self, f: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> AppResult<T> + Send + 'static,
    {
        let (rtx, rrx) = mpsc::sync_channel(1);
        let job: Job = Box::new(move |conn| {
            let _ = rtx.send(f(conn));
        });
        {
            let guard = self.writer.lock().expect("db writer lock");
            let tx = guard.as_ref().ok_or_else(|| AppError::internal("Database is closed"))?;
            tx.send(job).map_err(|_| AppError::internal("Database writer stopped"))?;
        }
        rrx.recv().map_err(|_| AppError::internal("Database writer stopped"))?
    }

    /// Run `f` on a pooled read connection (blocks if all 4 are busy).
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = {
            let mut pool = self.readers.lock().expect("db read pool");
            loop {
                if let Some(c) = pool.pop() {
                    break c;
                }
                pool = self.reader_returned.wait(pool).expect("db read pool");
            }
        };
        let result = f(&conn);
        self.readers.lock().expect("db read pool").push(conn);
        self.reader_returned.notify_one();
        result
    }

    /// Current schema version (`PRAGMA user_version`).
    pub fn schema_version(&self) -> AppResult<u32> {
        self.read(|c| c.query_row("PRAGMA user_version", [], |r| r.get(0)).db())
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // Closing the channel ends the writer loop; join so the connection is closed
        // (and the WAL checkpointed) before we return.
        self.writer.lock().map(|mut w| w.take()).ok();
        if let Some(h) = self.writer_thread.lock().ok().and_then(|mut h| h.take()) {
            let _ = h.join();
        }
    }
}

fn configure(conn: &Connection) -> AppResult<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5)).db()?;
    conn.pragma_update(None, "journal_mode", "WAL").db()?;
    conn.pragma_update(None, "synchronous", "NORMAL").db()?;
    conn.pragma_update(None, "foreign_keys", "ON").db()?;
    Ok(())
}

/// Apply every migration newer than `user_version`, each in its own transaction.
pub fn migrate(conn: &mut Connection) -> AppResult<u32> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).db()?;
    let mut version = current;
    for (v, name, sql) in MIGRATIONS {
        if *v <= current {
            continue;
        }
        let tx = conn.transaction().db()?;
        tx.execute_batch(sql)
            .map_err(|e| AppError::internal(format!("Migration {v:04}_{name} failed")).with_detail(e.to_string()))?;
        tx.pragma_update(None, "user_version", v).db()?;
        tx.commit().db()?;
        tracing::info!(version = v, name, "applied migration");
        version = *v;
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("app.db");
        let latest = MIGRATIONS.last().unwrap().0;
        {
            let s = Store::open(&path).unwrap();
            assert_eq!(s.schema_version().unwrap(), latest);
        }
        // Re-opening applies nothing and keeps the version.
        let s = Store::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), latest);
        // Running the migrator again directly is a no-op too.
        let mut c = Connection::open(&path).unwrap();
        assert_eq!(migrate(&mut c).unwrap(), latest);
        // Migrations run exactly once via `user_version`. DDL that SQLite cannot
        // express idempotently (`ALTER TABLE … ADD COLUMN`) is skipped here; every
        // table-creating migration is still re-runnable (IF NOT EXISTS).
        for (_, _, sql) in MIGRATIONS.iter().filter(|(_, _, sql)| !sql.contains("ADD COLUMN")) {
            c.execute_batch(sql).unwrap();
        }
    }

    #[test]
    fn wal_and_foreign_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::open(&tmp.path().join("app.db")).unwrap();
        let mode: String = s.write(|c| c.query_row("PRAGMA journal_mode", [], |r| r.get(0)).db()).unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        let fk: i64 = s.read(|c| c.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).db()).unwrap();
        assert_eq!(fk, 1);
    }

    #[test]
    fn concurrent_reads_and_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let s = std::sync::Arc::new(Store::open(&tmp.path().join("app.db")).unwrap());
        s.write(|c| c.execute_batch("CREATE TABLE t (n INTEGER)").db()).unwrap();
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let s = s.clone();
                std::thread::spawn(move || {
                    for j in 0..25 {
                        s.write(move |c| c.execute("INSERT INTO t VALUES (?1)", [i * 100 + j]).db()).unwrap();
                        let _: i64 = s.read(|c| c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0)).db()).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let n: i64 = s.read(|c| c.query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0)).db()).unwrap();
        assert_eq!(n, 200);
    }
}
