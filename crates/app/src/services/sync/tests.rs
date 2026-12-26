//! Service-level tests for the sync slice: backup status/settings, connect later,
//! conflict DTOs (never markers), open from GitHub.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use crate::commands::sync::BackupState;
use crate::services::frontmatter::tests::demo;

fn at() -> chrono::DateTime<chrono::Utc> {
    "2026-11-05T13:36:00Z".parse().unwrap()
}

/// Bare remote with `main` as HEAD, independent of the machine's `init.defaultBranch`.
fn bare_repo(path: &std::path::Path) {
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(vcs::DEFAULT_BRANCH).unwrap();
    opts.bare(true);
    git2::Repository::init_opts(path, &opts).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn status_settings_and_cadence_roundtrip() {
    let d = demo();
    let (s, id) = (&d.state, d.thesis);
    let st = status(s, id).await.unwrap();
    // The seed pushes v24 to `<demo>/remote.git`, so the demo is "backed up".
    assert_eq!(st.state, BackupState::Idle);
    assert_eq!(st.ahead_by, 0);
    assert_eq!(st.last_push_at, Some("2026-11-05T13:32:00Z".parse().unwrap()), "05A 'backed up 4 min ago'");
    assert!(st.large_files.is_empty());

    let settings = settings(s, id).await.unwrap();
    assert_eq!(settings.repository.as_ref().map(|r| r.name.as_str()), Some("masters-thesis"));
    assert!(settings.backup);
    assert!(!settings.github_connected, "the demo remembers the account but has no token");
    assert_eq!(settings.status.state, BackupState::Idle);

    // "Back up now" works without a token when the remote is a local folder (demo).
    assert_eq!(backup_now(s, id).await.unwrap().state, BackupState::Idle);

    // 10B switch persists in thesis.toml.
    let settings = set_backup(s, id, false).await.unwrap();
    assert!(!settings.backup);
    let p = Project::open(&d.thesis_root).unwrap();
    assert!(!p.manifest.vcs.backup);
}

#[tokio::test(flavor = "multi_thread")]
async fn backup_now_pushes_the_whole_history_to_a_local_remote() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let bare = tempfile::tempdir().unwrap();
    let remote = bare.path().join("remote.git");
    bare_repo(&remote);
    let url = format!("file://{}", remote.display());
    vcs::set_remote(&root, &url).unwrap();
    let mut p = Project::open(&root).unwrap();
    p.manifest.vcs.remote = Some(url);
    p.save_manifest().unwrap();

    let ctx = s.sync.ctx(s, id).unwrap();
    let started = std::time::Instant::now();
    let st = ctx.run(true).await;
    eprintln!("PERF backup now (exclude + settle + fetch + push, local bare): {} ms", started.elapsed().as_millis());
    assert_eq!(st.state, BackupState::Idle);
    assert!(st.last_push_at.is_some(), "persisted for 'backed up … ago'");
    assert_eq!(st.ahead_by, 0);
    assert!(st.milestones_backed_up >= 1);
    let bare = git2::Repository::open_bare(&remote).unwrap();
    assert_eq!(bare.refname_to_id("refs/heads/main").unwrap().to_string(), vcs::head_id(&root).unwrap());
    assert!(root.join(crate::services::sync::backup::PERSIST_FILE).is_file());
}

#[tokio::test(flavor = "multi_thread")]
async fn connect_later_needs_a_sign_in() {
    let d = demo();
    let e =
        connect(&d.state, d.thesis, ConnectTarget::Existing { url: "https://github.com/jkeller/legal-qa.git".into() })
            .await
            .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Auth);
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnect_forgets_the_remote_but_keeps_the_history() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let bare = tempfile::tempdir().unwrap();
    let remote = bare.path().join("remote.git");
    bare_repo(&remote);
    let url = format!("file://{}", remote.display());
    vcs::set_remote(&root, &url).unwrap();
    let mut p = Project::open(&root).unwrap();
    p.manifest.vcs.remote = Some(url);
    p.save_manifest().unwrap();

    let settings = disconnect(s, id).await.unwrap();
    assert!(settings.repository.is_none());
    assert_eq!(vcs::remote_url(&root).unwrap(), None);
    assert!(Project::open(&root).unwrap().manifest.vcs.remote.is_none());
    assert!(vcs::head_id(&root).is_some(), "local history is untouched");
    assert!(vcs::remote_counts(&root).unwrap().ahead > 0, "everything counts as local again");
    assert_eq!(status(s, id).await.unwrap().state, BackupState::LocalOnly);
}

