//! SQLite index (`app.db`, rebuildable cache; files are the truth), embedded
//! migrations, the project registry, `reindex_project` and the project file watcher.

pub mod db;
pub mod history;
pub mod library;
pub mod notes;
pub mod registry;
pub mod reindex;
pub mod search;
pub mod watch;

pub use db::Store;
pub use reindex::{ProjectIndex, reindex_project};
pub use watch::ProjectWatcher;
