//! `<components>/installed.toml`: what is installed, versions, hashes.
//!
//! Keys are `<id>@<version>`: several engine and template versions can be
//! installed side by side (projects pin them); fonts/styles keep only the newest.
//!
//! ```toml
//! schema = 1
//! [components."typst-engine@0.15.1"]
//! id = "typst-engine"
//! version = "0.15.1"
//! sha256 = "…"
//! path = "typst-engine/0.15.1"
//! size = 27486304
//! installed_at = 2026-11-07T12:00:00Z
//!
//! [components."template:uni-ms-thesis@0.1.0+tw.1".extras.logo]
//! sha256 = "…"
//! placeholder = false
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::manifest::{ManifestEntry, version_key};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Installed {
    #[serde(default = "one")]
    pub schema: u32,
    #[serde(default)]
    pub components: BTreeMap<String, InstalledComponent>,
}

fn one() -> u32 {
    1
}

impl Default for Installed {
    fn default() -> Self {
        Self { schema: 1, components: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledComponent {
    pub id: String,
    pub version: String,
    /// [`ManifestEntry::revision`] of the installed pack.
    #[serde(default, skip_serializing_if = "crate::manifest::is_zero")]
    pub revision: u32,
    pub sha256: String,
    /// Relative to `<components>/`; absolute only for the engine in the app package,
    /// which is never written to the file (see [`Self::bundled`]).
    pub path: String,
    /// Bytes on disk.
    #[serde(default)]
    pub size: u64,
    #[serde(with = "tw_core::tomldate::datetime")]
    pub installed_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extras: BTreeMap<String, InstalledExtra>,
    /// Pre-fetched Typst packages (`@preview/outrageous:0.4.1`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledExtra {
    /// Hash of the file in place (the verified download, or the placeholder).
    pub sha256: String,
    /// The download failed and the shipped placeholder is used (04A "Replace").
    #[serde(default)]
    pub placeholder: bool,
}

impl InstalledComponent {
    /// Part of the app package (Linux): there is nothing to download or remove.
    pub fn bundled(&self) -> bool {
        Path::new(&self.path).is_absolute()
    }
}

pub fn key(id: &str, version: &str) -> String {
    format!("{id}@{version}")
}

impl Installed {
    pub fn load(components_dir: &Path) -> Self {
        match tw_core::fsutil::read_toml_or_default::<Installed>(&components_dir.join("installed.toml")) {
            Ok(i) => i,
            Err(e) => {
                tracing::warn!(error = %e, "installed.toml unreadable; treating as empty");
                Self::default()
            }
        }
    }

    pub fn save(&self, components_dir: &Path) -> Result<()> {
        tw_core::fsutil::write_toml_atomic(&components_dir.join("installed.toml"), self)
            .map_err(|e| crate::error::ComponentError::Io(e.message))
    }

    /// All installed versions of `id`, oldest first.
    pub fn versions(&self, id: &str) -> Vec<&InstalledComponent> {
        let mut v: Vec<_> = self.components.values().filter(|c| c.id == id).collect();
        v.sort_by_key(|c| version_key(&c.version));
        v
    }

    /// Newest installed version of `id`.
    pub fn latest(&self, id: &str) -> Option<&InstalledComponent> {
        self.versions(id).pop()
    }

    /// This very pack (or a newer pack of the same version) is installed.
    pub fn has(&self, entry: &ManifestEntry) -> bool {
        self.get(&entry.id, &entry.version).is_some_and(|c| c.revision >= entry.revision)
    }

    pub fn get(&self, id: &str, version: &str) -> Option<&InstalledComponent> {
        self.components.get(&key(id, version))
    }

    /// Absolute install dir of the newest version of `id`, if present on disk.
    pub fn dir(&self, components_dir: &Path, id: &str) -> Option<PathBuf> {
        let p = components_dir.join(&self.latest(id)?.path);
        p.exists().then_some(p)
    }

    /// Drop entries whose directory vanished (user deleted files by hand).
    pub fn prune_missing(&mut self, components_dir: &Path) -> bool {
        let before = self.components.len();
        self.components.retain(|_, c| components_dir.join(&c.path).exists());
        before != self.components.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, version: &str) -> InstalledComponent {
        InstalledComponent {
            id: id.into(),
            version: version.into(),
            revision: 0,
            sha256: "ab".into(),
            path: crate::layout::install_rel_path(id, version).to_string_lossy().to_string(),
            size: 10,
            installed_at: "2026-11-07T12:00:00Z".parse().unwrap(),
            extras: BTreeMap::new(),
            packages: Vec::new(),
        }
    }

    #[test]
    fn round_trip_and_versions() {
        let t = tempfile::tempdir().unwrap();
        let mut i = Installed::default();
        let mut tpl = entry("template:uni-ms-thesis", "0.1.0+tw.1");
        tpl.extras.insert("logo".into(), InstalledExtra { sha256: "cd".into(), placeholder: true });
        tpl.packages.push("@preview/outrageous:0.4.1".into());
        for e in [tpl, entry("typst-engine", "0.15.1"), entry("typst-engine", "0.14.2")] {
            i.components.insert(key(&e.id, &e.version), e);
        }
        i.save(t.path()).unwrap();
        let text = std::fs::read_to_string(t.path().join("installed.toml")).unwrap();
        assert!(text.contains("installed_at = 2026-11-07T12:00:00Z"), "{text}");
        assert!(text.contains("[components.\"typst-engine@0.15.1\"]"), "{text}");
        assert_eq!(Installed::load(t.path()), i);
        assert_eq!(i.latest("typst-engine").unwrap().version, "0.15.1");
        assert_eq!(i.versions("typst-engine").len(), 2);
        assert!(i.dir(t.path(), "template:uni-ms-thesis").is_none(), "not on disk");
        assert!(i.prune_missing(t.path()));
        assert!(i.components.is_empty());
    }
}
