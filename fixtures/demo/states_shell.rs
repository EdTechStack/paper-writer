//! Shell-area demo states (artboards 00M, 00S; 00L is seeded by `states_recovery`).
//!
//! Deep links must show the design's state without UI hacks: the app boots into
//! it. `apply` runs once after the demo world is seeded and before the registry
//! verifies project folders, so `00M` really is a missing folder.

use tw_core::{AppResult, Paths};

/// 00M: the "Evaluating RAG under Distribution Shift" project's folder is gone.
const MISSING_FOLDER: &str = "rag-under-distribution-shift";

pub fn apply(paths: &Paths, screen: Option<&str>) -> AppResult<()> {
    match screen {
        Some("00M") => remove_missing_project(paths),
        _ => Ok(()),
    }
}

/// Delete the project folder; `Store::verify_project_paths` then flags the row
/// `missing`, which is what the card's "Folder not found · Locate…" renders.
fn remove_missing_project(paths: &Paths) -> AppResult<()> {
    let root = paths.projects_default.join(MISSING_FOLDER);
    if root.exists() {
        std::fs::remove_dir_all(root)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tw_core::Paths;

    fn world() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        (tmp, paths)
    }

    #[test]
    fn screen_00m_removes_the_project_folder() {
        let (_tmp, paths) = world();
        let root = paths.projects_default.join(MISSING_FOLDER);
        std::fs::create_dir_all(root.join("chapters")).unwrap();
        apply(&paths, Some("00M")).unwrap();
        assert!(!root.exists(), "the card's folder must be gone");
        // Other screens keep the complete world.
        apply(&paths, Some("00B")).unwrap();
        assert!(!root.exists());
    }
}
