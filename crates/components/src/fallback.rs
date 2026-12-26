//! Rows shown when no manifest is available (first launch offline, owner has
//! not published yet): installed components plus the design's copy sizes
//! ("≈ 40 MB"), so 11C/11D can render and show "Couldn't download · Retry".

use std::collections::HashMap;

use crate::download::CancelToken;
use crate::installed::{Installed, InstalledComponent};
use crate::layout::default_label;
use crate::model::{ComponentState, ComponentStatus};

/// Typst version we ship (fallback copy only).
pub const TYPST_VERSION: &str = "0.15.1";

pub fn rows(
    installed: &Installed,
    active: &HashMap<String, (ComponentState, CancelToken)>,
    failed: &HashMap<String, String>,
) -> Vec<ComponentStatus> {
    // Measured on the 2026.12.04 component: universal macOS binaries vs Linux aarch64.
    #[cfg(target_os = "linux")]
    let tex = ("tex", "2026", 125 << 20, 368 << 20);
    #[cfg(not(target_os = "linux"))]
    let tex = ("tex", "2026", 205 << 20, 544 << 20);
    let defaults: [(&str, &str, u64, u64); 5] = [
        ("typst-engine", TYPST_VERSION, 12 << 20, 28 << 20),
        ("fonts-thesis", "1", 28 << 20, 52 << 20),
        ("styles-csl", "1", 1 << 20, 2 << 20),
        ("template:uni-ms-thesis", "0.1.0+tw.2", 2 << 20, 2 << 20),
        tex,
    ];
    defaults
        .iter()
        .map(|(id, version, size, installed_size)| {
            let (label, detail) = default_label(id);
            let inst = installed.latest(id);
            let state = if let Some((s, _)) = active.get(*id) {
                s.clone()
            } else if let Some(r) = failed.get(*id) {
                ComponentState::Failed { reason: r.clone() }
            } else if inst.is_some() {
                ComponentState::Installed
            } else {
                ComponentState::NotInstalled
            };
            ComponentStatus {
                id: id.to_string(),
                label,
                detail,
                version: inst.map(|i| i.version.clone()).unwrap_or_else(|| version.to_string()),
                installed_version: inst.map(|i| i.version.clone()),
                size: *size,
                installed_size: inst.map(|i| i.size).filter(|s| *s > 0).unwrap_or(*installed_size),
                bundled: inst.is_some_and(InstalledComponent::bundled),
                state,
            }
        })
        .collect()
}
