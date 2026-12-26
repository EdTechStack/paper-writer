//! Linux box check: moving a chapter to the freedesktop Trash really puts it in
//! `$XDG_DATA_HOME/Trash/files` (unit tests take the fast delete path).
#![cfg(target_os = "linux")]

use app_lib::cli::Cli;
use app_lib::state::AppState;
use tw_core::{Paths, ProjectId};

fn files_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}

#[test]
fn trash_uses_the_freedesktop_trash_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let xdg_data = tmp.path().join("xdg-data");
    std::fs::create_dir_all(&xdg_data).unwrap();
    // SAFETY: this integration test binary has a single test and sets its own env.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", &xdg_data);
        std::env::set_var("HOME", tmp.path());
    }
    let paths = Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let id: ProjectId = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    let root = report.projects.iter().find(|(p, _)| *p == id).unwrap().1.clone();
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    let rel = "chapters/01-introduction.typ";
    assert!(root.join(rel).is_file());
    tauri::async_runtime::block_on(app_lib::services::files::trash(&state, id, rel)).unwrap();
    assert!(!root.join(rel).exists(), "file left the project");
    let mut trashed = Vec::new();
    files_under(&xdg_data.join("Trash"), &mut trashed);
    assert!(
        trashed.iter().any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().contains("introduction"))),
        "not in freedesktop Trash: {trashed:?}"
    );
}
