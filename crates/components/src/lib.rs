//! On-demand components (overview §10, Issue 1 §5.1): manifest fetch (+ cached
//! copy for offline), sha256 + minisign verification, resumable HTTP Range
//! downloads (max 3 parallel), atomic `tar.zst` unpack, `installed.toml`,
//! progress (`queued | downloading | verifying | installing | installed | failed`),
//! requirements resolver, cancel/remove, template extras + package pre-fetch.

pub mod download;
pub mod error;
pub mod fallback;
pub mod installed;
pub mod layout;
pub mod manager;
pub mod manifest;
pub mod model;
pub mod pubkey;
pub mod throughput;
pub mod unpack;
pub mod verify;

pub use error::ComponentError;
pub use installed::Installed;
pub use manager::{BundledEngine, ComponentsManager, ManagerConfig, ProgressFn};
pub use manifest::{Manifest, ManifestEntry, Requirement};
pub use model::*;

#[cfg(test)]
mod tests;
