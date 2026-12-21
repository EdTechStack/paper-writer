//! Shadow tree of unsaved buffers in `.thesis/build/src/` (first in `TEXINPUTS`).
//!
//! TeX resolves an `\input{chapters/02}` first against the working directory and
//! then through `TEXINPUTS`; the host runs with the project root as cwd and puts
//! the shadow dir first in `TEXINPUTS`, so an unsaved buffer wins over its file
//! on disk without copying the whole project.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// Reject absolute paths and `..` components: an overlay must stay inside the project.
pub fn safe_relative(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if p.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Replace the shadow tree with `overlays` (path → text). Files that are no
/// longer overlaid are removed so a stale buffer never leaks into a build.
pub fn write_overlays(shadow_dir: &Path, overlays: &BTreeMap<String, String>) -> Result<(), String> {
    if shadow_dir.exists() {
        std::fs::remove_dir_all(shadow_dir).map_err(|e| format!("{}: {e}", shadow_dir.display()))?;
    }
    std::fs::create_dir_all(shadow_dir).map_err(|e| format!("{}: {e}", shadow_dir.display()))?;
    for (path, text) in overlays {
        let rel = safe_relative(path).ok_or_else(|| format!("unsafe overlay path: {path}"))?;
        let out = shadow_dir.join(rel);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

/// `\include{chapters/02}` makes TeX write `chapters/02.aux` below the output
/// directory; those directories must exist before the run (TeX does not create them).
pub fn include_dirs(main_text: &str) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for line in main_text.lines() {
        let line = line.trim_start();
        if line.starts_with('%') {
            continue;
        }
        for cmd in ["\\include{", "\\input{"] {
            let Some(at) = line.find(cmd) else { continue };
            let rest = &line[at + cmd.len()..];
            let Some(end) = rest.find('}') else { continue };
            let arg = rest[..end].trim();
            let Some(rel) = safe_relative(arg) else { continue };
            if let Some(parent) = rel.parent().filter(|p| !p.as_os_str().is_empty())
                && !dirs.contains(&parent.to_path_buf())
            {
                dirs.push(parent.to_path_buf());
            }
        }
    }
    dirs
}

/// Create the include subfolders below `output_dir`.
pub fn prepare_output_dirs(output_dir: &Path, main_text: &str) -> Result<(), String> {
    for dir in include_dirs(main_text) {
        let out = output_dir.join(dir);
        std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_paths_outside_the_project() {
        assert_eq!(safe_relative("chapters/01.tex"), Some(PathBuf::from("chapters/01.tex")));
        assert_eq!(safe_relative("./main.tex"), Some(PathBuf::from("main.tex")));
        assert_eq!(safe_relative("../evil.tex"), None);
        assert_eq!(safe_relative("/etc/passwd"), None);
        assert_eq!(safe_relative("a/../../b"), None);
    }

    #[test]
    fn writes_and_replaces_overlays() {
        let dir = tempfile::tempdir().unwrap();
        let shadow = dir.path().join("src");
        let mut overlays = BTreeMap::new();
        overlays.insert("main.tex".to_string(), "one".to_string());
        overlays.insert("chapters/02.tex".to_string(), "two".to_string());
        write_overlays(&shadow, &overlays).unwrap();
        assert_eq!(std::fs::read_to_string(shadow.join("chapters/02.tex")).unwrap(), "two");
        overlays.remove("chapters/02.tex");
        write_overlays(&shadow, &overlays).unwrap();
        assert!(!shadow.join("chapters/02.tex").exists(), "stale overlay removed");
    }

    #[test]
    fn finds_include_subfolders() {
        let main = "\\documentclass{book}\n\\include{chapters/01-intro}\n% \\include{commented/out}\n\\input{sections/a.tex}\n\\include{plain}\n";
        assert_eq!(include_dirs(main), vec![PathBuf::from("chapters"), PathBuf::from("sections")]);
    }

    #[test]
    fn creates_output_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        prepare_output_dirs(dir.path(), "\\include{chapters/01}").unwrap();
        assert!(dir.path().join("chapters").is_dir());
    }
}
