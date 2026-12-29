//! Settings › LaTeX: own-installation selection, auto-install flag, remove policy.

use std::path::PathBuf;

use tw_core::project::EngineKind;
use tw_core::settings::LatexSettings;

use super::*;
use crate::cli::Cli;

struct Demo {
    _tmp: tempfile::TempDir,
    state: AppState,
    thesis: ProjectId,
}

fn demo() -> Demo {
    let tmp = tempfile::tempdir().unwrap();
    let paths = tw_core::Paths::under(tmp.path());
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    let report = tw_demo::seed(&paths, &store).unwrap();
    let thesis = tw_demo::MASTERS_THESIS_ID.parse().unwrap();
    assert!(report.projects.iter().any(|(id, _)| *id == thesis));
    let state = AppState::new(Cli::default(), paths, store).unwrap();
    Demo { _tmp: tmp, state, thesis }
}

/// A managed LaTeX that has every package, for tests that only edit text: CI has no TeX Live.
/// `tlmgr info … <package>` answers with its own arguments, so the name is always in the answer.
/// (A link to `echo`, not a script: Linux refuses to start a file another thread just wrote.)
pub(crate) fn install_stand_in_tex(state: &AppState) {
    let root = state.components.components_dir().join("tex").join(PINNED_VERSION.trim_start_matches("tex-"));
    let bin = fake_tex(&root);
    #[cfg(unix)]
    std::os::unix::fs::symlink("/bin/echo", bin.join("tlmgr")).unwrap();
    #[cfg(windows)]
    std::fs::write(bin.join("tlmgr.bat"), "@echo %*\r\n").unwrap();
}

fn fake_tex(root: &std::path::Path) -> PathBuf {
    let arch = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "aarch64") {
        "aarch64-linux"
    } else if cfg!(target_os = "linux") {
        "x86_64-linux"
    } else {
        "universal-darwin"
    };
    let bin = root.join("bin").join(arch);
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(tw_core::process::tool(&bin, "pdflatex"), b"#!/bin/sh\n").unwrap();
    std::fs::write(root.join("release-texlive.txt"), "TeX Live version 2026\n").unwrap();
    bin
}

#[tokio::test]
async fn auto_install_is_saved_in_settings() {
    let d = demo();
    let s = set_auto_install(&d.state, false).await.unwrap();
    assert!(!s.auto_install);
    let disk = std::fs::read_to_string(d.state.paths.settings()).unwrap();
    assert!(disk.contains("auto_install = false"), "{disk}");
    let again = status(&d.state).await.unwrap();
    assert!(!again.auto_install);
    assert_eq!(d.state.settings().latex, LatexSettings { use_system: None, auto_install: false });
}

#[tokio::test]
async fn own_installation_resolves_for_every_caller() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = fake_tex(tmp.path());
    let resolved = resolve_distribution(tmp.path().join("components").as_path(), "tex-2026", Some(bin.as_path()));
    assert_eq!(resolved.unwrap().bin_dir, bin);
}

#[tokio::test]
async fn own_installation_is_detected_and_kept() {
    let d = demo();
    let tmp = tempfile::tempdir().unwrap();
    let bin = fake_tex(tmp.path());
    let bin_s = bin.to_string_lossy().to_string();

    let s = use_system(&d.state, Some(bin_s.clone())).await.unwrap();
    assert_eq!(s.use_system.as_deref(), Some(bin_s.as_str()));
    assert!(s.system.iter().any(|x| x.path == bin_s), "picked folder is listed");

    let back = use_system(&d.state, None).await.unwrap();
    assert_eq!(back.use_system, None);
}

#[tokio::test]
async fn a_folder_without_tex_is_refused() {
    let d = demo();
    let tmp = tempfile::tempdir().unwrap();
    let err = use_system(&d.state, Some(tmp.path().to_string_lossy().to_string())).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(err.message.contains("TeX"));
    assert_eq!(d.state.settings().latex.use_system, None);
}

#[tokio::test]
async fn projects_pinned_to_tex_2026_block_removal() {
    let d = demo();
    let mut project = d.state.store.require_project(d.thesis).unwrap();
    project.engine = EngineKind::Latex;
    project.engine_version = PINNED_VERSION.into();
    d.state.store.upsert_project(&project, None).unwrap();

    let pinned = pinned_by(&d.state).unwrap();
    assert!(pinned.contains(&project.title), "{pinned:?}");
    assert!(pinned.iter().any(|t| t.contains("Sparse vs. Dense")), "the demo seminar paper is LaTeX too");
    let s = status(&d.state).await.unwrap();
    assert_eq!(s.pinned_by, pinned);

    let err = remove(&d.state).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(err.message.contains("Remove LaTeX"));
}

#[tokio::test]
async fn reveal_log_reports_a_missing_build() {
    let d = demo();
    let err = reveal_log(&d.state, d.thesis).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::NotFound);
    assert!(err.message.contains("build log"));
}

#[test]
fn tlmgr_network_errors_are_offline() {
    for detail in [
        "TLDownload::download_file: download of https://mirror.ctan.org failed: Could not resolve host: mirror.ctan.org",
        "tlmgr install biblatex-apa failed: curl: (6) Could not resolve host: mirror.ctan.org",
        "Cannot connect to mirror.ctan.org: Network is unreachable",
        "Connection timed out while downloading package",
    ] {
        assert!(tlmgr_error_is_offline(detail, false), "{detail}");
    }
    assert!(!tlmgr_error_is_offline("tlmgr install biblatex-apa failed: permission denied", false));
}

#[test]
fn own_tex_distro_install_message_uses_apt_dnf_hint() {
    let message = own_tex_install_message("biblatex-apa", true);
    // One command on a computer with apt or dnf, both elsewhere.
    let commands = ["sudo apt install texlive-bibtex-extra", "sudo dnf install texlive-biblatex-apa"];
    match latex_host::dist::distro_command("biblatex-apa") {
        Some(command) => assert!(commands.contains(&command.as_str()) && message.ends_with(&command), "{message}"),
        None => assert!(commands.iter().all(|c| message.contains(c)), "{message}"),
    }
    assert!(!message.contains("tlmgr install"), "{message}");
    assert!(own_tex_install_message("biblatex-apa", false).contains("tlmgr install biblatex-apa"));
}
