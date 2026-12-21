//! LaTeX fast-preview budgets (Issue 6b §4 / overview §9).
//!
//!   TW_TEX_ROOT=<TinyTeX> cargo bench -p latex-host --bench preview
//!
//! Copies `fixtures/latex/bench-thesis` (42 pages, pdfLaTeX + biblatex/biber)
//! into a temp dir and measures:
//! - cold full build (empty `.thesis/build/`, full pass sequence),
//! - first preamble format dump (one-time cost),
//! - pause → preview over 20 body edits (draft passes, format reused),
//! - pages whose content hash changed per edit,
//! - TeX processes alive after the last build (idle).
//!
//! Without `TW_TEX_ROOT` (or with no pdfLaTeX) it prints a reason and exits 0 so
//! CI without TeX stays green.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use engine_host::{OpenProject, Request};
use latex_host::dist::{DistKind, Distribution};
use latex_host::{LatexConfig, LatexHost};
use tw_core::project::{BibTool, LatexCompiler, LatexSpec};

const EDITS: usize = 20;

fn main() {
    use_dev_pdfium();
    let Some(dist) = distribution() else {
        eprintln!("skipping preview bench: TW_TEX_ROOT is not set or has no pdflatex");
        return;
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    runtime.block_on(run(dist));
}

fn distribution() -> Option<Distribution> {
    let root = std::env::var_os("TW_TEX_ROOT").map(PathBuf::from)?;
    let bin = root.join("bin");
    let bin_dir = if bin.join("universal-darwin").is_dir() {
        bin.join("universal-darwin")
    } else {
        std::fs::read_dir(&bin).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.is_dir())?
    };
    let dist = Distribution { kind: DistKind::Env, bin_dir, label: "TeX Live bench".into() };
    dist.tool("pdflatex").is_file().then_some(dist)
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/latex/bench-thesis")
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn use_dev_pdfium() {
    if std::env::var_os("TW_PDFIUM_LIB").is_some() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for candidate in [
        base.join("vendor/lib/libpdfium.dylib"),
        base.join("vendor/pdfium/lib/libpdfium.dylib"),
        base.join("vendor/lib/libpdfium.so"),
        base.join("vendor/pdfium/lib/libpdfium.so"),
    ] {
        if candidate.is_file() {
            // SAFETY: called once in `main`, before any thread reads the environment.
            unsafe { std::env::set_var("TW_PDFIUM_LIB", &candidate) };
            return;
        }
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    let index = ((sorted.len() - 1) as f64 * p).ceil() as usize;
    sorted[index.min(sorted.len() - 1)]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

async fn run(dist: Distribution) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    copy_tree(&fixture(), &root);

    let mut config = LatexConfig::new(Some(dist), spec(), tmp.path().join("components"));
    // Every compile after `SetFile` is a draft (the typing path).
    config.full_build_after = Duration::from_secs(3600);
    let host = Arc::new(LatexHost::new(config));
    host.start().await.unwrap();
    host.request(Request::Open(OpenProject { root: root.clone(), main: "main.tex".into(), ..Default::default() }))
        .await
        .unwrap();

    // Cold full build: no `.thesis/build/` yet, full pass sequence + biber.
    let started = Instant::now();
    let cold = host.compile(0).await.unwrap().expect("cold build result");
    let cold_time = started.elapsed();
    assert!(cold.ok, "cold build failed: {:?}", cold.diagnostics);
    assert_eq!(cold.page_count, 42, "fixture must be 42 pages, got {}", cold.page_count);

    // First draft dumps the preamble format (one-time cost, not in the p50/p95).
    let chapter = std::fs::read_to_string(root.join("chapters/05-evaluation.tex")).unwrap();
    let dump_started = Instant::now();
    set(&host, &chapter, 0).await;
    let warmed = host.compile(1).await.unwrap().expect("warm-up draft");
    let dump_time = dump_started.elapsed();
    assert!(warmed.ok, "warm-up draft failed: {:?}", warmed.diagnostics);

    let mut previous = warmed.pages.clone();
    let mut times: Vec<Duration> = Vec::with_capacity(EDITS);
    let mut changed_pages: Vec<usize> = Vec::with_capacity(EDITS);
    for i in 1..=EDITS {
        set(&host, &chapter, i).await;
        let started = Instant::now();
        let result = host.compile(2 + i as u64).await.unwrap().expect("draft result");
        times.push(started.elapsed());
        assert!(result.ok, "draft {i} failed: {:?}", result.diagnostics);
        let changed = result.pages.iter().zip(previous.iter()).filter(|(a, b)| a.hash != b.hash).count()
            + result.pages.len().abs_diff(previous.len());
        changed_pages.push(changed);
        previous = result.pages.clone();
    }

    let mut sorted = times.clone();
    sorted.sort();
    changed_pages.sort_unstable();
    let idle = idle_processes(&root);
    let pid = host.pid().await;

    println!("\nLaTeX fast preview — fixtures/latex/bench-thesis ({} pages, pdfLaTeX + biblatex)\n", cold.page_count);
    println!("| metric | value |");
    println!("|---|---|");
    println!("| cold full build | {:.0} ms |", ms(cold_time));
    println!("| first preamble format dump + draft | {:.0} ms |", ms(dump_time));
    println!("| pause → preview p50 ({} edits) | {:.0} ms |", EDITS, ms(percentile(&sorted, 0.50)));
    println!("| pause → preview p95 ({} edits) | {:.0} ms |", EDITS, ms(percentile(&sorted, 0.95)));
    println!("| pause → preview min / max | {:.0} / {:.0} ms |", ms(sorted[0]), ms(*sorted.last().unwrap()));
    println!(
        "| changed pages per edit (median / max) | {} / {} |",
        changed_pages[changed_pages.len() / 2],
        changed_pages.last().unwrap()
    );
    println!("| TeX processes alive when idle (pgrep) | {} |", idle);
    println!("| host pid while idle | {:?} |", pid);
    println!(
        "\nraw draft times (ms): {}",
        times.iter().map(|d| format!("{:.0}", ms(*d))).collect::<Vec<_>>().join(", ")
    );
    println!("raw changed pages: {changed_pages:?}");

    if idle != 0 || pid.is_some() {
        eprintln!("idle check failed: a TeX process is still alive");
        std::process::exit(1);
    }
}

fn spec() -> LatexSpec {
    LatexSpec { compiler: LatexCompiler::Pdflatex, bibliography: BibTool::Biber, shell_escape: false }
}

async fn set(host: &LatexHost, chapter: &str, edit: usize) {
    let text = format!("{chapter}\nBenchmark edit number {edit} adds one sentence to this chapter.\n");
    host.request(Request::SetFile { path: "chapters/05-evaluation.tex".into(), content: Some(text) }).await.unwrap();
}

/// TeX processes whose command line points into this project's temp dir.
fn idle_processes(root: &Path) -> usize {
    let out = std::process::Command::new("pgrep").arg("-f").arg(root.display().to_string()).output();
    match out {
        Ok(out) => out.stdout.split(|b| *b == b'\n').filter(|line| !line.is_empty()).count(),
        Err(_) => 0,
    }
}
