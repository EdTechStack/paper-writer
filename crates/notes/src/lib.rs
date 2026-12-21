//! Notes (Issue 3 §6; owner: slice `notes`): `notes/<ulid>-<slug>.md` with TOML
//! frontmatter (`+++ … +++`, overview §5.2), parsed with `pulldown-cmark` for the
//! index (excerpt, `@cites`, `[[links]]`, backlinks); manuscript anchors are
//! text-quote selectors re-resolved on load (exact → fuzzy within ±200 lines →
//! "anchor lost").
//!
//! The types in [`model`] and [`view`] are the Issue 3 contract (change additively).

pub mod anchor;
pub mod list;
pub mod markdown;
pub mod model;
pub mod view;

pub use model::*;

#[cfg(test)]
mod tests;
