//! `cargo xtask snap [--out <dir>] [--app <binary>] [--bundled] (--all | <code>…)` (Issue 8 §1, §7):
//! one PNG per deep link, on macOS, Windows and Linux without a shell.
//!
//! Every screen starts from a fresh demo world. The installed demo components (Typst engine,
//! fonts) move from world to world, so they are unpacked only once. A screen that writes no
//! picture or an empty one, or whose UI throws an error, fails the run by name.
//!
//! `--bundled`: the app has its UI inside, as in a release (`pnpm -C ui build`, then build with
//! `--features tauri/custom-protocol`). Only then do the release's security rules (CSP) apply.

use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::util::{exe_name, target_dir};

const SCREEN_TIMEOUT: Duration = Duration::from_secs(120);
/// A rendered screen has text, icons and anti-aliasing: far more colours than this.
const MIN_COLOURS: usize = 32;

struct Options {
    out: PathBuf,
    app: PathBuf,
    codes: Vec<String>,
    bundled: bool,
}

fn options(root: &Path, args: &[String]) -> Result<Options> {
    let mut out = root.join(".context/screens/snap");
    let mut app = target_dir(root)?.join("debug").join(exe_name("paper-writer"));
    let (mut all, mut bundled, mut codes) = (false, false, Vec::new());
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--all" => all = true,
            "--bundled" => bundled = true,
            "--out" => out = root.join(it.next().context("--out needs a folder")?),
            "--app" => app = root.join(it.next().context("--app needs a file")?),
            flag if flag.starts_with('-') => bail!("snap: unknown option {flag}"),
            code => codes.push(code.to_string()),
        }
    }
    if all {
        let table = std::fs::read_to_string(root.join("scripts/screens/artboards.tsv"))?;
        let pending = std::fs::read_to_string(root.join("scripts/screens/pending.txt")).unwrap_or_default();
        codes = deep_links(&table, &pending);
    }
    if codes.is_empty() {
        bail!("usage: cargo xtask snap [--out <dir>] [--app <binary>] [--bundled] (--all | <code>…)");
    }
    Ok(Options { out, app, codes, bundled })
}

/// Artboards with a deep link: every row of `artboards.tsv` that is not listed as pending.
fn deep_links(table: &str, pending: &str) -> Vec<String> {
    let first = |line: &str| line.split('\t').next().unwrap_or_default().to_string();
    let rows = |text: &str| -> Vec<String> {
        text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(first).collect()
    };
    let pending: HashSet<String> = rows(pending).into_iter().collect();
    rows(table).into_iter().filter(|code| !pending.contains(code)).collect()
}

/// Flags that bring the app to an artboard's state (same table as `scripts/screens.sh`).
fn screen_args(code: &str) -> Vec<&str> {
    let screen = if code == "11F′" { "11F-browser" } else { code };
    let mut args = vec!["--screen", screen];
    match code {
        "03E" => args.extend(["--scenario", "compile-error"]),
        "03E-tex" => args.extend(["--scenario", "compile-error-tex"]),
        "03M" => args.extend(["--scenario", "install-package-tex"]),
        "03M-offline" => args.extend(["--scenario", "offline-package-tex"]),
        _ => {}
    }
    args
}

/// Kills the process when the run ends, also on an error.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait(child: &mut Child, limit: Duration) -> Result<bool> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if child.try_wait()?.is_some() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(false)
}