#[tokio::test(flavor = "multi_thread")]
async fn quit_pushes_waiting_commits_within_the_budget() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let bare = tempfile::tempdir().unwrap();
    let remote = bare.path().join("remote.git");
    bare_repo(&remote);
    let url = format!("file://{}", remote.display());
    vcs::remove_remote(&root).unwrap();
    vcs::set_remote(&root, &url).unwrap();
    assert!(vcs::remote_counts(&root).unwrap().ahead > 0);

    let ctx = s.sync.ctx(s, id).unwrap();
    ctx.push_on_quit(std::time::Duration::from_secs(5));
    let bare = git2::Repository::open_bare(&remote).unwrap();
    assert_eq!(bare.refname_to_id("refs/heads/main").unwrap().to_string(), vcs::head_id(&root).unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn backup_status_transitions() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let ctx = s.sync.ctx(s, id).unwrap();
    assert_eq!(ctx.status().state, BackupState::Idle, "demo remote, nothing running");

    ctx.runtime.lock().unwrap().running = true;
    assert_eq!(ctx.status().state, BackupState::Pushing);
    ctx.runtime.lock().unwrap().running = false;

    ctx.runtime.lock().unwrap().reason = Some("GitHub is unreachable".into());
    let failed = ctx.status();
    assert_eq!(failed.state, BackupState::Failed);
    assert_eq!(failed.reason.as_deref(), Some("GitHub is unreachable"));
    ctx.runtime.lock().unwrap().reason = None;

    vcs::set_remote(&root, "https://github.com/lena/masters-thesis.git").unwrap();
    assert_eq!(ctx.status().state, BackupState::NotConnected, "HTTPS remote without a token");

    vcs::remove_remote(&root).unwrap();
    assert_eq!(ctx.status().state, BackupState::LocalOnly);
    crate::services::sync::backup::mark_needs_access(&root, "lena/masters-thesis").unwrap();
    assert_eq!(ctx.status().state, BackupState::NeedsAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn conflicts_come_from_sync_json_never_from_markers() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let state = vcs::sync::ConflictState {
        theirs: "2222222222222222222222222222222222222222".into(),
        ours: "1111111111111111111111111111111111111111".into(),
        files: vec![vcs::sync::ConflictEntry {
            path: "chapters/03-retrieval.typ".into(),
            base: None,
            ours: None,
            theirs: None,
            hunks: 2,
            structured: false,
        }],
        choices: Default::default(),
        ours_time: at(),
        theirs_time: at(),
    };
    std::fs::create_dir_all(root.join(".thesis")).unwrap();
    std::fs::write(root.join(".thesis/sync.json"), serde_json::to_vec(&state).unwrap()).unwrap();

    let list = conflicts(s, id).await.unwrap();
    assert_eq!(list.files.len(), 1);
    assert_eq!(list.files[0].path, "chapters/03-retrieval.typ");
    assert_eq!(list.files[0].title, "Chapter 3", "outline position, not the file name");
    assert_eq!(list.files[0].hunks, 2);
    assert_eq!(list.mine_at, Some(at()));
    assert_eq!(list.theirs_at, Some(at()));

    // The review's word marks always come from the common ancestor.
    let spans = spans("The cat sat on the mat.", "The dog sat on the mat.");
    assert!(spans.iter().any(|s| s.changed && s.text.contains("dog")));
    assert!(spans.iter().any(|s| !s.changed && s.text.contains("mat")));
}

#[tokio::test(flavor = "multi_thread")]
async fn files_over_50_mb_are_excluded_and_reported() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    let big = root.join("field-data.bin");
    let f = std::fs::File::create(&big).unwrap();
    f.set_len(vcs::sync::LARGE_FILE_LIMIT + 1).unwrap();
    drop(f);

    let st = status(s, id).await.unwrap();
    assert_eq!(st.large_files.len(), 1);
    assert_eq!(st.large_files[0].path, "field-data.bin");
    assert!(st.large_files[0].bytes > vcs::sync::LARGE_FILE_LIMIT);
    let gi = std::fs::read_to_string(root.join(".gitignore")).unwrap();
    assert!(gi.contains("/field-data.bin"), "gitignored before any commit: {gi}");
}

#[tokio::test(flavor = "multi_thread")]
async fn open_remote_uses_an_existing_clone() {
    let d = demo();
    let (s, id, root) = (&d.state, d.thesis, d.thesis_root.clone());
    vcs::set_remote(&root, "https://github.com/jkeller/legal-qa.git").unwrap();
    let seen = Arc::new(AtomicBool::new(false));
    let flag = seen.clone();
    let summary =
        open_remote(s, "jkeller".into(), "legal-qa".into(), move |_| flag.store(true, Ordering::SeqCst)).await.unwrap();
    assert_eq!(summary.id, id);
    assert!(seen.load(Ordering::SeqCst), "progress finishes without cloning");
}

#[test]
fn conflict_word_spans_flow_on_one_line() {
    let spans = super::spans(
        "Tessera decides per segment\nand critiques it.",
        "Tessera retrieves on demand, segment by segment,\nand critiques it.",
    );
    assert!(spans.iter().all(|s| !s.text.contains('\n') && !s.text.contains('\r') && !s.text.contains('\t')));
    let joined: String = spans.into_iter().map(|s| s.text).collect();
    assert!(joined.contains("segment, and critiques"));
}
