//! Rendered diff for LaTeX (Issue 6b §3): run `latexdiff` between two project
//! trees, compile the marked document with the project's compiler and report the
//! changed places from markers injected around `\DIFadd`/`\DIFdel`.
//!
//! Whole-document `latexdiff --flatten` is tried first. If it cannot parse the
//! project, every changed included file is diffed alone; a file that cannot be
//! marked is copied unchanged and reported in [`Marked::unmarked`]. When even
//! `latexdiff` fails on a file whose only changes sit in verbatim-like markup,
//! the same note is shown (its changes are not visible in the PDF).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use engine_host::PageMeta;
use engine_host::protocol::DocumentInfo;
use tw_core::process::{self, ProcessTree};
use tw_core::project::LatexSpec;

use crate::build::{self, Mode, Runner};
use crate::dist::Distribution;

/// TeX points per scaled point (65536 · 72.27 / 72).
const SP: f64 = 65781.76;
/// Folders copied into the scratch compile tree.
const COPY_SKIP: [&str; 6] = [".git", ".thesis", "exports", "library", "notes", "node_modules"];
/// Marker label prefix written by the injected preamble.
const MARKER_PREFIX: &str = "tw-diff-";
/// Marker property that carries the printed page number.
const MARKER_PAGE_PROP: &str = "twpage";

#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    #[error("latexdiff is not installed in this TeX distribution")]
    MissingLatexdiff,
    #[error("latexdiff failed: {0}")]
    Latexdiff(String),
    #[error("the marked document does not compile: {0}")]
    Compile(String),
    #[error("the marked document was not written")]
    NoOutput,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// One marked change in the compiled PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Insert,
    Delete,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub kind: ChangeKind,
    pub page: u32,
    pub x_pt: f64,
    pub y_pt: f64,
}

#[derive(Debug, Clone)]
pub struct Marked {
    pub pdf: PathBuf,
    pub pages: Vec<PageMeta>,
    pub changes: Vec<Change>,
    /// "Appendix A" for parts whose changes could not be marked.
    pub unmarked: Vec<String>,
    /// Outline/headings of the marked PDF (for location labels).
    pub info: DocumentInfo,
}

/// Everything one rendered LaTeX diff needs. The caller materializes the two
/// trees (project folder / git checkout); this module copies, diffs and compiles.
pub struct DiffRequest {
    pub dist: Distribution,
    pub spec: LatexSpec,
    pub base_root: PathBuf,
    pub target_root: PathBuf,
    pub main: String,
    /// Project-relative changed text files (the caller's comparison).
    pub changed: Vec<String>,
    /// Scratch root under `.thesis/diff/<base>-<target>/`.
    pub scratch: PathBuf,
    pub font_dirs: Vec<PathBuf>,
    pub timeout: Duration,
    /// Inject `\DocumentMetadata{pdfstandard=a-2b}` (PDF/A export).
    pub pdfa: bool,
    /// `tw-mode` value for the export templates (`diff`, `review`, `final`).
    pub mode: Option<String>,
}

