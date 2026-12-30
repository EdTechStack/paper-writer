//! Overleaf import tests: zip safety + flattening, URL rewrite, local git clone,
//! token store, download discard.

use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Utc;
use tw_core::Paths;
use tw_core::project::{
    BibTool, CreateProjectParams, EngineKind, Language, LatexCompiler, Project, ProjectFiles, ProjectKind,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::cli::Cli;
use crate::commands::adopt::CompilerReason;

fn state(tmp: &Path) -> AppState {
    let paths = Paths::under(tmp);
    paths.ensure().unwrap();
    let store = store::Store::open(&paths.db()).unwrap();
    AppState::new(Cli::default(), paths, store).unwrap()
}

fn zip_options() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)
}

fn zip_file(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, bytes) in entries {
        zip.start_file(*name, zip_options()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

/// Rewrite one entry's local header name so it differs from the central
/// directory name (same length, so no offsets move).
fn zip_with_mismatched_local_name(path: &Path, central: &str, local: &str) {
    assert_eq!(central.len(), local.len());
    let mut bytes = std::fs::read(path).unwrap();
    let at = (0..bytes.len().saturating_sub(30 + central.len()))
        .filter(|&i| bytes[i..i + 4] == *b"PK\x03\x04")
        .find(|&i| &bytes[i + 30..i + 30 + central.len()] == central.as_bytes())
        .expect("local file header");
    bytes[at + 30..at + 30 + local.len()].copy_from_slice(local.as_bytes());
    std::fs::write(path, bytes).unwrap();
}

fn make_state(tmp: &Path) -> (AppState, PathBuf) {
    let state = state(tmp);
    let parent = state.paths.projects_default.clone();
    std::fs::create_dir_all(&parent).unwrap();
    (state, parent)
}

#[test]
fn limit_checks_refuse_entry_and_size_overflows() {
    assert!(check_entries(MAX_ENTRIES).is_ok());
    assert!(check_entries(MAX_ENTRIES + 1).is_err());
    assert!(check_sizes(MAX_FILE_BYTES, MAX_TOTAL_BYTES).is_ok());
    assert!(check_sizes(MAX_FILE_BYTES + 1, MAX_FILE_BYTES).is_err());
    assert!(check_sizes(0, MAX_TOTAL_BYTES + 1).is_err());
}

#[test]
fn a_zip_with_too_many_entries_is_refused_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("many.zip");
    let mut zip = ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
    for i in 0..=MAX_ENTRIES {
        zip.start_file(format!("{i}.tex"), SimpleFileOptions::default()).unwrap();
    }
    zip.finish().unwrap();
    let root = tmp.path().join("out");
    let err = extract_zip(&zip_path, &root).unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(!root.exists(), "nothing is written");
}

#[test]
fn a_file_over_200_mb_is_refused_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("big.zip");
    let mut zip = ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
    zip.start_file("big.tex", SimpleFileOptions::default()).unwrap();
    let chunk = vec![0u8; 8 * 1024 * 1024];
    let mut left = MAX_FILE_BYTES + 1;
    while left > 0 {
        let n = left.min(chunk.len() as u64) as usize;
        zip.write_all(&chunk[..n]).unwrap();
        left -= n as u64;
    }
    zip.finish().unwrap();
    let root = tmp.path().join("out");
    let err = extract_zip(&zip_path, &root).unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(!root.exists(), "nothing is written");
}

#[test]
fn one_top_folder_is_flattened_and_mac_junk_is_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("export.zip");
    zip_file(
        &zip_path,
        &[
            ("project/main.tex", b"\\documentclass{article}"),
            ("project/chapters/a.tex", b"\\section{A}"),
            ("__MACOSX/._main.tex", b"junk"),
        ],
    );
    let root = tmp.path().join("out");
    extract_zip(&zip_path, &root).unwrap();
    assert!(root.join("main.tex").is_file());
    assert!(root.join("chapters/a.tex").is_file());
    assert!(!root.join("project").exists(), "single top folder is flattened");
    assert!(!root.join("__MACOSX").exists(), "macOS junk never lands in the project");
}

