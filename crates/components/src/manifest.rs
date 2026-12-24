//! `components.json` (overview §10), schema 1.
//!
//! ```json
//! { "schema": 1, "components": [
//!   { "id": "typst-engine", "version": "0.15.1", "protocol": 3, "target": "aarch64-apple-darwin",
//!     "url": "…/tw-typst-engine-0.15.1-aarch64-apple-darwin.tar.zst", "size": 11534336,
//!     "installed_size": 31457280, "sha256": "8f2c…91ab", "minisig": "untrusted comment: …" },
//!   { "id": "template:uni-ms-thesis", "version": "0.1.0+tw.1", "unofficial": true,
//!     "universities": ["University of Münster", …],
//!     "upstream": { "repo": "https://github.com/Flibbo/uni-ms-tt", "commit": "<sha>" },
//!     "extras": [ { "id": "logo", "url": "…", "sha256": "…", "path": "extras/logo.svg" } ],
//!     "packages": ["@preview/outrageous:0.4.1"], … } ] }
//! ```
//! Unknown fields are preserved (`extra`) so older apps can read newer manifests.

use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    /// RFC 3339 build time (informational).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<String>,
    /// Dev manifest from `components/build-dev.sh` (unsigned, `file://` URLs).
    /// Only honored for manifests loaded via `TW_COMPONENTS_MANIFEST`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dev: bool,
    pub components: Vec<ManifestEntry>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// `typst-engine`, `tex`, `fonts-thesis`, `styles-csl`, `template:<id>`, `dict:<lang>`.
    pub id: String,
    pub version: String,
    /// Counts packs of the same version (`tex` 2026 with more packages): a higher number
    /// than the installed one is an update. Apps from before this field ignore it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub revision: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Engine protocol version (`typst-engine` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<u32>,
    /// Rust target triple for platform-specific builds; `None` = any platform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// `https://…` or (dev manifests only) `file:///…` of a `.tar.zst`.
    pub url: String,
    pub size: u64,
    #[serde(default)]
    pub installed_size: u64,
    pub sha256: String,
    /// Full minisign signature file contents for the archive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minisig: Option<String>,
    /// Other component ids installed alongside (resolver).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Typst Universe packages to pre-fetch into `<components>/packages`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
    /// Files downloaded at install time from third-party URLs (never redistributed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extras: Vec<Extra>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unofficial: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub universities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
    /// `false` = listed for the schema but not offered in this app version (LaTeX).
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub offered: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

pub(crate) fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    pub id: String,
    pub url: String,
    pub sha256: String,
    /// Destination inside the component's install dir (default `extras/<id>.<ext of url>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Shipped file copied into place when the download fails (offline, removed upstream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
}

impl Extra {
    pub fn dest(&self) -> String {
        self.path.clone().unwrap_or_else(|| {
            let ext = self.url.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e).unwrap_or("bin");
            format!("extras/{}.{}", self.id, ext)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Upstream {
    pub repo: String,
    pub commit: String,
}

/// Rust target triple of this build (matches `ManifestEntry::target`).
pub fn current_target() -> &'static str {
    if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_arch = "x86_64", target_os = "macos")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_arch = "x86_64", target_os = "windows")) {
        "x86_64-pc-windows-msvc"
    } else if cfg!(all(target_arch = "aarch64", target_os = "windows")) {
        "aarch64-pc-windows-msvc"
    } else if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_arch = "aarch64", target_os = "linux")) {
        "aarch64-unknown-linux-gnu"
    } else {
        "unknown"
    }
}

/// A requirement string: `typst-engine@0.15.1`, `typst-engine@latest`, `fonts-thesis`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub id: String,
    /// `None` = latest offered.
    pub version: Option<String>,
}

impl Requirement {
    pub fn parse(s: &str) -> Self {
        // `template:<id>` contains no `@`; split on the last `@` only.
        match s.trim().rsplit_once('@') {
            Some((id, v)) if !id.is_empty() => {
                Self { id: id.to_string(), version: (!v.is_empty() && v != "latest").then(|| v.to_string()) }
            }
            _ => Self { id: s.trim().to_string(), version: None },
        }
    }
}

impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("manifest serializes")
    }

    /// Entries offered for this platform.
    pub fn offered(&self) -> impl Iterator<Item = &ManifestEntry> {
        let target = current_target();
        self.components.iter().filter(move |e| e.offered && e.target.as_deref().is_none_or(|t| t == target))
    }

    /// Newest offered entry for `id` (or the exact `version`).
    pub fn resolve(&self, req: &Requirement) -> Option<&ManifestEntry> {
        let mut candidates: Vec<&ManifestEntry> = self.offered().filter(|e| e.id == req.id).collect();
        if let Some(v) = &req.version {
            return candidates.into_iter().find(|e| &e.version == v);
        }
        candidates.sort_by_key(|e| version_key(&e.version));
        candidates.pop()
    }
}

