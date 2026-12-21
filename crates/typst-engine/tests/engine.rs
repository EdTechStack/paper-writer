//! Engine handshake + compile of a fixture project through the real host
//! (spawns the `tw-typst-engine` binary built for this test run).

use std::collections::BTreeMap;
use std::path::PathBuf;

use engine_host::{EngineConfig, EngineHost, OpenProject, PdfStandard, Request, Response, Severity, render_thumbnail};
use engine_protocol::PackageNamespace;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn host() -> EngineHost {
    EngineHost::new(EngineConfig::new(PathBuf::from(env!("CARGO_BIN_EXE_tw-typst-engine"))))
}

fn open(root: PathBuf) -> OpenProject {
    OpenProject {
        root,
        main: "main.typ".into(),
        inputs: BTreeMap::from([("tw-mode".into(), "review".into())]),
        // No components fonts in tests: use the system fonts so text has glyphs.
        system_fonts: true,
        package_namespaces: vec![PackageNamespace { namespace: "tw".into(), dir: fixtures().join("templates") }],
        ..Default::default()
    }
}

fn compiled(r: Response) -> engine_host::CompileResult {
    match r {
        Response::Compiled(c) => c,
        other => panic!("expected Compiled, got {other:?}"),
    }
}

#[tokio::test]
async fn handshake_compile_render_export() {
    let host = host();
    assert_eq!(host.start().await.unwrap(), "0.15.1");

    let project = tempfile::tempdir().unwrap();
    copy_dir(&fixtures().join("hello"), project.path());
    assert_eq!(host.call(Request::Open(open(project.path().to_path_buf()))).await.unwrap(), Response::Ok);

    // Cold + warm compile.
    let cold = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(cold.ok, "diagnostics: {:?}", cold.diagnostics);
    assert!(cold.diagnostics.iter().all(|d| d.severity != Severity::Error));
    assert_eq!(cold.page_count, 2);
    assert_eq!(cold.pages.len(), 2);
    let warm = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert_eq!(warm.pages, cold.pages, "unchanged input → identical page hashes");
    eprintln!("fixture compile: cold {} ms, warm {} ms", cold.duration_ms, warm.duration_ms);

    // Overlay edit with an error → diagnostics with a resolved span; pages of the
    // last successful build are kept.
    let bad = "#import \"@tw/fixture:0.1.0\": thesis\n\n= Intro\n\n#undefined-thing\n";
    host.call(Request::SetFile { path: "main.typ".into(), content: Some(bad.into()) }).await.unwrap();
    let err = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(!err.ok);
    let e = err.diagnostics.iter().find(|d| d.severity == Severity::Error).expect("an error");
    let span = e.span.as_ref().expect("span");
    assert_eq!((span.path.as_str(), span.line), ("main.typ", 5), "{e:?}");
    assert_eq!(err.page_count, 2);

    // Overlay only touches page 2 → page 1 hash stays, page 2 changes.
    // (Baseline after restoring main.typ: its reparse renumbers spans.)
    host.call(Request::SetFile { path: "main.typ".into(), content: None }).await.unwrap();
    let cold = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(cold.ok);
    host.call(Request::SetFile {
        path: "chapters/two.typ".into(),
        content: Some("#pagebreak()\n\n= Second page\n\nEdited.\n".into()),
    })
    .await
    .unwrap();
    let edited = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(edited.ok);
    assert_eq!(edited.pages[0].hash, cold.pages[0].hash);
    assert_ne!(edited.pages[1].hash, cold.pages[1].hash);

    // Thumbnail PNG.
    match host.call(Request::RenderThumbnail { page: 0, width_px: 300 }).await.unwrap() {
        Response::Thumbnail { png, width, height } => {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!(width, 300);
            assert!(height > width, "A4 is portrait");
        }
        other => panic!("{other:?}"),
    }

    // PDF + PDF/A-2b export.
    for standard in [None, Some(PdfStandard::A2b)] {
        let out = project.path().join("exports").join(format!("out-{}.pdf", standard.is_some()));
        match host
            .call(Request::ExportPdf(engine_protocol::ExportPdf {
                out: out.clone(),
                standard,
                pages: None,
                inputs: None,
                ident: None,
            }))
            .await
            .unwrap()
        {
            Response::Exported { bytes, .. } => {
                let data = std::fs::read(&out).unwrap();
                assert_eq!(data.len() as u64, bytes);
                assert!(data.starts_with(b"%PDF-"));
            }
            other => panic!("{other:?}"),
        }
    }

    host.shutdown().await;
}

#[tokio::test]
async fn host_thumbnail_helper_and_crash_recovery() {
    let host = host();
    let project = tempfile::tempdir().unwrap();
    copy_dir(&fixtures().join("hello"), project.path());
    let out = project.path().join(".thesis/thumb.png");
    let result = render_thumbnail(&host, open(project.path().to_path_buf()), &out, 200).await.unwrap();
    assert!(result.ok);
    assert!(std::fs::read(&out).unwrap().starts_with(b"\x89PNG"));

    // Unknown package namespace → a compile error, not an engine failure.
    host.call(Request::SetFile { path: "main.typ".into(), content: Some("#import \"@nope/x:0.1.0\": y\n".into()) })
        .await
        .unwrap();
    let r = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(!r.ok);
    host.call(Request::SetFile { path: "main.typ".into(), content: None }).await.unwrap();

    // Kill the process behind the host's back: the next request respawns and
    // replays Open, so compiling still works.
    host.restart().await;
    let r = compiled(host.call(Request::Compile { rev: 1 }).await.unwrap());
    assert!(r.ok, "{:?}", r.diagnostics);
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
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