#[test]
fn files_without_a_top_folder_stay_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("export.zip");
    zip_file(&zip_path, &[("main.tex", b"\\documentclass{article}"), ("chapters/a.tex", b"\\section{A}")]);
    let root = tmp.path().join("out");
    extract_zip(&zip_path, &root).unwrap();
    assert!(root.join("main.tex").is_file());
    assert!(root.join("chapters/a.tex").is_file());
}

#[test]
fn two_top_folders_are_not_flattened() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("export.zip");
    zip_file(&zip_path, &[("a/main.tex", b"\\documentclass{article}"), ("b/notes.tex", b"notes")]);
    let root = tmp.path().join("out");
    extract_zip(&zip_path, &root).unwrap();
    assert!(root.join("a/main.tex").is_file());
    assert!(root.join("b/notes.tex").is_file());
}

#[test]
fn unsafe_zip_paths_and_symlinks_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    // The same answer on every system: a zip made on Windows can be opened on a Mac and the other way round.
    for (name, entry) in [
        ("traversal", "../evil.tex"),
        ("nested-traversal", "a/../../evil.tex"),
        ("windows-traversal", "a\\..\\evil.tex"),
        ("absolute", "/etc/evil.tex"),
        ("windows-root", "\\evil.tex"),
        ("windows-drive", "C:\\evil.tex"),
        ("windows-drive-relative", "C:evil.tex"),
    ] {
        let zip_path = tmp.path().join(format!("{name}.zip"));
        zip_file(&zip_path, &[(entry, &b"x"[..])]);
        let root = tmp.path().join(format!("out-{name}"));
        let err = extract_zip(&zip_path, &root).expect_err(name);
        assert_eq!(err.kind, tw_core::ErrorKind::Invalid, "{name}: {err:?}");
        assert!(!root.exists(), "{name}: nothing is written");
    }

    let zip_path = tmp.path().join("symlink.zip");
    let mut zip = ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
    zip.add_symlink("main.tex", "/etc/passwd", zip_options()).unwrap();
    zip.finish().unwrap();
    let root = tmp.path().join("out-symlink");
    let err = extract_zip(&zip_path, &root).unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(!root.exists(), "nothing is written");
}

#[tokio::test]
async fn bad_zip_file_is_refused_without_leftovers() {
    let tmp = tempfile::tempdir().unwrap();
    let (state, parent) = make_state(tmp.path());
    let not_a_zip = tmp.path().join("notes.txt");
    std::fs::write(&not_a_zip, "not a zip").unwrap();
    let err = import_zip(&state, not_a_zip).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 0, "staging folder removed");
}

#[tokio::test]
async fn zip_with_a_different_local_header_name_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (state, parent) = make_state(tmp.path());
    let zip_path = tmp.path().join("mismatch.zip");
    zip_file(
        &zip_path,
        &[
            ("main.tex", b"\\documentclass{article}\n\\begin{document}x\\end{document}\n"),
            ("main-01.tex", b"\\section{X}\n"),
        ],
    );
    zip_with_mismatched_local_name(&zip_path, "main-01.tex", "../evil.txt");
    let err = import_zip(&state, zip_path).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(err.detail.as_deref().is_some_and(|d| d.contains("header inconsistency")), "{err:?}");
    assert!(!parent.join("evil.txt").exists(), "nothing lands beside the project folder");
    assert!(!tmp.path().join("evil.txt").exists(), "nothing lands outside the target folder");
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 0, "no folder left behind");
}

