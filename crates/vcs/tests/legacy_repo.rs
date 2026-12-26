//! Compatibility with a repository written by 0.9.0 (git2 0.20 / libgit2 1.9.7):
//! the fixture is a tar of a project created through `vcs` (init milestone, two
//! autosaves, a version with milestone tag, and a deleted chapter).

use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{DateTime, TimeZone, Utc};
use git2::Repository;
use vcs::{Area, Author, CommitRequest, Kind, LogQuery, Milestone, Scope, Trailers, changed_paths};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/legacy-0.9.0-repo.tar");
const INIT: &str = "16fcfac1f990ed8c8323bba877652d1929c98663";
const AUTOSAVE_1: &str = "b8074aa8d2253ceb507f2454a03329f96a03edef";
const VERSION_2: &str = "61341441f638db9d6b25cf723e1b955bc646ade2";
const AUTOSAVE_2: &str = "7bd560f578a7c5e6fa3b7641be0d2a8fde0fd85b";

fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 1, h, m, s).unwrap()
}

fn extract() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let file = std::fs::File::open(FIXTURE).unwrap();
    let mut archive = tar::Archive::new(file);
    archive.unpack(tmp.path()).unwrap();
    let root = tmp.path().join("project");
    assert!(root.join(".git").is_dir());
    (tmp, root)
}