/// Sort key for `x.y.z[+tag.N]` and plain integers (`fonts-thesis` version `1`).
pub fn version_key(s: &str) -> (Vec<u64>, u64) {
    let (base, build) = s.split_once('+').unwrap_or((s, ""));
    let nums = base.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let rev = build.rsplit('.').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    (nums, rev)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"{
  "schema": 1,
  "generated": "2026-11-07T12:00:00Z",
  "future_top_level": { "kept": true },
  "components": [
    { "id": "typst-engine", "version": "0.15.1", "protocol": 3, "target": "aarch64-apple-darwin",
      "url": "https://example.com/tw-typst-engine-0.15.1-aarch64-apple-darwin.tar.zst",
      "size": 11534336, "installed_size": 31457280, "sha256": "8f2c91ab", "minisig": "sig" },
    { "id": "typst-engine", "version": "0.15.1", "protocol": 3, "target": "x86_64-apple-darwin",
      "url": "https://example.com/x86.tar.zst", "size": 12000000, "installed_size": 32000000, "sha256": "aa" },
    { "id": "typst-engine", "version": "0.14.2", "protocol": 3, "url": "https://example.com/old.tar.zst",
      "size": 1, "sha256": "bb" },
    { "id": "fonts-thesis", "version": "1", "label": "Thesis fonts", "detail": "Libertinus, New Computer Modern",
      "url": "https://example.com/fonts.tar.zst", "size": 29360128, "installed_size": 52428800, "sha256": "cc" },
    { "id": "template:uni-ms-thesis", "version": "0.1.0+tw.1", "unofficial": true,
      "universities": ["University of Münster", "Uni Münster"],
      "upstream": { "repo": "https://github.com/Flibbo/uni-ms-tt", "commit": "59205606" },
      "extras": [ { "id": "logo", "url": "https://raw.githubusercontent.com/x/Logo.svg", "sha256": "dd" } ],
      "packages": ["@preview/outrageous:0.4.1"], "requires": ["fonts-thesis"],
      "url": "https://example.com/t.tar.zst", "size": 2048, "sha256": "ee", "new_field": 3 },
    { "id": "tex", "version": "2026", "offered": false, "url": "https://example.com/tl", "size": 1, "sha256": "ff" }
  ]
}"#;

    #[test]
    fn manifest_round_trip() {
        let m = Manifest::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(m.schema, SCHEMA);
        assert_eq!(m.components.len(), 6);
        assert!(m.extra.contains_key("future_top_level"));
        let t = &m.components[4];
        assert!(t.unofficial);
        assert_eq!(t.extras[0].dest(), "extras/logo.svg");
        assert_eq!(t.extra.get("new_field").and_then(|v| v.as_u64()), Some(3));
        assert!(!m.components[5].offered);
        let again = Manifest::parse(m.to_json().as_bytes()).unwrap();
        assert_eq!(m, again);
    }

    #[test]
    fn resolve_filters_target_and_offered() {
        let m = Manifest::parse(SAMPLE.as_bytes()).unwrap();
        let engine = m.resolve(&Requirement::parse("typst-engine")).unwrap();
        if current_target() == "aarch64-apple-darwin" {
            assert_eq!(engine.url, "https://example.com/tw-typst-engine-0.15.1-aarch64-apple-darwin.tar.zst");
        }
        assert_eq!(m.resolve(&Requirement::parse("typst-engine@0.14.2")).unwrap().version, "0.14.2");
        assert!(m.resolve(&Requirement::parse("typst-engine@9.9.9")).is_none());
        assert!(m.resolve(&Requirement::parse("tex")).is_none(), "offered = false is not resolvable");
        assert_eq!(m.resolve(&Requirement::parse("template:uni-ms-thesis@latest")).unwrap().version, "0.1.0+tw.1");
    }

    #[test]
    fn requirement_parsing() {
        assert_eq!(
            Requirement::parse("typst-engine@0.15.1"),
            Requirement { id: "typst-engine".into(), version: Some("0.15.1".into()) }
        );
        assert_eq!(
            Requirement::parse("template:uni-ms-thesis"),
            Requirement { id: "template:uni-ms-thesis".into(), version: None }
        );
        assert_eq!(Requirement::parse("fonts-thesis@latest").version, None);
    }
}
