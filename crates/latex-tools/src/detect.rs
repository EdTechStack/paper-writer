//! Detect what an existing LaTeX folder needs to become a project (Issue 6b §1).
//!
//! Pure file scanning: main file, compiler, bibliography tool, chapters, title and
//! `.bib` files. The app maps the result to `thesis.toml`; nothing is written here.

use std::path::{Component, Path, PathBuf};

use crate::syntax::{args_from, command_name, trim_arg};
use crate::token::{TokenKind, tokenize};

/// Stop scanning after this many `.tex`/`.bib` files (safety cap).
pub const MAX_FILES: usize = 2_000;
/// Stop reading after this many bytes (safety cap).
pub const MAX_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compiler {
    Pdflatex,
    Xelatex,
    Lualatex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilerReason {
    MagicComment,
    Fontspec,
    Default,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BibTool {
    Biber,
    Bibtex,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Thesis,
    Paper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// Project-relative path (`chapters/01-intro.tex`).
    pub file: String,
    pub title: String,
}

/// Everything the Set up sheet shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// `\title{}` (plain text) else the folder name.
    pub title: String,
    pub kind: Kind,
    /// Project-relative files with `\documentclass` + `\begin{document}`.
    pub main_candidates: Vec<String>,
    /// `% !TEX root`, else `main.tex`/`thesis.tex`, else the first candidate.
    pub main: Option<String>,
    pub compiler: Compiler,
    pub compiler_reason: CompilerReason,
    pub bibliography: BibTool,
    /// Chapter files in the main file's include order.
    pub chapters: Vec<Chapter>,
    /// Project-relative `.bib` files.
    pub bib_files: Vec<String>,
    /// Entry count across `bib_files`.
    pub bib_entries: u32,
}

struct Source {
    rel: String,
    text: String,
}

struct Scan {
    tex: Vec<Source>,
    bib_files: Vec<String>,
    bib_entries: u32,
}

/// Scan `root` and return `None` when it is not a LaTeX folder with a main file.
pub fn detect(root: &Path) -> Option<Detection> {
    let scan = scan(root);
    let candidates: Vec<String> =
        crate::main_file_candidates(&scan.tex.iter().map(|s| (s.rel.as_str(), s.text.as_str())).collect::<Vec<_>>())
            .into_iter()
            .map(str::to_string)
            .collect();

    let by_rel = |rel: &str| scan.tex.iter().find(|s| s.rel == rel);
    let root_target = magic_root(root, &scan);
    let main = match &root_target {
        Some(target) => Some(target.clone()),
        None => pick_main(&candidates),
    }?;
    let source = by_rel(&main)?;
    let preamble = preamble(&source.text);

    let (compiler, compiler_reason) = compiler(&source.text, preamble);
    let bibliography = bibliography(&source.text);
    let kind = kind(&source.text);
    let title = title(&source.text).unwrap_or_else(|| humanize(folder_name(root)));
    let chapters = chapters_of(&scan, &main);
    let bib_entries = scan.bib_entries;

    let mut main_candidates = candidates;
    if !main_candidates.iter().any(|c| c == &main) {
        main_candidates.insert(0, main.clone());
    }

    Some(Detection {
        title,
        kind,
        main_candidates,
        main: Some(main),
        compiler,
        compiler_reason,
        bibliography,
        chapters,
        bib_files: scan.bib_files,
        bib_entries,
    })
}

/// Chapter files of `main` in include order, with the first heading as title.
pub fn chapters(root: &Path, main: &str) -> Vec<Chapter> {
    let scan = scan(root);
    chapters_of(&scan, main)
}

fn chapters_of(scan: &Scan, main: &str) -> Vec<Chapter> {
    let Some(source) = scan.tex.iter().find(|s| s.rel == main) else { return Vec::new() };
    let mut out = Vec::new();
    for include in crate::includes(&source.text) {
        let Some(file) = resolve(main, &include.path) else { continue };
        if out.iter().any(|c: &Chapter| c.file == file) {
            continue;
        }
        let title = scan
            .tex
            .iter()
            .find(|s| s.rel == file)
            .and_then(|s| crate::headings(&s.text).into_iter().find(|h| !h.text.trim().is_empty()))
            .map(|h| h.text)
            .unwrap_or_else(|| humanize(stem(&file)));
        out.push(Chapter { file, title });
    }
    out
}

/// `% !TEX root` in any file, resolved relative to that file.
fn magic_root(root: &Path, scan: &Scan) -> Option<String> {
    for source in &scan.tex {
        let Some(target) = crate::magic_comments(&source.text).root else { continue };
        let target = target.trim();
        if target.is_empty() {
            continue;
        }
        let rel = if Path::new(target).is_absolute() {
            Path::new(target).strip_prefix(root).ok().and_then(|p| clean(p, false))
        } else {
            resolve(&source.rel, target)
        };
        if let Some(rel) = rel
            && scan.tex.iter().any(|s| s.rel == rel)
        {
            return Some(rel);
        }
    }
    None
}

fn pick_main(candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|c| c.rsplit('/').next().is_some_and(|n| n == "main.tex" || n == "thesis.tex"))
        .or_else(|| candidates.first())
        .cloned()
}