/// Build the marked PDF and its changes.
pub async fn build(req: DiffRequest) -> Result<Marked, DiffError> {
    let latexdiff = req.dist.tool("latexdiff");
    if !latexdiff.is_file() {
        return Err(DiffError::MissingLatexdiff);
    }
    prepare_scratch(&req.target_root, &req.scratch)?;
    let main = req.main.clone();
    let base_main = req.base_root.join(&main);
    let target_main = req.scratch.join(&main);

    let mut unmarked = Vec::new();
    let whole = run_latexdiff(&req, &latexdiff, &base_main, &target_main, true).await;
    let whole = match whole {
        Some(text) if text.contains("\\begin{document}") => Some(text),
        _ => None,
    };

    if let Some(marked) = whole {
        std::fs::write(&target_main, marked)?;
        // Real text changes in verbatim/listings are reported as unmarked even when
        // the whole document could be diffed (latexdiff only writes `%DIF <` comments).
        for path in changed_tex(&req.changed, &main) {
            let base = req.base_root.join(&path);
            let target = req.scratch.join(&path);
            // Added or deleted files: the flattened diff marks them whole.
            if !base.is_file() || !target.is_file() {
                continue;
            }
            if let Some(text) = run_latexdiff(&req, &latexdiff, &base, &target, false).await {
                if !has_marker(&text) {
                    unmarked.push(part_label(&target, &path));
                }
            } else {
                unmarked.push(part_label(&target, &path));
            }
        }
    } else {
        // Per-file fallback: diff each changed included file alone; files that
        // still cannot be marked stay as the target text and get a note.
        // A file added since `base` is diffed against an empty file (marked as inserted).
        let empty = req.scratch.join(".tw-empty.tex");
        std::fs::write(&empty, "")?;
        for path in changed_tex(&req.changed, &main) {
            let base = req.base_root.join(&path);
            let base = if base.is_file() { base } else { empty.clone() };
            let target = req.scratch.join(&path);
            let label = part_label(&target, &path);
            match run_latexdiff(&req, &latexdiff, &base, &target, false).await {
                Some(text) if has_marker(&text) => {
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::write(&target, text)?;
                }
                Some(_) | None => {
                    if target.is_file() && !has_marker(&std::fs::read_to_string(&target).unwrap_or_default()) {
                        unmarked.push(label);
                    }
                }
            }
        }
    }

    inject_markers(&req.scratch, &main, req.pdfa, req.mode.as_deref())?;
    unmarked.sort();
    unmarked.dedup();

    let running = Arc::new(StdMutex::new(None));
    let cancelled = Arc::new(AtomicBool::new(false));
    let runner = Runner::new(
        req.dist.clone(),
        req.scratch.clone(),
        main.clone(),
        req.spec,
        running,
        cancelled,
        req.timeout,
        req.font_dirs.clone(),
    );
    let outcome = runner.run(Mode::Full).await.map_err(|e| DiffError::Compile(format!("{e:?}")))?;
    let Some(pdf) = outcome.pdf else {
        let reason = outcome
            .parsed
            .diagnostics
            .first()
            .map(|d| d.message.clone())
            .unwrap_or_else(|| "TeX produced no PDF".into());
        return Err(DiffError::Compile(reason));
    };
    let pages = build::page_meta(&pdf);
    let aux = std::fs::read_to_string(pdf.with_extension("aux")).unwrap_or_default();
    let changes = parse_markers(&aux, &pages);
    let info = match crate::view::document_info(Some(&pdf)) {
        engine_host::Response::DocumentInfo(info) => info,
        _ => DocumentInfo::default(),
    };
    Ok(Marked { pdf, pages, changes, unmarked, info })
}

/// Changed files that are `.tex` (main excluded; the whole document owns it).
fn changed_tex(changed: &[String], main: &str) -> Vec<String> {
    changed
        .iter()
        .filter(|p| p.ends_with(".tex") && p.as_str() != main)
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Copy the target tree (sources, figures, `.bib`, styles) into `scratch`, fresh.
fn prepare_scratch(target_root: &Path, scratch: &Path) -> std::io::Result<()> {
    if scratch.exists() {
        std::fs::remove_dir_all(scratch)?;
    }
    copy_tree(target_root, scratch)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if COPY_SKIP.contains(&name.as_str()) || name == ".DS_Store" {
            continue;
        }
        let src = entry.path();
        let dst = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&src, &dst)?;
        } else if entry.file_type()?.is_file() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

/// Run latexdiff once (with the `--math-markup=0` retry). `None` = both failed.
async fn run_latexdiff(
    req: &DiffRequest,
    latexdiff: &Path,
    base: &Path,
    target: &Path,
    flatten: bool,
) -> Option<String> {
    for math in [false, true] {
        if let Some(out) = run_latexdiff_once(req, latexdiff, base, target, flatten, math).await {
            return Some(out);
        }
    }
    None
}