#[test]
fn git_urls_are_normalised_and_others_refused() {
    assert_eq!(
        normalize_git_url("https://git.overleaf.com/64f0abc123").unwrap(),
        "https://git.overleaf.com/64f0abc123"
    );
    assert_eq!(
        normalize_git_url("https://git.overleaf.com/64f0abc123.git").unwrap(),
        "https://git.overleaf.com/64f0abc123"
    );
    assert_eq!(
        normalize_git_url("https://www.overleaf.com/project/64f0abc123/").unwrap(),
        "https://git.overleaf.com/64f0abc123"
    );
    for bad in [
        "",
        "http://git.overleaf.com/abc",
        "https://github.com/a/b",
        "https://user:tok@git.overleaf.com/abc",
        "https://git.overleaf.com:8443/abc",
        "https://git.overleaf.com/",
        "https://git.overleaf.com/a/b",
        "https://www.overleaf.com/project/",
    ] {
        assert!(normalize_git_url(bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn a_detected_import_is_renamed_under_the_title() {
    let tmp = tempfile::tempdir().unwrap();
    let (_state, parent) = make_state(tmp.path());
    let staging = tempfile::tempdir_in(&parent).unwrap();
    let root = staging.path().join("export");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tex"), "\\documentclass{article}\n").unwrap();
    let detection = AdoptDetection {
        path: root.display().to_string(),
        path_display: tw_core::paths::display(&root),
        registered: None,
        title: "Seminar Thesis".into(),
        kind: ProjectKind::SeminarReport,
        main_candidates: vec!["main.tex".into()],
        main: Some("main.tex".into()),
        compiler: LatexCompiler::Pdflatex,
        compiler_reason: CompilerReason::Default,
        bibliography: BibTool::None,
        chapters: vec![],
        bib_files: vec![],
        bib_entries: 0,
    };
    let target = move_to_projects(&parent, &root, &detection.title).await.unwrap();
    assert_eq!(target.file_name().and_then(|n| n.to_str()), Some("seminar-thesis"));
    assert!(target.join("main.tex").is_file());
    let located = located(detection, target.clone());
    assert_eq!(located.path, target.display().to_string());
    assert!(Path::new(&located.path_display).ends_with("Thesis/seminar-thesis"), "{}", located.path_display);
    assert_eq!(located.registered, None);
    assert!(!root.exists(), "staging folder is emptied");
}

#[tokio::test]
async fn zip_import_returns_the_detection_for_the_set_up_sheet() {
    let tmp = tempfile::tempdir().unwrap();
    let (state, parent) = make_state(tmp.path());
    let zip_path = tmp.path().join("seminar-thesis-export.zip");
    zip_file(
        &zip_path,
        &[
            (
                "main.tex",
                b"\\documentclass{report}\n\\title{Seminar Thesis}\n\\begin{document}\n\\include{chapters/one}\n\\end{document}\n",
            ),
            ("chapters/one.tex", b"\\chapter{One}\n"),
        ],
    );
    let detection = import_zip(&state, zip_path).await.unwrap();
    assert_eq!(detection.title, "Seminar Thesis");
    assert_eq!(detection.main.as_deref(), Some("main.tex"));
    assert!(detection.chapters.iter().any(|c| c.ends_with("one.tex")), "{:?}", detection.chapters);
    let target = PathBuf::from(&detection.path);
    assert_eq!(target.file_name().and_then(|n| n.to_str()), Some("seminar-thesis"));
    assert!(target.join("main.tex").is_file());
    assert_eq!(target.parent(), Some(parent.as_path()));
    assert!(Path::new(&detection.path_display).ends_with("Thesis/seminar-thesis"), "{}", detection.path_display);
    assert_eq!(detection.registered, None);
}

#[tokio::test]
async fn zip_without_a_latex_main_is_refused_and_leaves_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let (state, parent) = make_state(tmp.path());
    let zip_path = tmp.path().join("notes.zip");
    zip_file(&zip_path, &[("main.tex", b"just notes, no documentclass")]);
    let err = import_zip(&state, zip_path).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(err.message.contains("no .tex file"), "{}", err.message);
    assert_eq!(std::fs::read_dir(&parent).unwrap().count(), 0, "no folder left behind");
}

#[test]
fn clone_from_a_local_bare_remote_removes_origin() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("main.tex"), "\\documentclass{article}\n\\begin{document}\nHi\n\\end{document}\n").unwrap();
    vcs::init(&src, &vcs::Author::default()).unwrap();
    let bare = tmp.path().join("remote.git");
    // HEAD on the pushed branch, as on a real remote (not the machine's `init.defaultBranch`).
    let mut opts = git2::RepositoryInitOptions::new();
    opts.bare(true);
    opts.initial_head("main").unwrap();
    git2::Repository::init_opts(&bare, &opts).unwrap();
    let url = tw_core::fsutil::file_url(&bare);
    vcs::set_remote(&src, &url).unwrap();
    vcs::push(&src, None).unwrap();

    let dest = tmp.path().join("Thesis/overleaf-project");
    clone_repo(&url, &dest, None, |_| {}).unwrap();
    assert!(dest.join("main.tex").is_file());
    assert_eq!(vcs::remote_url(&dest).unwrap(), None, "no push back to Overleaf");

    // The token path uses user `git` and never prints the secret.
    let credentials = vcs::Credentials::overleaf_token("ov_SECRET_TOKEN");
    assert!(!format!("{credentials:?}").contains("ov_SECRET_TOKEN"));
    let dest2 = tmp.path().join("Thesis/with-token");
    clone_repo(&url, &dest2, Some(credentials), |_| {}).unwrap();
    assert!(dest2.join("main.tex").is_file());

    // A second clone into the same folder is refused.
    assert!(clone_repo(&url, &dest, None, |_| {}).is_err());
}

#[test]
fn token_store_set_get_forget() {
    use super::token::{MemoryStore, TokenStore};
    let store = MemoryStore::default();
    assert_eq!(store.get().unwrap(), None);
    store.set("ov_abc").unwrap();
    assert_eq!(store.get().unwrap().as_deref(), Some("ov_abc"));
    store.forget().unwrap();
    assert_eq!(store.get().unwrap(), None);
}

#[test]
fn clone_token_prefers_what_the_user_typed_over_the_saved_one() {
    use super::token::{MemoryStore, TokenStore};
    let store = MemoryStore::default();
    assert!(resolve_token(None, &store).is_err(), "no token → plain error");
    store.set("ov_saved").unwrap();
    assert_eq!(resolve_token(None, &store).unwrap(), "ov_saved");
    assert_eq!(resolve_token(Some("ov_typed".into()), &store).unwrap(), "ov_typed");
}

#[tokio::test]
async fn discard_only_removes_imported_unregistered_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let (state, parent) = make_state(tmp.path());

    // Never imported → refused.
    let unknown = parent.join("unknown");
    std::fs::create_dir_all(&unknown).unwrap();
    let err = discard(&state, unknown.clone()).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Invalid);
    assert!(unknown.exists());

    // Imported → removed (Cancel on the Set up sheet).
    let imported = parent.join("imported");
    std::fs::create_dir_all(&imported).unwrap();
    record_created(&imported);
    discard(&state, imported.clone()).await.unwrap();
    assert!(!imported.exists());

    // Imported but already registered → refused, folder stays.
    let params = CreateProjectParams {
        title: "Taken".into(),
        kind: ProjectKind::MastersThesis,
        engine: EngineKind::Typst,
        template_id: "uni-ms-thesis".into(),
        template_variant: None,
        field: None,
        due: None,
        language: Language::En,
        location: None,
        github: None,
        citation_style: None,
        body_font: None,
        body_size: None,
        parts: None,
        page_limit: None,
        abstract_languages: None,
    };
    let files = ProjectFiles {
        files: vec![("main.typ".into(), b"= Hi\n".to_vec())],
        chapters: vec![],
        template_version: "0.1.0".into(),
        engine_version: tw_core::project::DEFAULT_TYPST_VERSION.into(),
        main: "main.typ".into(),
        latex: None,
    };
    let project = Project::create(&params, files, &parent, Utc::now()).unwrap();
    state.store.reindex_and_upsert(&project.root).unwrap();
    record_created(&project.root);
    let err = discard(&state, project.root.clone()).await.unwrap_err();
    assert_eq!(err.kind, tw_core::ErrorKind::Conflict);
    assert!(project.root.exists());
}
