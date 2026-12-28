//! Fast preview: dump the preamble into a format file (Issue 6b §4).
//!
//! Draft passes compile with `-fmt=<file>` so the class and packages in the
//! preamble do not run again on every pause. The format is keyed by a hash of
//! the text before `\begin{document}` **and** the compiler (a pdfLaTeX format
//! cannot drive XeLaTeX). Full passes always run normally.
//!
//! `mylatexformat` stops the dump at `\endofdump`, `\csname endofdump\endcsname`
//! or the first `\begin{document}` line and skips that part again when the format
//! is used, so the main file stays byte-identical to what the editor shows.

use std::path::Path;

use sha2::{Digest, Sha256};
use tw_core::project::LatexCompiler;

/// Fast preview is supported for pdfLaTeX and XeLaTeX only; LuaLaTeX keeps
/// normal runs (owner decision, 2026-12-06).
pub fn supports(compiler: LatexCompiler) -> bool {
    matches!(compiler, LatexCompiler::Pdflatex | LatexCompiler::Xelatex)
}

/// Byte offset of the first `\begin{document}` outside a commented-out line.
/// `None` when the file has none (broken project).
pub fn begin_document(text: &str) -> Option<usize> {
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if !line.trim_start().starts_with('%')
            && let Some(at) = line.find("\\begin{document}")
        {
            return Some(offset + at);
        }
        offset += line.len();
    }
    None
}

/// The text before `\begin{document}` of the main file, ignoring commented-out
/// lines. `None` when the file has no `\begin{document}` (broken project).
pub fn preamble(text: &str) -> Option<&str> {
    text.get(..begin_document(text)?)
}

/// `\input{…}` / `\include{…}` targets in `text`, in document order. Plain paths
/// only; a macro argument cannot be hashed and is left to the build itself.
pub fn inputs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with('%') {
            continue;
        }
        for cmd in ["\\input{", "\\include{"] {
            let Some(at) = line.find(cmd) else { continue };
            let rest = &line[at + cmd.len()..];
            let Some(end) = rest.find('}') else { continue };
            let arg = rest[..end].trim();
            if !arg.is_empty() && !arg.contains(['\\', '{', '}', '#']) && !out.iter().any(|p| p == arg) {
                out.push(arg.to_string());
            }
        }
    }
    out
}

/// Cache key: compiler + preamble text. A compiler switch never reuses a format
/// dumped by another engine.
pub fn hash(compiler: LatexCompiler, preamble: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(compiler.program().as_bytes());
    hasher.update(b"\0");
    hasher.update(preamble.as_bytes());
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Format written by the dump, below the build directory.
/// The project's own `.cls`/`.sty` files (project-relative, sorted), skipping hidden
/// folders (`.thesis`, `.git`). Their edits must dump the format again.
pub fn local_class_files(root: &Path) -> Vec<std::path::PathBuf> {
    fn walk(root: &Path, dir: &Path, depth: u32, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || out.len() >= 200 {
                continue;
            }
            if path.is_dir() {
                if depth < 4 {
                    walk(root, &path, depth + 1, out);
                }
            } else if path.extension().is_some_and(|e| e == "cls" || e == "sty")
                && let Ok(rel) = path.strip_prefix(root)
            {
                out.push(rel.to_path_buf());
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, 0, &mut out);
    out.sort();
    out
}

/// TeX could not load the `-fmt` file (built by another TeX, or damaged).
pub fn is_format_error(log: &str) -> bool {
    log.contains("Fatal format file error") || log.contains("I can't find the format file")
}

pub fn format_path(output_dir: &Path, hash: &str) -> std::path::PathBuf {
    output_dir.join("fmt").join(format!("{hash}.fmt"))
}

/// Marker for a preamble that failed to dump; remembered per hash so a broken
/// preamble never retries on every keystroke.
pub fn failed_path(output_dir: &Path, hash: &str) -> std::path::PathBuf {
    output_dir.join("fmt").join(format!("{hash}.failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preamble_stops_at_begin_document() {
        let text = "\\documentclass{article}\n\\usepackage{x}\n\\begin{document}\nBody\n";
        assert_eq!(preamble(text).unwrap(), "\\documentclass{article}\n\\usepackage{x}\n");
    }

    #[test]
    fn commented_begin_document_is_ignored() {
        let text = "% \\begin{document}\n\\documentclass{article}\n\\begin{document}\nx\n";
        assert!(preamble(text).unwrap().contains("\\documentclass"));
    }

    #[test]
    fn body_edits_keep_the_hash_preamble_edits_change_it() {
        let a = "\\documentclass{article}\n\\begin{document}\nOne\n\\end{document}\n";
        let b = "\\documentclass{article}\n\\begin{document}\nTwo\n\\end{document}\n";
        let c = "\\documentclass{book}\n\\begin{document}\nOne\n\\end{document}\n";
        assert_eq!(
            hash(LatexCompiler::Pdflatex, preamble(a).unwrap()),
            hash(LatexCompiler::Pdflatex, preamble(b).unwrap())
        );
        assert_ne!(
            hash(LatexCompiler::Pdflatex, preamble(a).unwrap()),
            hash(LatexCompiler::Pdflatex, preamble(c).unwrap())
        );
    }

    #[test]
    fn preamble_inputs_are_collected_once() {
        let text = "\\input{settings.tex}\n% \\input{commented}\n\\include{preamble}\n\\input{settings.tex}\n";
        assert_eq!(inputs(text), ["settings.tex", "preamble"]);
    }

    #[test]
    fn compilers_get_separate_formats() {
        let pre = "\\documentclass{article}\n";
        assert_ne!(hash(LatexCompiler::Pdflatex, pre), hash(LatexCompiler::Xelatex, pre));
    }

    #[test]
    fn lua_latex_is_not_fast_previewed() {
        assert!(!supports(LatexCompiler::Lualatex));
        assert!(supports(LatexCompiler::Pdflatex));
        assert!(supports(LatexCompiler::Xelatex));
    }
}
