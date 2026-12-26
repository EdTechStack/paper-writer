use serde::{Deserialize, Serialize};

/// Component ids: `typst-engine`, `fonts-thesis`, `styles-csl`, `template:<id>`, `dict:<lang>`.
pub type ComponentId = String;

/// One row in onboarding 11D, Settings › Account › Components, and install banners.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ComponentStatus {
    pub id: ComponentId,
    /// Human label: "Typst compiler", "Thesis fonts", "Citation styles", "Münster thesis template".
    pub label: String,
    /// Detail line: "Libertinus, New Computer Modern", "IEEE, APA, Chicago".
    pub detail: Option<String>,
    /// Version available in the manifest (or installed version when offline).
    pub version: String,
    pub installed_version: Option<String>,
    /// Download size (bytes).
    pub size: u64,
    pub installed_size: u64,
    /// The installed version is part of the app package (Linux) and can't be removed.
    pub bundled: bool,
    pub state: ComponentState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "phase", rename_all = "kebab-case")]
pub enum ComponentState {
    NotInstalled,
    Queued,
    Downloading { bytes: u64, total: u64 },
    Verifying,
    Installing,
    Installed,
    UpdateAvailable,
    Failed { reason: String },
}

/// Streamed over a `tauri::ipc::Channel` during `components_install`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct InstallProgress {
    pub id: ComponentId,
    pub state: ComponentState,
    /// Moving-average throughput, for "About 30 seconds left".
    pub bytes_per_sec: Option<u64>,
    /// "Show details" log line: host, size, sha prefix.
    pub log: Option<String>,
}

/// Result of the requirements resolver (`ensure([...])`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct InstallPlan {
    pub items: Vec<ComponentStatus>,
    /// Sum of download sizes still needed.
    pub download_size: u64,
    pub installed_size: u64,
    /// Manifest came from the offline cache / design fallback.
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ComponentsOverview {
    pub components: Vec<ComponentStatus>,
    /// Latest Typst version in the manifest.
    pub latest_typst: Option<String>,
    pub typst_ready: bool,
    pub offline: bool,
}
