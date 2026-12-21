//! Recovery deep-link states (Issue 5, slice `resilience`).
//!
//!   00L  one crash report in the demo logs (banner "Paper Writer quit unexpectedly")
//!   03L  a damaged master's `thesis.toml` + its last good `.bak` + a repair note
//!
//! Applied after the normal seed, only for the requested `--screen` code, so no
//! other screen sees a damaged project or a pending crash banner.

use serde_json::json;
use tw_core::recovery::{RepairKind, RepairNote};
use tw_core::{AppResult, Paths};

use crate::{masters_thesis_root, seed_now};

/// Design time of the crash (00L shows "Today at 09:12" with the frozen seed clock).
const CRASH_AT: &str = "2026-11-05T08:12:00Z";
const CRASH_ID: &str = "00lcrashreport0000000001";
const REPORT_ID: &str = "00lrepairnote00000000001";

pub fn apply(paths: &Paths, screen: &str) -> AppResult<()> {
    match screen {
        "00L" => seed_crash(paths),
        "03L" => seed_repair(paths),
        _ => Ok(()),
    }
}

fn seed_crash(paths: &Paths) -> AppResult<()> {
    let dir = paths.logs.join("crash");
    std::fs::create_dir_all(&dir)?;
    let report = json!({
        "id": CRASH_ID,
        "kind": "unclean-exit",
        "message": "Paper Writer quit unexpectedly",
        "at": CRASH_AT,
        "session": "demo",
        "version": env!("CARGO_PKG_VERSION"),
        "detail": "The previous run ended without a clean exit.",
    });
    tw_core::fsutil::write_atomic(&dir.join(format!("{CRASH_ID}.json")), &serde_json::to_vec_pretty(&report)?)?;
    Ok(())
}

fn seed_repair(paths: &Paths) -> AppResult<()> {
    let root = masters_thesis_root(paths);
    let manifest = std::fs::read_to_string(root.join("thesis.toml"))?;
    tw_core::fsutil::write_atomic(&root.join("thesis.toml.bak"), manifest.as_bytes())?;
    // Damaged headline: the app restores `.bak` on the next open and keeps this as `.corrupt`.
    tw_core::fsutil::write_atomic(&root.join("thesis.toml"), b"title = [damaged by a bad merge\n")?;
    let mut note = RepairNote::new(RepairKind::Manifest, "thesis.toml", "thesis.toml.bak", "thesis.toml.corrupt");
    note.id = REPORT_ID.to_string();
    note.at = seed_now();
    tw_core::recovery::record(&root, &note)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_fixture_is_one_pending_report() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        apply(&paths, "00L").unwrap();
        let dir = paths.logs.join("crash");
        let files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 1);
        let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();
        assert_eq!(report["id"], CRASH_ID);
        assert_eq!(report["kind"], "unclean-exit");
        assert_eq!(report["at"], CRASH_AT);
    }

    #[test]
    fn repair_fixture_keeps_the_backup_and_records_a_note() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        let root = masters_thesis_root(&paths);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("thesis.toml"), "schema = 1\n").unwrap();
        apply(&paths, "03L").unwrap();
        assert_eq!(std::fs::read_to_string(root.join("thesis.toml.bak")).unwrap(), "schema = 1\n");
        assert!(!std::fs::read_to_string(root.join("thesis.toml")).unwrap().contains("schema"));
        let notes = tw_core::recovery::list(&root);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].id, REPORT_ID);
    }
}