async fn run_latexdiff_once(
    req: &DiffRequest,
    latexdiff: &Path,
    base: &Path,
    target: &Path,
    flatten: bool,
    math_zero: bool,
) -> Option<String> {
    // latexdiff is a Perl script. macOS ships Perl; on Windows the distribution's
    // `latexdiff.exe` starts its own.
    let mut cmd = if cfg!(windows) {
        tokio::process::Command::new(latexdiff)
    } else {
        let mut perl = tokio::process::Command::new("/usr/bin/perl");
        perl.arg(latexdiff);
        perl
    };
    cmd.arg("--type=UNDERLINE").arg("--graphics-markup=none");
    if flatten {
        cmd.arg("--flatten");
    }
    if math_zero {
        cmd.arg("--math-markup=0");
    }
    cmd.arg(base).arg(target);
    cmd.current_dir(&req.target_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    process::clean_env(cmd.as_std_mut(), &[]);
    process::isolate(cmd.as_std_mut());
    cmd.env("PATH", process::search_path(&req.dist.bin_dir));
    let child = crate::spawn_command(cmd).ok()?;
    let tree = ProcessTree::adopt(child.id().unwrap_or(0));
    let waited = tokio::time::timeout(req.timeout, child.wait_with_output()).await;
    let out = waited.inspect_err(|_| tree.kill()).ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if cfg!(windows) {
        // Perl writes `\r\n` there; the marker code below works on plain lines.
        text = text.replace("\r\n", "\n");
    }
    (!text.trim().is_empty()).then(|| unmark_listings(&text))
}

/// latexdiff marks changed verbatim/listings lines through `listings` (`DIFverbatim`,
/// `alsolanguage=DIFcode`, `%DIF <`/`%DIF >` lines) in its own colours, without any
/// `\DIFadd` we can position or colour. Such a part is reported as unmarked, so show the
/// new listing plainly: drop the old lines, unprefix the new ones, restore the environment.
fn unmark_listings(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut lines = text.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let Some((name, opts)) = difcode_begin(line) else {
            out.push_str(line);
            continue;
        };
        let plain = name.strip_prefix("DIF").filter(|n| n.starts_with("verbatim")).unwrap_or(name);
        let opts: Vec<&str> = opts.split(',').filter(|o| !o.contains("DIFcode") && !o.trim().is_empty()).collect();
        out.push_str(&format!("\\begin{{{plain}}}"));
        if !opts.is_empty() {
            out.push_str(&format!("[{}]", opts.join(",")));
        }
        out.push('\n');
        let end = format!("\\end{{{name}}}");
        for body in lines.by_ref() {
            if let Some(rest) = body.trim_start().strip_prefix(&end) {
                out.push_str(&format!("\\end{{{plain}}}{rest}"));
                break;
            }
            if body.starts_with("%DIF < ") || body.trim_end() == "%DIF <" {
                continue;
            }
            out.push_str(body.strip_prefix("%DIF > ").unwrap_or(body));
        }
    }
    out
}

/// `\begin{name}[…DIFcode…]` on a line of its own → (name, options).
fn difcode_begin(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim().strip_prefix("\\begin{")?;
    let (name, rest) = rest.split_once('}')?;
    let opts = rest.strip_prefix('[')?.strip_suffix(']')?;
    opts.contains("DIFcode").then_some((name, opts))
}

