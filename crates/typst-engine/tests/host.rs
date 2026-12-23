//! Engine host against the real engine binary: pipelining, compile
//! coalescing, crash recovery with overlay/edit replay.

use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::{Duration, Instant};

use engine_host::{EngineConfig, EngineHost, OpenProject, RenderFormat, Request, Response};
#[cfg(unix)]
use engine_host::{HostEvent, TextEdit};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn host() -> EngineHost {
    EngineHost::new(EngineConfig::new(PathBuf::from(env!("CARGO_BIN_EXE_tw-typst-engine"))))
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

async fn opened(host: &EngineHost) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixtures().join("thesis"), dir.path());
    let open = OpenProject {
        root: dir.path().to_path_buf(),
        main: "main.typ".into(),
        system_fonts: true,
        ..Default::default()
    };
    assert_eq!(host.call(Request::Open(open)).await.unwrap(), Response::Ok);
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn compiles_are_coalesced_latest_rev_wins() {
    let host = host();
    let _dir = opened(&host).await;
    // 1 starts, 2..4 queue up and supersede each other; 5 runs last.
    let (r1, r2, r3, r4, r5) =
        tokio::join!(host.compile(1), host.compile(2), host.compile(3), host.compile(4), host.compile(5));
    assert_eq!(r1.unwrap().unwrap().rev, 1);
    assert_eq!(r2.unwrap(), None);
    assert_eq!(r3.unwrap(), None);
    assert_eq!(r4.unwrap(), None);
    assert_eq!(r5.unwrap().unwrap().rev, 5);
    // The slot is free again afterwards.
    assert_eq!(host.compile(6).await.unwrap().unwrap().rev, 6);
}

#[tokio::test(flavor = "multi_thread")]
async fn pipelined_requests_are_routed_by_id() {
    let host = host();
    let _dir = opened(&host).await;
    assert!(host.compile(1).await.unwrap().unwrap().ok);
    let svg = RenderFormat::Svg { fallback_scale: 2.0 };
    let (a, b, c, d) = tokio::join!(
        host.call(Request::RenderPages { pages: vec![0], format: svg }),
        host.call(Request::DocumentInfo),
        host.call(Request::RenderPages { pages: vec![2], format: svg }),
        host.call(Request::ListFonts),
    );
    assert!(matches!(a.unwrap(), Response::Rendered(p) if p[0].page == 0));
    assert!(matches!(b.unwrap(), Response::DocumentInfo(_)));
    assert!(matches!(c.unwrap(), Response::Rendered(p) if p[0].page == 2));
    assert!(matches!(d.unwrap(), Response::Fonts(_)));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn kill_9_recovers_with_edits_replayed() {
    let host = host();
    let dir = opened(&host).await;
    let mut events = host.events();

    // An open buffer with incremental edits (not on disk).
    let path = "chapters/one.typ";
    let text = std::fs::read_to_string(dir.path().join(path)).unwrap();
    host.call(Request::SetFile { path: path.into(), content: Some(text.clone()) }).await.unwrap();
    let at = text.find("combines").unwrap() as u32;
    let edits = vec![TextEdit { start: at, end: at + 8, text: "fuses".into() }];
    host.call(Request::Update { path: path.into(), edits }).await.unwrap();
    host.call(Request::Viewport { pages: vec![2] }).await.unwrap();
    let before = host.compile(1).await.unwrap().unwrap();
    assert!(before.ok);
    let expected = text.replacen("combines", "fuses", 1);
    assert_eq!(host.overlay_text(path).await.as_deref(), Some(expected.as_str()));

    // kill -9 behind the host's back.
    let pid = host.pid().await.expect("running");
    let status = std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap();
    assert!(status.success());
    tokio::time::sleep(Duration::from_millis(50)).await;

    // The next request restarts transparently and sees the same document.
    let started = Instant::now();
    let after = host.compile(2).await.unwrap().unwrap();
    let recovery = started.elapsed();
    assert!(after.ok);
    assert_eq!(after.pages, before.pages, "replayed overlay + edits give the same pages");
    assert_ne!(host.pid().await, Some(pid));
    eprintln!("recovery after kill -9 (restart + replay + full compile): {recovery:?}");
    assert!(recovery < Duration::from_secs(1), "recovered in {recovery:?}");

    let mut seen = Vec::new();
    while let Ok(e) = events.try_recv() {
        seen.push(e);
    }
    assert_eq!(seen, vec![HostEvent::Restarting, HostEvent::Restarted]);

    // Edits after the restart keep working against the replayed text.
    let at = expected.find("fuses").unwrap() as u32;
    host.call(Request::Update {
        path: path.into(),
        edits: vec![TextEdit { start: at, end: at + 5, text: "combines".into() }],
    })
    .await
    .unwrap();
    assert_eq!(host.overlay_text(path).await.as_deref(), Some(text.as_str()));
    assert!(host.compile(3).await.unwrap().unwrap().ok);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn page_request_after_a_crash_replays_the_compile() {
    // Owner review 5 #1: after an idle stop or crash, `RenderPages` must not see
    // "nothing compiled yet"; the host replays the last compile with the project.
    let host = host();
    let _dir = opened(&host).await;
    let before = host.compile(1).await.unwrap().unwrap();
    assert!(before.ok);
    let pid = host.pid().await.expect("running");
    std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    // No Compile on this request: the replay has to restore the compiled document.
    let rendered = host
        .call(Request::RenderPages { pages: vec![0], format: RenderFormat::Svg { fallback_scale: 2.0 } })
        .await
        .expect("a page after the crash");
    assert!(
        matches!(rendered, Response::Rendered(ref pages) if pages.len() == 1 && pages[0].page == 0),
        "{rendered:?}"
    );
    assert_ne!(host.pid().await, Some(pid));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn crash_during_edit_is_covered_by_replay() {
    let host = host();
    let dir = opened(&host).await;
    let path = "chapters/two.typ";
    let text = std::fs::read_to_string(dir.path().join(path)).unwrap();
    // Not opened as an overlay yet: the host reads the disk version.
    let pid = host.pid().await.unwrap();
    std::process::Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let r = host
        .call(Request::Update { path: path.into(), edits: vec![TextEdit { start: 0, end: 0, text: "// x\n".into() }] })
        .await;
    assert_eq!(r.unwrap(), Response::Ok);
    assert_eq!(host.overlay_text(path).await.unwrap(), format!("// x\n{text}"));
    // Out-of-range edits are rejected by the host before reaching the engine.
    let r = host
        .call(Request::Update { path: path.into(), edits: vec![TextEdit { start: 0, end: 9999, text: String::new() }] })
        .await;
    assert!(r.is_err());
    assert!(host.compile(1).await.unwrap().unwrap().ok);
}
