//! Domain types shared by every crate: ids, errors, paths, the project manifest
//! (`thesis.toml`), user settings (`settings.toml`) and profile (`profile.toml`).

pub mod citation;
pub mod error;
pub mod fsutil;
pub mod ids;
pub mod keychain;
pub mod names;
pub mod paths;
pub mod process;
pub mod product;
pub mod profile;
pub mod project;
pub mod recovery;
pub mod settings;
pub mod tomldate;
pub mod words;

pub use error::{AppError, AppResult, ErrorAction, ErrorKind};
pub use ids::ProjectId;
pub use paths::Paths;