/// "Appendix A" or the first heading's text, else the file stem.
fn part_label(path: &Path, relative: &str) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    if let Some(heading) = latex_tools::headings(&text).into_iter().next() {
        let plain = latex_tools::plain_text(&heading.text);
        let words: Vec<&str> = plain.split_whitespace().collect();
        if words.first().is_some_and(|w| w.eq_ignore_ascii_case("appendix")) {
            let second = words.get(1).map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric())).unwrap_or("");
            return format!("{}{}", words[0], if second.is_empty() { String::new() } else { format!(" {second}") });
        }
        if !plain.trim().is_empty() {
            return plain.trim().chars().take(32).collect();
        }
    }
    Path::new(relative).file_stem().and_then(|s| s.to_str()).unwrap_or(relative).to_string()
}

/// `true` when latexdiff actually marked text (not only `%DIF` comments).
fn has_marker(text: &str) -> bool {
    text.contains("\\DIFadd{")
        || text.contains("\\DIFdel{")
        || text.contains("\\DIFaddbegin")
        || text.contains("\\DIFdelbegin")
}

/// Insert the marker/PDF-A/tw-mode preamble before `\begin{document}`.
fn inject_markers(root: &Path, main: &str, pdfa: bool, mode: Option<&str>) -> Result<(), DiffError> {
    let files = project_files(root, main);
    let snippet = marker_preamble(mode);
    let mut injected = false;
    for path in &files {
        let full = root.join(path);
        let Ok(text) = std::fs::read_to_string(&full) else { continue };
        if text.contains("\\begin{document}") {
            let text = text.replacen("\\begin{document}", &format!("{snippet}\n\\begin{{document}}"), 1);
            std::fs::write(&full, text)?;
            injected = true;
            break;
        }
    }
    if !injected {
        return Err(DiffError::NoOutput);
    }
    if pdfa {
        inject_pdfa(&files, root)?;
    }
    Ok(())
}

fn inject_pdfa(files: &[String], root: &Path) -> Result<(), DiffError> {
    for path in files {
        let full = root.join(path);
        let Ok(text) = std::fs::read_to_string(&full) else { continue };
        if text.contains("\\DocumentMetadata") || !text.contains("\\documentclass") {
            continue;
        }
        let setup = crate::export::pdfa_setup(&text);
        let text = text.replacen("\\documentclass", &format!("{setup}\\documentclass"), 1);
        std::fs::write(&full, text)?;
        return Ok(());
    }
    Err(DiffError::NoOutput)
}

