//! Papers of a project (Issue 3 §1–§2): the `library/papers/<citekey>.toml` format
//! ([`model`]), cite keys ([`citekey`]), the two-way `refs.bib` sync ([`bib`]),
//! citation health ([`health`]), the import pipeline ([`import`]) and the IPC view
//! types the UI renders ([`view`]).
//!
//! Ownership: slice `library` owns everything here except [`import`] (slice `import`).
//! The types in `model`, `view`, `health` and `import::types` are the Issue 3 contract;
//! change them only additively (see docs/plan/03-agent-brief.md).

pub mod bib;
pub mod citekey;
pub mod download;
pub mod dto;
pub mod health;
pub mod import;
pub mod model;
pub mod reanchor;
pub mod service;
pub mod view;

pub use model::*;
pub use service::LibraryService;
