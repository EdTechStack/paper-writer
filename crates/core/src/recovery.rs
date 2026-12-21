//! Repairs found while reading project files (damaged `thesis.toml` or paper TOML
//! restored from its `.bak`). One JSON file per repair under `.thesis/recovery/`,
//! so the UI's repair banner survives restarts until the user dismisses it.
//!
//! Files are written atomically and read independently: no read-modify-write race
//! between the writer thread and a background library index.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{AppError, AppResult, fsutil};

/// Project-relative folder holding one file per open repair.
pub const RECOVERY_DIR: &str = ".thesis/recovery";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum RepairKind {
    /// `thesis.toml` (project settings, outline).
    Manifest,
    /// `library/papers/<key>.toml`.
    Paper,
}

/// One repaired file. The UI composes the copy ("Your project settings were
/// damaged. Paper Writer restored the last good copy.").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct RepairNote {
    /// Stable id = the file name in `.thesis/recovery/`.
    pub id: String,
    pub kind: RepairKind,
    /// Project-relative path of the restored file (`thesis.toml`).
    pub path: String,
    /// Project-relative path of the backup it was restored from.
    pub restored_from: String,
    /// Project-relative path of the damaged copy kept for inspection.
    pub damaged: String,
    pub at: DateTime<Utc>,
}

impl RepairNote {
    pub fn new(
        kind: RepairKind,
        path: impl Into<String>,
        restored_from: impl Into<String>,
        damaged: impl Into<String>,
    ) -> Self {
        Self {
            id: ulid::Ulid::new().to_string(),
            kind,
            path: path.into(),
            restored_from: restored_from.into(),
            damaged: damaged.into(),
            at: Utc::now(),
        }
    }
}

fn dir(root: &Path) -> PathBuf {
    root.join(RECOVERY_DIR)
}

fn note_path(root: &Path, id: &str) -> PathBuf {
    dir(root).join(format!("{id}.json"))
}

/// Persist a repair note (used when a read had to restore a `.bak`). A repeat of
/// the same repair (same kind, file and backup) keeps the existing note, so a
/// seeded/previous banner does not multiply when the project is reopened.
pub fn record(root: &Path, note: &RepairNote) -> AppResult<()> {
    if list(root).iter().any(|n| n.kind == note.kind && n.path == note.path && n.restored_from == note.restored_from) {
        return Ok(());
    }
    let json = serde_json::to_vec_pretty(note)?;
    fsutil::write_atomic(&note_path(root, &note.id), &json)?;
    Ok(())
}

/// Open repairs, newest first. Unreadable note files are skipped (never blocks a read).
pub fn list(root: &Path) -> Vec<RepairNote> {
    let Ok(entries) = std::fs::read_dir(dir(root)) else { return Vec::new() };
    let mut notes: Vec<RepairNote> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| serde_json::from_str(&text).ok())
        .collect();
    notes.sort_by_key(|n| std::cmp::Reverse(n.at));
    notes
}

/// Drop a repair after the user dismissed its banner. Returns whether it existed.
pub fn dismiss(root: &Path, id: &str) -> AppResult<bool> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::invalid("Unknown repair"));
    }
    let path = note_path(root, id);
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_lists_and_dismisses() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(list(tmp.path()).is_empty());
        let note = RepairNote::new(RepairKind::Manifest, "thesis.toml", "thesis.toml.bak", "thesis.toml.corrupt");
        record(tmp.path(), &note).unwrap();
        record(
            tmp.path(),
            &RepairNote::new(RepairKind::Paper, "library/papers/x.toml", "library/papers/x.toml.bak", "x.toml.corrupt"),
        )
        .unwrap();
        assert_eq!(list(tmp.path()).len(), 2);
        assert!(dismiss(tmp.path(), &note.id).unwrap());
        let left = list(tmp.path());
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].kind, RepairKind::Paper);
        assert!(!dismiss(tmp.path(), &note.id).unwrap());
        assert!(dismiss(tmp.path(), "../escape").is_err());
    }

    #[test]
    fn repeats_of_the_same_repair_keep_one_note() {
        let tmp = tempfile::tempdir().unwrap();
        let a = RepairNote::new(RepairKind::Manifest, "thesis.toml", "thesis.toml.bak", "thesis.toml.corrupt");
        record(tmp.path(), &a).unwrap();
        record(tmp.path(), &RepairNote::new(RepairKind::Manifest, "thesis.toml", "thesis.toml.bak", "x.corrupt"))
            .unwrap();
        let list = list(tmp.path());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, a.id);
    }
}
