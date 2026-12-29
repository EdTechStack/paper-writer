//! Files from `templates/` compiled into the binary (see `build.rs`):
//! the complete Plain Report and Blank Typst packages and the Münster
//! metadata + scaffold.

use std::path::Path;

use tw_core::{AppError, AppResult};

use crate::package::TemplateManifest;

mod generated {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

/// Embedded file `<template id>/<path>`.
pub fn get(key: &str) -> Option<&'static [u8]> {
    generated::FILES.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// All embedded files of a template, as `(path relative to the package, bytes)`.
pub fn files(id: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    let prefix = format!("{id}/");
    generated::FILES.iter().filter_map(move |(k, v)| k.strip_prefix(prefix.as_str()).map(|rel| (rel, *v)))
}

pub fn manifest(id: &str) -> AppResult<TemplateManifest> {
    let bytes = get(&format!("{id}/template.toml")).ok_or_else(|| AppError::not_found(format!("template {id}")))?;
    TemplateManifest::parse(std::str::from_utf8(bytes).map_err(|e| AppError::invalid(e.to_string()))?)
}

/// Materialize the built-in templates (Plain Report, Blank Typst + the LaTeX
/// templates) into `<components>/templates/<id>/<version>/` (idempotent;
/// rewrites files whose contents differ). Call at startup so the engine can
/// resolve `@tw/plain-report:<version>` offline and the gallery has real previews.
pub fn ensure_builtin(components_dir: &Path) -> AppResult<()> {
    ensure_template(components_dir, crate::PLAIN_REPORT_ID)?;
    ensure_template(components_dir, crate::TYPST_BLANK_ID)?;
    for id in crate::LATEX_TEMPLATE_IDS {
        ensure_template(components_dir, id)?;
    }
    Ok(())
}

fn ensure_template(components_dir: &Path, id: &str) -> AppResult<()> {
    let m = manifest(id)?;
    let dir = components_dir.join("templates").join(&m.id).join(&m.version);
    for (rel, bytes) in files(id) {
        let target = dir.join(rel);
        if std::fs::read(&target).ok().as_deref() == Some(bytes) {
            continue;
        }
        tw_core::fsutil::write_atomic(&target, bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_report_is_complete_and_installs() {
        let names: Vec<_> = files("plain-report").map(|(k, _)| k).collect();
        for needed in ["typst.toml", "lib.typ", "template.toml", "scaffold/en/chapters/01-introduction.typ"] {
            assert!(names.contains(&needed), "{needed} missing from {names:?}");
        }
        let t = tempfile::tempdir().unwrap();
        ensure_builtin(t.path()).unwrap();
        ensure_builtin(t.path()).unwrap();
        assert!(t.path().join("templates/plain-report/1.0.0/lib.typ").is_file());
        assert!(t.path().join("templates/latex-thesis/1.0.0/scaffold/main.tex").is_file());
        assert!(t.path().join("templates/acl-paper/1.0.0/scaffold/main.tex").is_file());
    }

    #[test]
    fn typst_blank_is_complete_and_installs() {
        let names: Vec<_> = files("typst-blank").map(|(k, _)| k).collect();
        for needed in [
            "template.toml",
            "typst.toml",
            "lib.typ",
            "previews/default.png",
            "scaffold/en/start.typ",
            "scaffold/de/start.typ",
            "scaffold/refs.bib",
        ] {
            assert!(names.contains(&needed), "{needed} missing from {names:?}");
        }
        let m = manifest("typst-blank").unwrap();
        assert_eq!((m.name.as_str(), m.version.as_str(), m.top_heading_level), ("Blank Typst", "1.0.0", Some(2)));
        assert!(m.builtin && !m.unofficial && m.front_matter.is_empty() && m.scaffold.chapters.len() == 1);
        let t = tempfile::tempdir().unwrap();
        ensure_builtin(t.path()).unwrap();
        assert!(t.path().join("templates/typst-blank/1.0.0/lib.typ").is_file());
        assert!(t.path().join("templates/typst-blank/1.0.0/previews/default.png").is_file());
        assert!(t.path().join("templates/typst-blank/1.0.0/scaffold/en/start.typ").is_file());
    }

    #[test]
    fn munster_logo_is_not_embedded() {
        assert!(files("uni-ms-thesis").all(|(k, _)| !k.to_lowercase().contains("logo")));
    }
}
