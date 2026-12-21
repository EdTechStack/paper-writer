//! `reindex_project(path)`: derive a project's registry row from its folder.
//! Skeleton for Issue 1 (manifest, chapter progress, word-count estimate,
//! last edit, thumbnail revision). Issues 2–4 add their extractors
//! (typst-syntax word counts, papers, notes, history) here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use tw_core::{
    AppResult,
    project::{EngineKind, Manifest, Project, ProjectSummary},
};

use crate::db::Store;

/// Chapters without a `target_words` are measured against this when computing progress.
pub const DEFAULT_CHAPTER_TARGET_WORDS: u32 = 3000;

/// Folders never indexed or watched.
pub const IGNORED_DIRS: &[&str] = &[".git", ".thesis", "exports", "node_modules"];

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectIndex {
    pub summary: ProjectSummary,
    /// Changes whenever `.thesis/thumb.png` changes (mtime-based); `None` if no thumbnail yet.
    pub thumbnail_rev: Option<String>,
}

/// Read a project folder into a summary (no database access).
pub fn reindex_project(path: &Path) -> AppResult<ProjectIndex> {
    let project = Project::open(path)?;
    let mut summary = project.summary();
    let files = walk(path);

    summary.last_edited = files.iter().filter_map(|(_, m)| *m).max().map(DateTime::<Utc>::from);

    if project.manifest.engine.kind == EngineKind::Typst {
        let mut per_file: HashMap<String, u32> = HashMap::new();
        for (rel, _) in files.iter().filter(|(p, _)| p.extension().is_some_and(|e| e == "typ")) {
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            if rel_s == "template.typ" {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(path.join(rel)) {
                per_file.insert(rel_s, estimate_words(&text));
            }
        }
        summary.word_count = Some(per_file.values().sum());
        let (progress, current) = chapter_progress(&project.manifest, &per_file);
        summary.chapter_progress = progress;
        summary.current_chapter = current;
    }

    let thumb = templates::thumbnail_path(path);
    let thumbnail_rev = std::fs::metadata(&thumb).ok().and_then(|m| {
        let t = m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        Some(format!("{:x}-{:x}", t.as_millis(), m.len()))
    });
    Ok(ProjectIndex { summary, thumbnail_rev })
}

/// Progress per outline chapter (0–1) and the 1-based chapter currently being written.
pub fn chapter_progress(m: &Manifest, words: &HashMap<String, u32>) -> (Vec<f32>, Option<u32>) {
    let progress: Vec<f32> = m
        .outline
        .chapters
        .iter()
        .map(|c| {
            if c.done {
                return 1.0;
            }
            let w = words.get(&c.file).copied().unwrap_or(0) as f32;
            let target = c.target_words.unwrap_or(DEFAULT_CHAPTER_TARGET_WORDS).max(1) as f32;
            ((w / target).min(0.99) * 100.0).round() / 100.0
        })
        .collect();
    let current = m.outline.chapters.iter().position(|c| !c.done).map(|i| i as u32 + 1);
    (progress, current)
}

/// Rough word count of Typst markup: prose words only. Skips comments, code lines
/// (`#import`, `#figure(…)` incl. their multi-line arguments), labels and cite keys.
/// Issue 2 replaces this with a typst-syntax based count.
pub fn estimate_words(text: &str) -> u32 {
    let mut depth: i32 = 0;
    let mut in_block_comment = false;
    let mut words = 0;
    for raw in text.lines() {
        let mut line = raw.trim();
        if in_block_comment {
            match line.find("*/") {
                Some(i) => {
                    in_block_comment = false;
                    line = line[i + 2..].trim();
                }
                None => continue,
            }
        }
        if let Some(i) = line.find("/*") {
            if !line[i..].contains("*/") {
                in_block_comment = true;
            }
            line = line[..i].trim();
        }
        if depth > 0 || line.starts_with('#') {
            depth += line.matches(['(', '[', '{']).count() as i32 - line.matches([')', ']', '}']).count() as i32;
            depth = depth.max(0);
            continue;
        }
        if let Some(i) = line.find("//") {
            line = &line[..i];
        }
        words += line
            .trim_start_matches('=')
            .split_whitespace()
            .filter(|w| !w.starts_with('@') && !w.starts_with('<'))
            .filter(|w| w.chars().any(char::is_alphanumeric))
            .count() as u32;
    }
    words
}

/// Relative paths + mtimes of all project files, skipping ignored dirs and dotfiles.
fn walk(root: &Path) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&rel)) else { continue };
        for e in entries.flatten() {
            let name = e.file_name();
            let name_s = name.to_string_lossy();
            if name_s.starts_with('.') || IGNORED_DIRS.contains(&name_s.as_ref()) {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let child = rel.join(&name);
            if meta.is_dir() {
                stack.push(child);
            } else {
                out.push((child, meta.modified().ok()));
            }
        }
    }
    out
}

impl Store {
    /// Reindex a project folder and upsert it into the registry. Returns the stored summary.
    pub fn reindex_and_upsert(&self, path: &Path) -> AppResult<ProjectSummary> {
        let idx = reindex_project(path)?;
        let id = idx.summary.id;
        self.upsert_project(&idx.summary, idx.thumbnail_rev)?;
        self.require_project(id)
    }

    /// Reindex a project folder and refresh its registry row only if the project is still
    /// registered (background jobs: thumbnails, pulls, backups). Never re-adds a removed project.
    pub fn reindex_if_registered(&self, path: &Path) -> AppResult<bool> {
        let idx = reindex_project(path)?;
        self.refresh_project(&idx.summary, idx.thumbnail_rev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_estimate_skips_markup() {
        let src = r#"#import "../template.typ": *

= Retrieval Strategies <ch:retrieval>

Large language models store knowledge implicitly
in their weights @abernathy2020selecting.

#figure(
  table(
    columns: 3,
    [*Model*], [*Granularity*],
  ),
  caption: [Retrieval granularity by model.],
) <tab:granularity>

// TODO: numbers from @tab:eval-main
/* a block
   comment */
Done.
"#;
        // "Retrieval Strategies" (2) + 6 + "in their weights" (3) + "Done." (1)
        assert_eq!(estimate_words(src), 12);
    }

    #[test]
    fn progress_from_targets() {
        let m = Manifest::parse(
            r#"
schema = 1
id = "01JC8ZK6Q3MZ2T5YH0A1B2C3D4"
title = "T"
kind = "masters-thesis"
created = 2026-10-01T09:12:00Z
[engine]
kind = "typst"
version = "0.15.1"
[template]
id = "x"
version = "1"
[outline]
chapters = [
  { file = "a.typ", title = "A", done = true },
  { file = "b.typ", title = "B", target_words = 100 },
  { file = "c.typ", title = "C" },
]
"#,
        )
        .unwrap();
        let words = HashMap::from([("b.typ".to_string(), 60), ("c.typ".to_string(), 30)]);
        let (p, cur) = chapter_progress(&m, &words);
        assert_eq!(p, vec![1.0, 0.6, 0.01]);
        assert_eq!(cur, Some(2));
    }
}