fn fsck(root: &Path) {
    let out = Command::new("git")
        .args(["-C", root.to_str().unwrap(), "fsck", "--strict", "--no-dangling"])
        .output()
        .expect("run git fsck");
    assert!(
        out.status.success(),
        "git fsck failed for {}:\nstdout: {}\nstderr: {}",
        root.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn legacy_repository_opens_with_same_history_milestones_and_restore() {
    let (_tmp, root) = extract();
    assert_eq!(vcs::head_id(&root).as_deref(), Some(AUTOSAVE_2));

    // History reads the same commits, kinds, files and titles.
    let none = |_: &str| None;
    let page = vcs::log(&root, &LogQuery { limit: 50, ..Default::default() }, &none).unwrap();
    let got: Vec<(&str, Kind, &str, Vec<&str>)> = page
        .entries
        .iter()
        .map(|e| (e.id.as_str(), e.kind, e.title.as_str(), e.files.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(
        got,
        vec![
            (AUTOSAVE_2, Kind::Autosave, "Autosave", vec!["chapters/02-methods.typ"]),
            (VERSION_2, Kind::Version, "First draft", vec!["main.typ"]),
            (AUTOSAVE_1, Kind::Autosave, "Autosave", vec!["chapters/03-results.typ", "main.typ"]),
            (
                INIT,
                Kind::Version,
                "Create thesis",
                vec![
                    ".gitignore",
                    "chapters/01-introduction.typ",
                    "chapters/02-methods.typ",
                    "main.typ",
                    "thesis.toml"
                ]
            ),
        ]
    );
    assert!(page.entries.iter().all(|e| e.author == "Lena Hoffmann"));
    assert_eq!(page.entries[2].words, vcs::WordDelta { added: 4, removed: 1 });

    // Labels follow the same order (v1, v1.1, v2, v2.1).
    let labels = vcs::labels(&root, Area::Writing).unwrap();
    assert_eq!(labels.get(INIT).map(String::as_str), Some("v1"));
    assert_eq!(labels.get(AUTOSAVE_1).map(String::as_str), Some("v1.1"));
    assert_eq!(labels.get(VERSION_2).map(String::as_str), Some("v2"));
    assert_eq!(labels.get(AUTOSAVE_2).map(String::as_str), Some("v2.1"));
    assert_eq!(vcs::latest_version(&root).unwrap(), Some((2, VERSION_2.to_string())));
    assert_eq!(vcs::next_version(&root).unwrap(), 3);
    assert_eq!(vcs::file_at(&root, "v1", "main.typ").unwrap().as_deref(), Some("= Hello\n"));
    assert_eq!(
        vcs::file_at(&root, "v2", "main.typ").unwrap().as_deref(),
        Some("= Hello\n\nIntroduction.\n\nVersion two.\n")
    );

    // Milestone tags and their metadata read the same.
    assert_eq!(
        vcs::milestones(&root).unwrap(),
        vec![
            Milestone {
                tag: "milestone/v2".into(),
                version: Some(2),
                commit: VERSION_2.into(),
                title: "Sent to supervisor".into(),
                note: Some("Chapters 1–3".into()),
                export: Some("exports/Legacy_v2_review.pdf".into()),
                export_sha: Some("abc123".into()),
                export_pages: Some(38),
                time: at(11, 0, 0),
            },
            Milestone {
                tag: "milestone/v1".into(),
                version: Some(1),
                commit: INIT.into(),
                title: "Create thesis".into(),
                note: None,
                export: None,
                export_sha: None,
                export_pages: None,
                time: at(9, 0, 0),
            },
        ]
    );

    // Restore from v2 brings the deleted chapter back; restoring HEAD deletes it again.
    assert_eq!(vcs::restore_paths(&root, "v2", &Scope::All).unwrap(), vec!["chapters/02-methods.typ"]);
    let out = vcs::checkout_paths(&root, "v2", &Scope::All).unwrap();
    assert_eq!(out.written, vec!["chapters/02-methods.typ"]);
    assert!(out.deleted.is_empty());
    assert_eq!(std::fs::read_to_string(root.join("chapters/02-methods.typ")).unwrap(), "= Methods\n");
    let out = vcs::checkout_paths(&root, "HEAD", &Scope::All).unwrap();
    assert!(out.written.is_empty());
    assert_eq!(out.deleted, vec!["chapters/02-methods.typ"]);
    assert!(!root.join("chapters/02-methods.typ").exists());

    fsck(&root);
}

#[test]
fn legacy_repository_accepts_new_autosaves_push_and_fetch() {
    let (tmp, root) = extract();
    let (_t2, other) = (tempfile::tempdir().unwrap(), tmp.path().join("other"));

    // New autosave commit on top of the legacy history.
    std::fs::write(root.join("main.typ"), "= Hello\n\nIntroduction.\n\nVersion two.\n\nNew sentence.\n").unwrap();
    let new_autosave = vcs::commit(
        &root,
        &CommitRequest {
            title: "Autosave".into(),
            trailers: Trailers { kind: Some(Kind::Autosave), ..Default::default() },
            author: Author {
                name: Some("Lena Hoffmann".into()),
                email: Some("lena@example.org".into()),
                time: Some(at(12, 0, 0)),
            },
            ..Default::default()
        },
    )
    .unwrap()
    .expect("new autosave commit");
    assert_eq!(new_autosave.files, vec!["main.typ"]);
    assert!(changed_paths(&root, &Scope::All).unwrap().is_empty());
    assert_eq!(vcs::head_id(&root).as_deref(), Some(new_autosave.id.as_str()));
    let page = vcs::log(&root, &LogQuery { limit: 50, ..Default::default() }, &|_| None).unwrap();
    assert_eq!(page.entries.len(), 5);
    assert_eq!(page.entries[0].id, new_autosave.id);

    // Push to a local bare repo, then another clone autosaves and pushes; fetch updates the tracking ref.
    let bare = tmp.path().join("remote.git");
    let mut opts = git2::RepositoryInitOptions::new();
    opts.bare(true);
    opts.initial_head("main").unwrap();
    Repository::init_opts(&bare, &opts).unwrap();
    let url = format!("file://{}", bare.display());
    vcs::set_remote(&root, &url).unwrap();
    vcs::push(&root, None).unwrap();
    let counts = vcs::remote_counts(&root).unwrap();
    assert_eq!((counts.ahead, counts.behind, counts.milestones, counts.has_remote_main), (0, 0, 2, true));
    {
        let remote = Repository::open_bare(&bare).unwrap();
        assert_eq!(remote.refname_to_id("refs/heads/main").unwrap().to_string(), new_autosave.id);
        assert!(remote.refname_to_id("refs/tags/milestone/v1").is_ok());
        assert!(remote.refname_to_id("refs/tags/milestone/v2").is_ok());
    }

    vcs::clone::clone(&url, &other, None, |_| {}).unwrap();
    assert_eq!(vcs::head_id(&other).as_deref(), Some(new_autosave.id.as_str()));
    let other_repo = Repository::open(&other).unwrap();
    let parent = other_repo.head().unwrap().peel_to_commit().unwrap();
    let sig = git2::Signature::now("Lena Hoffmann", "lena@example.org").unwrap();
    let tree = parent.tree().unwrap();
    other_repo.commit(Some("HEAD"), &sig, &sig, "Other Mac\n\nThesis-Kind: autosave\n", &tree, &[&parent]).unwrap();
    let other_head = vcs::head_id(&other).unwrap();
    vcs::push(&other, None).unwrap();

    vcs::fetch(&root, None).unwrap();
    let counts = vcs::remote_counts(&root).unwrap();
    assert_eq!((counts.ahead, counts.behind, counts.milestones, counts.has_remote_main), (0, 1, 2, true));
    let repo = Repository::open(&root).unwrap();
    assert_eq!(repo.refname_to_id(vcs::remote::TRACKING_REF).unwrap().to_string(), other_head);
    assert!(repo.find_reference("refs/tags/milestone/v2").is_ok());

    fsck(&root);
    fsck(&other);
    fsck(&bare);
}
