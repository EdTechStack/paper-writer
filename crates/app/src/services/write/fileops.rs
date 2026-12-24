//! Folder pane file operations that touch open buffers and the outline (Issue 2b
//! §B4): move/rename and Move to Trash of files **and folders**.
//!
//! Open editors follow a move through the same event the outline's chapter
//! rename uses: `doc://external { path: <old>, kind: "deleted", snapshot: <buffer
//! at the new path> }` (a `deleted` event *with* a snapshot means "moved to
//! `snapshot.path`"; without one, the file is gone). `outline://changed` follows
//! when chapters or `main.typ` changed, `fs://changed` comes from the caller.

use std::path::Path;

use tw_core::{AppError, AppResult};

use super::WriteSession;
use super::engine::EngineMsg;
use super::store::check_rel_path;
use crate::commands::write::DocSnapshot;
use crate::events::{DocExternal, DocExternalKind, WriteEvent};

/// `path` is `root` itself or inside it (`chapters` ⊇ `chapters/01.typ`).
pub(crate) fn is_under(path: &str, root: &str) -> bool {
    path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// `chapters/01.typ` moved with `chapters` → `kapitel` = `kapitel/01.typ`.
fn remap(path: &str, from: &str, to: &str) -> String {
    format!("{to}{}", &path[from.len()..])
}

impl WriteSession {
    /// Rename/move `from` (file or folder) to `to`. Open buffers move with it
    /// (engine overlay included), chapters keep `thesis.toml [outline]` and the
    /// `#include`s in `main.typ` in sync, a moved entry file updates `[engine] main`.
    pub async fn move_path(&self, from: &str, to: &str) -> AppResult<()> {
        check_rel_path(from)?;
        check_rel_path(to)?;
        if from == to {
            return Ok(());
        }
        let (src, dst) = (self.abs(from), self.abs(to));
        if std::fs::symlink_metadata(&src).is_err() {
            return Err(AppError::not_found("File not found").with_detail(from.to_string()));
        }
        // Case-only renames on a case-insensitive volume: `dst` "exists" (it is `src`).
        let case_only = from.to_lowercase() == to.to_lowercase();
        if !case_only && std::fs::symlink_metadata(&dst).is_ok() {
            return Err(AppError::conflict("An item with this name already exists").with_detail(to.to_string()));
        }
        if is_under(to, from) {
            return Err(AppError::invalid("A folder can't be moved into itself"));
        }

        // 1. Write dirty buffers first: the moved files carry the latest text.
        let open: Vec<String> = self.store.lock().await.docs.keys().filter(|p| is_under(p, from)).cloned().collect();
        for p in &open {
            self.save(Some(p)).await?;
        }

        // 2. Disk + buffers together (store lock held, so no edit lands in between).
        let mut moved: Vec<(String, DocSnapshot)> = Vec::new();
        {
            let mut store = self.store.lock().await;
            if let Some(dir) = dst.parent() {
                std::fs::create_dir_all(dir)?;
            }
            tw_core::fsutil::rename(&src, &dst)?;
            let seq = self.current_seq();
            let paths: Vec<String> = store.docs.keys().filter(|p| is_under(p, from)).cloned().collect();
            for old in paths {
                let Some(doc) = store.docs.remove(&old) else { continue };
                let new = remap(&old, from, to);
                super::journal::remove(self.root(), &old);
                self.send(EngineMsg::SetFile { path: old.clone(), content: None, seq, compile: false });
                self.send(EngineMsg::SetFile { path: new.clone(), content: Some(doc.text()), seq, compile: false });
                moved.push((old, doc.snapshot(&new)));
                store.docs.insert(new, doc);
            }
        }

        // 3. Outline + entry file.
        let manifest = self.manifest()?;
        let chapters: Vec<(String, String)> = manifest
            .outline
            .chapters
            .iter()
            .filter(|c| is_under(&c.file, from))
            .map(|c| (c.file.clone(), remap(&c.file, from, to)))
            .collect();
        let main_moved = is_under(&manifest.engine.main, from);
        let main = if main_moved { remap(&manifest.engine.main, from, to) } else { manifest.engine.main.clone() };
        if !chapters.is_empty() || main_moved {
            self.edit_manifest(|m| {
                for c in &mut m.outline.chapters {
                    if let Some((_, new)) = chapters.iter().find(|(old, _)| *old == c.file) {
                        c.file = new.clone();
                    }
                }
                m.engine.main = main.clone();
                Ok(())
            })?;
        }
        if !chapters.is_empty() {
            let lang = doc_tools::Lang::of_path(&main).unwrap_or(doc_tools::Lang::Typst);
            self.edit_main(&main, |text| {
                let mut edits: Vec<doc_tools::Edit> = chapters
                    .iter()
                    .flat_map(|(old, new)| {
                        doc_tools::rename_include(
                            lang,
                            text,
                            super::include_path(lang, old),
                            super::include_path(lang, new),
                        )
                    })
                    .collect();
                edits.sort_by_key(|e| e.range.start);
                edits
            })
            .await?;
        }

        // 4. Editors follow; the outline and preview refresh.
        for (old, snapshot) in moved {
            self.notifier.write_event(WriteEvent::DocExternal(DocExternal {
                project_id: self.project_id.to_string(),
                path: old,
                kind: DocExternalKind::Deleted,
                snapshot: Some(snapshot),
            }));
        }
        if !chapters.is_empty() || main_moved || touches_doc(&dst) {
            self.outline_changed();
        }
        self.send(EngineMsg::Compile { seq: self.current_seq() });
        Ok(())
    }

    /// Move `path` (file or folder) to the Trash. Open buffers under it are
    /// written first (the Trash gets the latest text) and closed; chapters leave
    /// the outline and `main.typ`.
    pub async fn trash_path(&self, path: &str) -> AppResult<()> {
        check_rel_path(path)?;
        let abs = self.abs(path);
        if std::fs::symlink_metadata(&abs).is_err() {
            return Err(AppError::not_found("File not found").with_detail(path.to_string()));
        }
        let open: Vec<String> = self.store.lock().await.docs.keys().filter(|p| is_under(p, path)).cloned().collect();
        for p in &open {
            self.save(Some(p)).await?;
        }
        let doc = touches_doc(&abs);
        move_to_trash(&abs)?;

        let mut gone = Vec::new();
        {
            let mut store = self.store.lock().await;
            let paths: Vec<String> = store.docs.keys().filter(|p| is_under(p, path)).cloned().collect();
            for p in paths {
                if let Some(doc) = store.docs.remove(&p)
                    && let Some(j) = doc.journal
                {
                    j.remove();
                }
                super::journal::remove(self.root(), &p);
                self.send(EngineMsg::SetFile {
                    path: p.clone(),
                    content: None,
                    seq: self.current_seq(),
                    compile: false,
                });
                gone.push(p);
            }
        }

        let manifest = self.manifest()?;
        let chapters: Vec<String> =
            manifest.outline.chapters.iter().filter(|c| is_under(&c.file, path)).map(|c| c.file.clone()).collect();
        if !chapters.is_empty() {
            self.edit_manifest(|m| {
                m.outline.chapters.retain(|c| !chapters.contains(&c.file));
                Ok(())
            })?;
            if !is_under(&manifest.engine.main, path) {
                let lang = doc_tools::Lang::of_path(&manifest.engine.main).unwrap_or(doc_tools::Lang::Typst);
                self.edit_main(&manifest.engine.main, |text| {
                    let mut edits: Vec<doc_tools::Edit> = chapters
                        .iter()
                        .flat_map(|c| doc_tools::remove_include(lang, text, super::include_path(lang, c)))
                        .collect();
                    edits.sort_by_key(|e| e.range.start);
                    edits
                })
                .await?;
            }
        }

        for p in gone {
            self.notifier.write_event(WriteEvent::DocExternal(DocExternal {
                project_id: self.project_id.to_string(),
                path: p,
                kind: DocExternalKind::Deleted,
                snapshot: None,
            }));
        }
        if !chapters.is_empty() || doc {
            self.outline_changed();
        }
        self.send(EngineMsg::Compile { seq: self.current_seq() });
        Ok(())
    }
}

/// A Typst/LaTeX document, or a folder (may contain some): the outline should refresh.
fn touches_doc(abs: &Path) -> bool {
    if abs.is_dir() {
        return true;
    }
    abs.to_str().is_some_and(doc_tools::Lang::is_prose_path)
}

/// Move to the macOS Trash through `NSFileManager`, not Finder's AppleScript:
/// that variant needs an Automation permission the app does not have, so every
/// delete failed with "Not authorized to send Apple events to Finder". Unit
/// tests delete instead, so they never fill the developer's Trash.
pub(crate) fn move_to_trash(abs: &Path) -> AppResult<()> {
    if cfg!(test) {
        let r = if abs.is_dir() { std::fs::remove_dir_all(abs) } else { std::fs::remove_file(abs) };
        return r.map_err(Into::into);
    }
    #[cfg(target_os = "macos")]
    let result = {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut ctx = trash::TrashContext::new();
        ctx.set_delete_method(DeleteMethod::NsFileManager);
        ctx.delete(abs)
    };
    #[cfg(not(target_os = "macos"))]
    let result = trash::delete(abs);
    result.map_err(|e| {
        AppError::new(tw_core::ErrorKind::Io, format!("Could not move the item to the {}", tw_core::words::TRASH))
            .with_detail(e.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_and_remap() {
        assert!(is_under("chapters/01.typ", "chapters"));
        assert!(is_under("chapters", "chapters"));
        assert!(!is_under("chapters-old/01.typ", "chapters"));
        assert_eq!(remap("chapters/01.typ", "chapters", "kapitel"), "kapitel/01.typ");
        assert_eq!(remap("a.typ", "a.typ", "b/a.typ"), "b/a.typ");
    }
}