fn marker_preamble(mode: Option<&str>) -> String {
    let mode = mode.map(|m| format!("\\def\\twmode{{{m}}}\n")).unwrap_or_default();
    format!(
        r#"{mode}\usepackage{{zref-savepos}}
% Per-file fallback has no latexdiff preamble; keep the same underline marks.
\usepackage[normalem]{{ulem}}
\usepackage{{color}}
\providecommand{{\DIFaddtex}}[1]{{{{\protect\color{{blue}}\uwave{{#1}}}}}}
\providecommand{{\DIFdeltex}}[1]{{{{\protect\color{{red}}\sout{{#1}}}}}}
\providecommand{{\DIFadd}}[1]{{\DIFaddtex{{#1}}}}
\providecommand{{\DIFdel}}[1]{{\DIFdeltex{{#1}}}}
\providecommand{{\DIFaddbegin}}{{}}
\providecommand{{\DIFaddend}}{{}}
\providecommand{{\DIFdelbegin}}{{}}
\providecommand{{\DIFdelend}}{{}}
\providecommand{{\DIFmodbegin}}{{}}
\providecommand{{\DIFmodend}}{{}}
\providecommand{{\DIFaddFL}}[1]{{\DIFadd{{#1}}}}
\providecommand{{\DIFdelFL}}[1]{{\DIFdel{{#1}}}}
\providecommand{{\DIFaddbeginFL}}{{}}
\providecommand{{\DIFaddendFL}}{{}}
\providecommand{{\DIFdelbeginFL}}{{}}
\providecommand{{\DIFdelendFL}}{{}}
% The app's mark colours (same as the Typst diff, `tw-diff.typ`): inserted green +
% underline, deleted red + strike. Overrides latexdiff's blue wave / red strike.
\definecolor{{twdiffins}}{{rgb}}{{0.141,0.541,0.239}}
\definecolor{{twdiffdel}}{{rgb}}{{1,0.231,0.188}}
\renewcommand{{\DIFaddtex}}[1]{{{{\protect\color{{twdiffins}}\uline{{#1}}}}}}
\renewcommand{{\DIFdeltex}}[1]{{{{\protect\color{{twdiffdel}}\sout{{#1}}}}}}
\newcounter{{twdiffchange}}
\makeatletter
\zref@newprop*{{{MARKER_PAGE_PROP}}}{{\thepage}}
\let\tw@DIFadd\DIFadd
\let\tw@DIFdel\DIFdel
% Robust: marks also sit in section titles (moving arguments written to .aux/.toc);
% only typesetting in the body records a position (not the TOC/PDF bookmarks).
\newif\iftw@diffmarks \tw@diffmarkstrue
\AddToHook{{cmd/@starttoc/before}}{{\tw@diffmarksfalse}}
\AddToHook{{cmd/@starttoc/after}}{{\tw@diffmarkstrue}}
\DeclareRobustCommand{{\twdiffmark}}[1]{{\iftw@diffmarks\stepcounter{{twdiffchange}}\zref@savepos\zref@labelbyprops{{{MARKER_PREFIX}#1-\arabic{{twdiffchange}}}}{{posx,posy,{MARKER_PAGE_PROP}}}\fi}}
\renewcommand{{\DIFadd}}[1]{{\twdiffmark{{add}}\tw@DIFadd{{#1}}}}
\renewcommand{{\DIFdel}}[1]{{\twdiffmark{{del}}\tw@DIFdel{{#1}}}}
\makeatother"#
    )
}

/// Main file first, then every recursively included `.tex` file, no duplicates.
fn project_files(root: &Path, main: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut queue = vec![main.to_string()];
    while let Some(path) = queue.pop() {
        let path = if Path::new(&path).extension().is_some() { path } else { format!("{path}.tex") };
        if out.contains(&path) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else { continue };
        out.push(path.clone());
        for include in latex_tools::includes(&text) {
            let mut inc = include.path;
            if Path::new(&inc).extension().is_none() {
                inc.push_str(".tex");
            }
            queue.push(inc);
        }
    }
    out
}

/// Read `\zref@newlabel{tw-diff-<kind>-<n>}{…}` entries into document order.
fn parse_markers(aux: &str, pages: &[PageMeta]) -> Vec<Change> {
    let mut out: Vec<Change> = Vec::new();
    for line in aux.lines() {
        let Some(at) = line.find(&format!("\\zref@newlabel{{{MARKER_PREFIX}")) else { continue };
        let rest = &line[at + "\\zref@newlabel{".len()..];
        let Some(end) = rest.find('}') else { continue };
        let name = &rest[..end];
        let Some(kind) = name.strip_prefix(MARKER_PREFIX).and_then(|n| {
            if n.starts_with("add-") {
                Some(ChangeKind::Insert)
            } else if n.starts_with("del-") {
                Some(ChangeKind::Delete)
            } else {
                None
            }
        }) else {
            continue;
        };
        let payload = &rest[end + 1..];
        let page =
            group_prop(payload, MARKER_PAGE_PROP).and_then(|v| v.parse::<u32>().ok()).map(|p| p.saturating_sub(1));
        let x_sp = group_prop(payload, "posx").and_then(|v| v.parse::<f64>().ok());
        let y_sp = group_prop(payload, "posy").and_then(|v| v.parse::<f64>().ok());
        let Some(page) = page.filter(|p| (*p as usize) < pages.len()) else { continue };
        let height = pages[page as usize].height_pt;
        let x_pt = x_sp.map(|v| (v / SP).max(0.0)).unwrap_or(0.0);
        let y_pt = y_sp.map(|v| (height - v / SP).clamp(0.0, height)).unwrap_or(0.0);
        out.push(Change { kind, page, x_pt, y_pt });
    }
    out.sort_by(|a, b| {
        (a.page, a.y_pt, a.x_pt).partial_cmp(&(b.page, b.y_pt, b.x_pt)).unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

fn group_prop<'a>(payload: &'a str, name: &str) -> Option<&'a str> {
    let start = payload.find(&format!("\\{name}{{"))? + name.len() + 2;
    let end = payload[start..].find('}')? + start;
    Some(&payload[start..end])
}

/// A whole-document build of one tree (re-export from a version).
pub async fn build_full(
    dist: Distribution,
    spec: LatexSpec,
    root: PathBuf,
    main: String,
    font_dirs: Vec<PathBuf>,
    timeout: Duration,
) -> Result<(PathBuf, Vec<PageMeta>), DiffError> {
    let running = Arc::new(StdMutex::new(None));
    let cancelled = Arc::new(AtomicBool::new(false));
    let runner = Runner::new(dist, root, main, spec, running, cancelled, timeout, font_dirs);
    let outcome = runner.run(Mode::Full).await.map_err(|e| DiffError::Compile(format!("{e:?}")))?;
    let Some(pdf) = outcome.pdf else {
        let reason = outcome
            .parsed
            .diagnostics
            .first()
            .map(|d| d.message.clone())
            .unwrap_or_else(|| "TeX produced no PDF".into());
        return Err(DiffError::Compile(reason));
    };
    let pages = build::page_meta(&pdf);
    Ok((pdf, pages))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_marks_are_unwrapped_to_the_new_text() {
        let marked = "Text \\DIFadd{new}.\n\\begin{DIFverbatim}[alsolanguage=DIFcode]\nkeep\n%DIF <     old line\n%DIF >     new line\n\\end{DIFverbatim}\n\\begin{lstlisting}[language=Python,alsolanguage=DIFcode]\n%DIF < a\n%DIF > b\n\\end{lstlisting}\n%DIF < a comment stays\n";
        assert_eq!(
            unmark_listings(marked),
            "Text \\DIFadd{new}.\n\\begin{verbatim}\nkeep\n    new line\n\\end{verbatim}\n\\begin{lstlisting}[language=Python]\nb\n\\end{lstlisting}\n%DIF < a comment stays\n"
        );
    }

    #[test]
    fn marker_preamble_mentions_all_commands() {
        let p = marker_preamble(Some("review"));
        assert!(p.contains("\\def\\twmode{review}"));
        assert!(p.contains("\\renewcommand{\\DIFadd}"));
        assert!(p.contains("tw-diff-"));
    }

    #[test]
    fn parses_markers_in_order() {
        let aux = "\\zref@newlabel{tw-diff-add-1}{\\posx{10}\\posy{20}\\twpage{2}}\n\
                   \\zref@newlabel{tw-diff-del-2}{\\posx{30}\\posy{40}\\twpage{1}}\n";
        let pages = vec![
            PageMeta { hash: 0, width_pt: 100.0, height_pt: 100.0 },
            PageMeta { hash: 0, width_pt: 100.0, height_pt: 100.0 },
        ];
        let changes = parse_markers(aux, &pages);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].page, 0, "page 1 sorts before page 2");
        assert_eq!(changes[0].kind, ChangeKind::Delete);
        assert_eq!(changes[1].page, 1);
    }

    #[test]
    fn appendix_label_uses_two_words() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.tex");
        std::fs::write(&path, "\\section{Appendix A: Listings}\nText.\n").unwrap();
        assert_eq!(part_label(&path, "chapters/a.tex"), "Appendix A");
    }

    #[test]
    fn marker_detection_ignores_verbatim_comments() {
        assert!(!has_marker("%DIF < old code\n%DIF > new code\n"));
        assert!(has_marker("A \\DIFadd{new} word."));
    }
}