fn compiler(text: &str, preamble: &str) -> (Compiler, CompilerReason) {
    if let Some(program) = crate::magic_comments(text).program.and_then(|p| compiler_named(&p)) {
        return (program, CompilerReason::MagicComment);
    }
    let packages = crate::packages(preamble);
    if packages.iter().any(|p| p == "fontspec" || p == "unicode-math") {
        return (Compiler::Lualatex, CompilerReason::Fontspec);
    }
    (Compiler::Pdflatex, CompilerReason::Default)
}

fn compiler_named(value: &str) -> Option<Compiler> {
    let first = value.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    match first.as_str() {
        "pdflatex" => Some(Compiler::Pdflatex),
        "xelatex" => Some(Compiler::Xelatex),
        "lualatex" => Some(Compiler::Lualatex),
        _ => None,
    }
}

fn bibliography(text: &str) -> BibTool {
    let packages = crate::packages(text);
    if packages.iter().any(|p| p == "biblatex") {
        let backend = package_option(text, "biblatex")
            .into_iter()
            .flat_map(|options| options.split(',').map(str::to_string).collect::<Vec<_>>())
            .find_map(|item| {
                let (key, value) = item.split_once('=')?;
                (key.trim().eq_ignore_ascii_case("backend")).then(|| value.trim().to_ascii_lowercase())
            });
        return match backend {
            Some(value) if value.starts_with("bibtex") => BibTool::Bibtex,
            _ => BibTool::Biber,
        };
    }
    if has_command(text, "bibliography") {
        return BibTool::Bibtex;
    }
    BibTool::None
}

fn kind(text: &str) -> Kind {
    match class_name(text).as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("report" | "scrreprt" | "scrbook" | "memoir" | "book" | "thesis" | "dissertation") => Kind::Thesis,
        _ => Kind::Paper,
    }
}

fn class_name(text: &str) -> Option<String> {
    let tokens = tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord || command_name(text, &tokens, i) != "documentclass" {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 1);
        let arg = args.iter().find(|a| !a.optional)?;
        return Some(trim_arg(text, arg).to_string());
    }
    None
}

fn title(text: &str) -> Option<String> {
    let tokens = tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord || command_name(text, &tokens, i) != "title" {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 1);
        let arg = args.iter().find(|a| !a.optional)?;
        let plain = crate::plain_text(trim_arg(text, arg));
        let title = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        return (!title.is_empty()).then_some(title);
    }
    None
}

/// Optional argument text of `\usepackage[OPTIONS]{package}`.
fn package_option(text: &str, package: &str) -> Option<String> {
    let tokens = tokenize(text);
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::ControlWord {
            continue;
        }
        if !matches!(command_name(text, &tokens, i), "usepackage" | "RequirePackage") {
            continue;
        }
        let args = args_from(&tokens, text, i + 1, 1);
        let Some(required) = args.iter().find(|a| !a.optional) else { continue };
        if trim_arg(text, required).split(',').any(|p| p.trim() == package) {
            return args.iter().find(|a| a.optional).map(|a| trim_arg(text, a).to_string());
        }
    }
    None
}

