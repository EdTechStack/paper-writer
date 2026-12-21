//! Warm incremental compile of the demo Master's thesis after a one-character
//! edit in chapter 3 (Issue 2 §1.2: p50 ≤ 40 ms).
//!
//! The demo project uses the Münster template (`@tw/uni-ms-thesis`), the
//! thesis fonts and `@preview/outrageous`, i.e. installed components. Point the
//! bench at a components dir that has them, e.g. the one the dev app installs
//! for the demo world:
//!
//! ```sh
//! scripts/dev.sh --demo            # once: installs components into $TW_DEMO_DIR/data/components
//! TW_COMPONENTS_DIR=$TW_DEMO_DIR/data/components cargo bench -p typst-engine
//! ```
//!
//! Without `TW_COMPONENTS_DIR`, `$TW_DEMO_DIR/data/components` is tried; if
//! neither exists the bench prints a hint and exits.
//!
//! Cases:
//! - `demo`: the demo project as seeded.
//! - `demo-x3`: every chapter body repeated 3× (≈ the 42-page thesis of the
//!   acceptance criteria).
//! - `…+render`: compile plus SVG of the pages whose hash changed (what the
//!   preview needs before it can swap images).
//! - `…/page-text`: `PageText` (Issue 2b §B1) of every page once (cold:
//!   extraction) and of one page repeatedly (warm: cache hit + sources).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use criterion::{Criterion, criterion_group, criterion_main};
use engine_protocol::{CompileResult, OpenProject, PackageNamespace, RenderFormat, Request, Response, TextEdit};
use typst_engine::{Engine, no_events};

const CHAPTER: &str = "chapters/03-retrieval.typ";

fn components_dir() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("TW_COMPONENTS_DIR").map(PathBuf::from),
        std::env::var_os("TW_DEMO_DIR").map(|d| PathBuf::from(d).join("data/components")),
    ];
    candidates.into_iter().flatten().find(|d| d.join("templates/uni-ms-thesis").is_dir())
}

fn demo_project() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/demo/projects/masters-thesis")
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