fn port() -> u16 {
    std::env::var("TW_DEV_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(1420)
}

fn listening(port: u16) -> bool {
    // Vite listens on `localhost`, which is ::1 or 127.0.0.1 depending on the system.
    std::net::TcpStream::connect(("localhost", port)).is_ok()
}

/// Start Vite for this run, or use the server that already answers on the port.
fn vite(root: &Path, logs: &Path) -> Result<Option<Running>> {
    let port = port();
    if listening(port) {
        println!("snap: using the dev server on port {port}");
        return Ok(None);
    }
    let log = std::fs::File::create(logs.join("vite.log"))?;
    let child = Command::new("node")
        .arg("node_modules/vite/bin/vite.js")
        .current_dir(root.join("ui"))
        .env("TW_DEV_PORT", port.to_string())
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .context("start Vite (run `pnpm -C ui install` first)")?;
    let server = Running(child);
    let start = Instant::now();
    while !listening(port) {
        if start.elapsed() > Duration::from_secs(60) {
            bail!("Vite did not start on port {port}; see {}", logs.join("vite.log").display());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(Some(server))
}

/// The picture exists and shows something.
fn check_png(path: &Path) -> Result<()> {
    let file = std::fs::File::open(path).context("no picture")?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().context("not a PNG")?;
    let mut pixels = vec![0; reader.output_buffer_size().context("picture too large")?];
    let frame = reader.next_frame(&mut pixels)?;
    let step = frame.color_type.samples();
    let colours: HashSet<&[u8]> = pixels[..frame.buffer_size()].chunks_exact(step).step_by(7).collect();
    if colours.len() < MIN_COLOURS {
        bail!("blank picture ({} colours)", colours.len());
    }
    Ok(())
}

fn snap(opt: &Options, code: &str, components: &Path, work: &Path) -> Result<()> {
    let demo = work.join("demo");
    let _ = std::fs::remove_dir_all(&demo);
    std::fs::create_dir_all(demo.join("data"))?;
    let installed = demo.join("data/components");
    if components.is_dir() {
        tw_core::fsutil::rename(components, &installed)?;
    }
    let name = code.replace('′', "-browser");
    let picture = opt.out.join("png").join(format!("{name}.png"));
    let _ = std::fs::remove_file(&picture);
    let log_file = opt.out.join("logs").join(format!("{name}.log"));
    let log = std::fs::File::create(&log_file)?;
    let child = Command::new(&opt.app)
        .args(screen_args(code))
        .arg("--snapshot")
        .arg(&picture)
        .env("TW_DEMO_DIR", &demo)
        .env("TW_DEV_PORT", port().to_string())
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()
        .with_context(|| format!("start {}", opt.app.display()))?;
    let mut app = Running(child);
    let ended = wait(&mut app.0, SCREEN_TIMEOUT)?;
    drop(app);
    if installed.join("installed.toml").is_file() {
        // The sidecar may need a moment to let go of its files after the app ends.
        for _ in 0..20 {
            if tw_core::fsutil::rename(&installed, components).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    if !ended {
        bail!("no answer within {} s", SCREEN_TIMEOUT.as_secs());
    }
    check_png(&picture)?;
    let log = std::fs::read_to_string(&log_file).unwrap_or_default();
    match log.lines().find(|line| BAD_LINES.iter().any(|bad| line.contains(bad))) {
        Some(line) => bail!("{line}"),
        None => Ok(()),
    }
}

/// The app still writes a picture in these cases, but not of the finished screen.
const BAD_LINES: [&str; 2] = ["uncaught UI error", "screen never called devScreenReady"];

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let opt = options(root, args)?;
    for dir in ["png", "logs"] {
        std::fs::create_dir_all(opt.out.join(dir))?;
    }
    if !opt.app.is_file() {
        bail!("{} is missing; run `cargo build -p app --bin paper-writer`", opt.app.display());
    }
    let work = std::env::temp_dir().join(format!("tw-snap-{}", std::process::id()));
    std::fs::create_dir_all(&work)?;
    let _server = if opt.bundled { None } else { vite(root, &opt.out.join("logs"))? };
    let mut failed = Vec::new();
    for code in &opt.codes {
        let start = Instant::now();
        let result = snap(&opt, code, &work.join("components"), &work);
        let seconds = start.elapsed().as_secs_f32();
        match result {
            Ok(()) => println!("snap: ok   {code} ({seconds:.1} s)"),
            Err(e) => {
                println!("snap: FAIL {code} ({seconds:.1} s): {e:#}");
                failed.push(code.as_str());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    println!("snap: {}/{} screens in {}", opt.codes.len() - failed.len(), opt.codes.len(), opt.out.display());
    if !failed.is_empty() {
        bail!("screens without a good picture: {}", failed.join(", "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_links_skip_comments_and_pending_boards() {
        let table = "# code\ttitle\n00A\tLaunch\tx\ty\nICON\tIcon\tx\ty\n03E\tError\tx\ty\n";
        assert_eq!(deep_links(table, "# why\nICON\tnot a screen\n"), ["00A", "03E"]);
    }

    #[test]
    fn special_screens_get_their_flags() {
        assert_eq!(screen_args("00B"), ["--screen", "00B"]);
        assert_eq!(screen_args("11F′"), ["--screen", "11F-browser"]);
        assert_eq!(screen_args("03E"), ["--screen", "03E", "--scenario", "compile-error"]);
    }

    #[test]
    fn a_blank_picture_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, pixel: &dyn Fn(u32) -> [u8; 3]| {
            let path = dir.path().join(name);
            let file = std::fs::File::create(&path).unwrap();
            let mut encoder = png::Encoder::new(file, 64, 64);
            encoder.set_color(png::ColorType::Rgb);
            let data: Vec<u8> = (0..64 * 64).flat_map(pixel).collect();
            encoder.write_header().unwrap().write_image_data(&data).unwrap();
            path
        };
        assert!(check_png(&write("blank.png", &|_| [255; 3])).is_err());
        assert!(check_png(&write("screen.png", &|i| [i as u8, (i >> 4) as u8, 7])).is_ok());
        assert!(check_png(&dir.path().join("missing.png")).is_err());
    }
}