fn has_command(text: &str, name: &str) -> bool {
    let tokens = tokenize(text);
    tokens.iter().enumerate().any(|(i, t)| t.kind == TokenKind::ControlWord && command_name(text, &tokens, i) == name)
}

fn preamble(text: &str) -> &str {
    text.find("\\begin{document}").map_or(text, |at| &text[..at])
}

fn folder_name(root: &Path) -> &str {
    root.file_name().and_then(|n| n.to_str()).unwrap_or("Imported LaTeX project")
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".tex").unwrap_or(name)
}

/// `01-related_work` → `Related work`.
fn humanize(s: &str) -> String {
    let words: Vec<&str> = s
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .skip_while(|w| w.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let joined = words.join(" ");
    let mut c = joined.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s.to_string(),
    }
}

/// Resolve an include target relative to `base` and normalise it to `/`.
fn resolve(base: &str, target: &str) -> Option<String> {
    let base_dir = Path::new(base).parent().unwrap_or(Path::new(""));
    let target = Path::new(target);
    if target.is_absolute() {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    for part in base_dir.components().chain(target.components()) {
        match part {
            Component::Normal(s) => out.push(s.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let mut rel = out.join("/");
    if !rel.ends_with(".tex") {
        rel.push_str(".tex");
    }
    Some(rel)
}

/// Lexically clean a relative path, optionally adding `.tex`.
fn clean(path: &Path, add_tex: bool) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(s) => out.push(s.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop()?;
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let mut rel = out.join("/");
    if add_tex && !rel.ends_with(".tex") {
        rel.push_str(".tex");
    }
    Some(rel)
}

fn scan(root: &Path) -> Scan {
    let mut scan = Scan { tex: Vec::new(), bib_files: Vec::new(), bib_entries: 0 };
    let mut files = 0usize;
    let mut bytes = 0u64;
    walk(root, &mut |path| {
        if files >= MAX_FILES || bytes >= MAX_BYTES {
            return;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if !ext.eq_ignore_ascii_case("tex") && !ext.eq_ignore_ascii_case("bib") {
            return;
        }
        let Ok(meta) = std::fs::metadata(path) else { return };
        if bytes.saturating_add(meta.len()) > MAX_BYTES {
            return;
        }
        let Ok(raw) = std::fs::read(path) else { return };
        files += 1;
        bytes += raw.len() as u64;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let Some(rel) = relative(root, path) else { return };
        if ext.eq_ignore_ascii_case("tex") {
            scan.tex.push(Source { rel, text });
        } else {
            scan.bib_entries += count_bib_entries(&text);
            scan.bib_files.push(rel);
        }
    });
    scan.bib_files.sort();
    scan.tex.sort_by(|a, b| a.rel.cmp(&b.rel));
    scan
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    clean(rel, false)
}

fn walk(dir: &Path, f: &mut impl FnMut(&Path)) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            walk(&path, f);
        } else if meta.is_file() {
            f(&path);
        }
    }
}

/// Count `@type{key, …}` entries; `@string`/`@comment`/`@preamble` are not papers.
fn count_bib_entries(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut count = 0u32;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'@' => {
                let mut j = i + 1;
                while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                    j += 1;
                }
                let kind = text[i + 1..j].to_ascii_lowercase();
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && matches!(bytes[j], b'{' | b'(') {
                    if !matches!(kind.as_str(), "string" | "comment" | "preamble") {
                        count += 1;
                    }
                    let open = bytes[j];
                    let close = if open == b'{' { b'}' } else { b')' };
                    let mut depth = 0usize;
                    while j < bytes.len() {
                        if bytes[j] == open {
                            depth += 1;
                        } else if bytes[j] == close {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                j += 1;
                                break;
                            }
                        }
                        j += 1;
                    }
                    i = j;
                } else {
                    i = j.max(i + 1);
                }
            }
            _ => i += 1,
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn magic_root_wins_over_other_candidates() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "main.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        write(
            root,
            "chapters/01.tex",
            "% !TEX root = ../main.tex\n\\documentclass{article}\n\\begin{document}\n\\end{document}\n",
        );
        write(root, "notes.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        let d = detect(root).unwrap();
        assert_eq!(d.main.as_deref(), Some("main.tex"));
        assert_eq!(d.main_candidates, ["chapters/01.tex", "main.tex", "notes.tex"]);
    }

    #[test]
    fn single_candidate_and_other_mains() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, "thesis.tex", "\\documentclass{scrreprt}\n\\begin{document}\n\\end{document}\n");
        let d = detect(root).unwrap();
        assert_eq!(d.main.as_deref(), Some("thesis.tex"));
        assert_eq!(d.kind, Kind::Thesis);

        write(root, "other.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        let d = detect(root).unwrap();
        assert_eq!(d.main.as_deref(), Some("thesis.tex"), "main.tex/thesis.tex stays the default");
        assert_eq!(d.main_candidates.len(), 2);
    }

    #[test]
    fn compiler_magic_fontspec_and_default() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(
            root,
            "main.tex",
            "% !TEX program = xelatex\n\\documentclass{article}\n\\begin{document}\n\\end{document}\n",
        );
        assert_eq!(detect(root).unwrap().compiler, Compiler::Xelatex);
        assert_eq!(detect(root).unwrap().compiler_reason, CompilerReason::MagicComment);

        write(
            root,
            "main.tex",
            "\\documentclass{article}\n\\usepackage{fontspec}\n\\begin{document}\n\\end{document}\n",
        );
        let d = detect(root).unwrap();
        assert_eq!(d.compiler, Compiler::Lualatex);
        assert_eq!(d.compiler_reason, CompilerReason::Fontspec);

        write(root, "main.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        let d = detect(root).unwrap();
        assert_eq!(d.compiler, Compiler::Pdflatex);
        assert_eq!(d.compiler_reason, CompilerReason::Default);
    }

    #[test]
    fn bibliography_biblatex_options_and_bibliography() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(
            root,
            "main.tex",
            "\\documentclass{article}\n\\usepackage[backend=bibtex,style=numeric]{biblatex}\n\
             \\begin{document}\n\\end{document}\n",
        );
        assert_eq!(detect(root).unwrap().bibliography, BibTool::Bibtex);

        write(
            root,
            "main.tex",
            "\\documentclass{article}\n\\usepackage[style=authoryear]{biblatex}\n\\begin{document}\n\\end{document}\n",
        );
        assert_eq!(detect(root).unwrap().bibliography, BibTool::Biber);

        write(root, "main.tex", "\\documentclass{article}\n\\begin{document}\n\\bibliography{refs}\n\\end{document}\n");
        assert_eq!(detect(root).unwrap().bibliography, BibTool::Bibtex);

        write(root, "main.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        assert_eq!(detect(root).unwrap().bibliography, BibTool::None);
    }

    #[test]
    fn chapters_follow_include_order_and_title_strips_macros() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(
            root,
            "main.tex",
            "\\documentclass{scrreprt}\n\\title{Reproducible \\emph{Experiments} with M\\\"uller}\n\
             \\begin{document}\n\\include{chapters/02-method}\n\\input{chapters/01-intro}\n\\end{document}\n",
        );
        write(root, "chapters/01-intro.tex", "\\chapter{Introduction}\n");
        write(root, "chapters/02-method.tex", "\\chapter{Method}\n");
        write(root, "refs.bib", "@article{a, title={A}} @book{b, title={B}}\n");
        let d = detect(root).unwrap();
        assert_eq!(d.title, "Reproducible Experiments with Müller");
        assert_eq!(
            d.chapters.iter().map(|c| c.file.as_str()).collect::<Vec<_>>(),
            ["chapters/02-method.tex", "chapters/01-intro.tex"]
        );
        assert_eq!(d.chapters[0].title, "Method");
        assert_eq!(d.bib_files, ["refs.bib"]);
        assert_eq!(d.bib_entries, 2);
    }

    #[test]
    fn no_main_file_is_none_and_caps_skip_hidden_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, ".thesis/build/main.tex", "\\documentclass{article}\n\\begin{document}\n\\end{document}\n");
        write(root, "notes.txt", "hello");
        assert!(detect(root).is_none());
    }
}