/// Repeat each chapter's body (everything after the first heading line).
fn scale_chapters(root: &Path, times: usize) {
    for entry in std::fs::read_dir(root.join("chapters")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let (head, body) = text.split_once('\n').unwrap_or((&text, ""));
        // Labels must stay unique: only the first copy keeps them.
        let unlabeled: String = body
            .lines()
            .map(|l| match l.find(" <") {
                Some(i) if l.trim_end().ends_with('>') => &l[..i],
                _ => l,
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut out = format!("{head}\n{body}");
        for _ in 1..times {
            out.push_str("\n\n");
            out.push_str(&unlabeled);
        }
        std::fs::write(&path, out).unwrap();
    }
}

struct Setup {
    _dir: tempfile::TempDir,
    engine: Engine,
    /// Byte offset of the edit site in chapter 3.
    at: u32,
    toggle: bool,
    pages: Vec<engine_protocol::PageMeta>,
}

impl Setup {
    fn new(components: &Path, scale: usize) -> Self {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&demo_project(), dir.path());
        if scale > 1 {
            scale_chapters(dir.path(), scale);
        }
        let mut engine = Engine::new(no_events());
        let open = OpenProject {
            root: dir.path().to_path_buf(),
            main: "main.typ".into(),
            font_dirs: vec![components.join("fonts")],
            package_cache: Some(components.join("packages")),
            allow_package_downloads: false,
            package_namespaces: vec![PackageNamespace { namespace: "tw".into(), dir: components.join("templates") }],
            inputs: [("tw-mode".to_string(), "final".to_string())].into(),
            ..Default::default()
        };
        assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
        let text = std::fs::read_to_string(dir.path().join(CHAPTER)).unwrap();
        // Open the chapter as an editor buffer.
        engine.handle(Request::SetFile { path: CHAPTER.into(), content: Some(text.clone()) });
        // Somewhere in the middle of the first paragraph after the heading.
        let at = text.find("\n\n").map_or(text.len() / 2, |i| i + 12) as u32;
        let mut setup = Self { _dir: dir, engine, at, toggle: false, pages: Vec::new() };
        let cold = setup.compile();
        assert!(cold.ok, "demo project must compile: {:?}", cold.diagnostics);
        eprintln!("[{scale}x] {} pages, cold compile {} ms", cold.page_count, cold.duration_ms);
        setup.pages = cold.pages;
        // The edit must be visible (otherwise we'd measure a no-op).
        let edited = setup.edit_compile();
        assert_ne!(edited.pages, setup.pages, "the benchmark edit changes a page");
        assert_eq!(setup.edit_compile().pages, setup.pages, "undoing it restores the pages");
        setup
    }

    fn compile(&mut self) -> CompileResult {
        match self.engine.handle(Request::Compile { rev: 0 }).0 {
            Response::Compiled(c) => c,
            other => panic!("{other:?}"),
        }
    }

    /// One keystroke: insert a character, next time delete it again.
    fn keystroke(&mut self) {
        let edit = if self.toggle {
            TextEdit { start: self.at, end: self.at + 1, text: String::new() }
        } else {
            TextEdit { start: self.at, end: self.at, text: "x".into() }
        };
        self.toggle = !self.toggle;
        let r = self.engine.handle(Request::Update { path: CHAPTER.into(), edits: vec![edit] }).0;
        assert_eq!(r, Response::Ok);
    }

    fn edit_compile(&mut self) -> CompileResult {
        self.keystroke();
        let c = self.compile();
        assert!(c.ok);
        c
    }

    fn edit_compile_render(&mut self) {
        let c = self.edit_compile();
        let changed: Vec<u32> = (0..c.pages.len())
            .filter(|&i| self.pages.get(i).is_none_or(|p| p.hash != c.pages[i].hash))
            .map(|i| i as u32)
            .collect();
        if !changed.is_empty() {
            let r = self
                .engine
                .handle(Request::RenderPages { pages: changed, format: RenderFormat::Svg { fallback_scale: 2.0 } });
            assert!(matches!(r.0, Response::Rendered(_)));
        }
        self.pages = c.pages;
    }
}

impl Setup {
    fn page_text(&mut self, name: &str) {
        let count = self.pages.len() as u32;
        let mut cold = Vec::new();
        for page in 0..count {
            let t = Instant::now();
            let r = self.engine.handle(Request::PageText { page }).0;
            cold.push(t.elapsed());
            assert!(matches!(r, Response::PageText(_)), "{r:?}");
        }
        cold.sort();
        eprintln!(
            "{name}/page-text cold ({count} pages): p50 {:.1?}  max {:.1?}",
            cold[cold.len() / 2],
            cold[cold.len() - 1]
        );
        let page = count / 2;
        percentiles(&format!("{name}/page-text warm (page {page})"), || {
            let r = self.engine.handle(Request::PageText { page }).0;
            assert!(matches!(r, Response::PageText(_)));
        });
    }
}

fn percentiles(name: &str, mut f: impl FnMut()) {
    for _ in 0..10 {
        f();
    }
    let mut samples: Vec<Duration> = (0..200)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .collect();
    samples.sort();
    let p = |q: f64| samples[((samples.len() as f64 - 1.0) * q).round() as usize];
    eprintln!("{name}: p50 {:.1?}  p95 {:.1?}  max {:.1?}", p(0.5), p(0.95), p(1.0));
}

fn bench(c: &mut Criterion) {
    let Some(components) = components_dir() else {
        eprintln!(
            "typst-engine bench: no components with the Münster template found. Set TW_COMPONENTS_DIR \
             (e.g. $TW_DEMO_DIR/data/components after `scripts/dev.sh --demo`)."
        );
        return;
    };
    for scale in [1, 3] {
        let name = if scale == 1 { "demo".to_string() } else { format!("demo-x{scale}") };
        let mut setup = Setup::new(&components, scale);
        percentiles(&format!("{name}/edit+compile"), || {
            setup.edit_compile();
        });
        percentiles(&format!("{name}/edit+compile+render"), || setup.edit_compile_render());
        setup.page_text(&name);
        c.bench_function(&format!("{name}/edit+compile"), |b| {
            b.iter(|| setup.edit_compile());
        });
    }

    // Full compile (cold first compile, overview §9): open the project from disk
    // and compile every page in a fresh engine. Caches (font index, comemo) are
    // per engine, exactly like a launch.
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&demo_project(), dir.path());
    let open = OpenProject {
        root: dir.path().to_path_buf(),
        main: "main.typ".into(),
        font_dirs: vec![components.join("fonts")],
        package_cache: Some(components.join("packages")),
        allow_package_downloads: false,
        package_namespaces: vec![PackageNamespace { namespace: "tw".into(), dir: components.join("templates") }],
        inputs: [("tw-mode".to_string(), "final".to_string())].into(),
        ..Default::default()
    };
    c.bench_function("demo/full-compile (fresh engine, memo cleared)", |b| {
        let mut bump = 0u32;
        b.iter_batched(
            || {
                // New content + empty global memo caches: a real first compile.
                bump += 1;
                comemo::evict(0);
                let path = dir.path().join("chapters/06-conclusion.typ");
                let mut text = std::fs::read_to_string(&path).unwrap();
                text.push_str(&format!("\n// bench {bump}\n"));
                std::fs::write(&path, text).unwrap();
                (Engine::new(no_events()), open.clone())
            },
            |(mut engine, open)| {
                assert_eq!(engine.handle(Request::Open(open)).0, Response::Ok);
                match engine.handle(Request::Compile { rev: 0 }).0 {
                    Response::Compiled(c) => assert!(c.ok),
                    other => panic!("{other:?}"),
                }
            },
            criterion::BatchSize::PerIteration,
        );
    });
}

criterion_group! {
    name = benches;
    config = Criterion::default().sample_size(50).measurement_time(Duration::from_secs(5));
    targets = bench
}
criterion_main!(benches);
