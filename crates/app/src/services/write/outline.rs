//! Sidebar OUTLINE (03A): chapters from `thesis.toml [outline]`, titles and
//! level-2 sections from `doc_tools` (no engine), word counts of the live
//! buffers, and chapter operations that edit the manifest and `main.typ`
//! (through `apply_edits`, so open editors see `doc://patched`).

use std::sync::Arc;

use tw_core::project::{Chapter, MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, ProjectId};

use super::store::{str_byte_to_utf16, str_utf16_to_byte};
use super::{EditOrigin, WriteSession, include_path};
use crate::commands::outline::{ChapterDto, OutlineDto, SectionDto};
use crate::commands::write::DocSnapshot;
use crate::events::{DocExternal, DocExternalKind, WriteEvent};
use crate::state::AppState;

impl WriteSession {
    pub async fn outline(&self) -> AppResult<OutlineDto> {
        let manifest = self.manifest()?;
        let main_text = self.text_opt(&manifest.engine.main).await.unwrap_or_default();
        let top_level = self.top_heading_level(&manifest, lang_of(&manifest.engine.main), &main_text);
        let mut chapters = Vec::with_capacity(manifest.outline.chapters.len());
        for (i, c) in manifest.outline.chapters.iter().enumerate() {
            chapters.push(self.chapter_dto(c, i, top_level).await);
        }
        let total_words = chapters.iter().map(|c| c.words).sum();
        let (parts_before, parts_after) =
            crate::services::frontmatter::outline_parts(self, self.components.components_dir()).await;
        Ok(OutlineDto { chapters, total_words, parts_before, parts_after, top_level: u32::from(top_level) })
    }

    async fn chapter_dto(&self, c: &Chapter, index: usize, top_level: u8) -> ChapterDto {
        let text = self.text_opt(&c.file).await;
        let missing = text.is_none();
        let text = text.unwrap_or_default();
        let lang = lang_of(&c.file);
        let heads = doc_tools::headings(lang, &text);
        // The chapter's own heading is the document's top level (`\chapter`, or
        // `\section` in an article); its sub-items are one level deeper.
        let title = heads
            .iter()
            .find(|h| h.level == top_level)
            .or_else(|| heads.first())
            .map(|h| h.text.clone())
            .filter(|t| !t.is_empty());
        let sections = heads
            .iter()
            .filter(|h| h.level == top_level.saturating_add(1))
            .map(|h| SectionDto {
                title: h.text.clone(),
                // Normalised: 2 is always a direct child of a chapter/entry.
                level: 2,
                line: h.line,
                offset: str_byte_to_utf16(&text, h.range.start),
            })
            .collect();
        ChapterDto {
            file: c.file.clone(),
            title: title.unwrap_or_else(|| c.title.clone()),
            number: index as u32 + 1,
            target_words: c.target_words,
            words: doc_tools::count_words(lang, &text),
            done: c.done,
            sections,
            missing,
        }
    }

    /// Read-modify-write `thesis.toml`.
    pub(super) fn edit_manifest(&self, f: impl FnOnce(&mut Manifest) -> AppResult<()>) -> AppResult<Manifest> {
        let path = self.root().join(MANIFEST_FILE);
        let mut m = tw_core::project::read_manifest(self.root())?;
        f(&mut m)?;
        tw_core::fsutil::write_toml_atomic_backup(&path, &m)?;
        Ok(m)
    }

    fn chapter_index(m: &Manifest, file: &str) -> AppResult<usize> {
        m.outline
            .chapters
            .iter()
            .position(|c| c.file == file)
            .ok_or_else(|| AppError::not_found("Chapter not found").with_detail(file.to_string()))
    }

    /// Top heading level: the template's `top_heading_level` (one-page Typst
    /// documents use sections), else the document's own class/heading rule.
    fn top_heading_level(&self, manifest: &Manifest, lang: doc_tools::Lang, main_text: &str) -> u8 {
        if lang == doc_tools::Lang::Typst
            && let Some(level) = templates::registry::manifest(self.components.components_dir(), &manifest.template.id)
                .and_then(|(t, _)| t.top_heading_level)
        {
            return level.max(1);
        }
        doc_tools::top_heading_level(lang, main_text)
    }

    /// Include command for a project with no chapters yet: the template's
    /// `[latex] include` (`input` for article templates, `include` for theses).
    fn template_include_style(&self, manifest: &Manifest, lang: doc_tools::Lang) -> doc_tools::IncludeKind {
        if lang != doc_tools::Lang::Latex {
            return doc_tools::IncludeKind::Include;
        }
        let input = templates::registry::manifest(self.components.components_dir(), &manifest.template.id)
            .and_then(|(t, _)| t.latex)
            .is_some_and(|l| l.include == "input");
        if input { doc_tools::IncludeKind::Input } else { doc_tools::IncludeKind::Include }
    }

    /// Apply `doc_tools` edits to the entry file (no-op when empty).
    pub(super) async fn edit_main(&self, main: &str, f: impl FnOnce(&str) -> Vec<doc_tools::Edit>) -> AppResult<()> {
        let (text, _) = self.text(main).await?;
        let edits = f(&text);
        if !edits.is_empty() {
            self.apply_edits(main, edits, EditOrigin::Outline).await?;
            self.save(Some(main)).await?;
        }
        Ok(())
    }

    pub async fn create_chapter(&self, title: &str) -> AppResult<ChapterDto> {
        let title = title.trim();
        if title.is_empty() {
            return Err(AppError::invalid("Give the chapter a title"));
        }
        let manifest = self.manifest()?;
        let slug = tw_core::project::fs::folder_slug(title, "chapter");
        let n = manifest.outline.chapters.len() + 1;
        let lang = lang_of(&manifest.engine.main);
        let main_text = self.text_opt(&manifest.engine.main).await.unwrap_or_default();
        let top_level = self.top_heading_level(&manifest, lang, &main_text);
        let mut file = format!("chapters/{n:02}-{slug}.{}", lang.extension());
        let mut k = 2;
        while self.abs(&file).exists() {
            file = format!("chapters/{n:02}-{slug}-{k}.{}", lang.extension());
            k += 1;
        }
        // Same preamble as the other chapters (e.g. `#import "../template.typ": *`).
        let mut preamble = String::new();
        if lang == doc_tools::Lang::Typst
            && let Some(last) = manifest.outline.chapters.last()
            && let Some(t) = self.text_opt(&last.file).await
            && let Some(first) = t.lines().next().filter(|l| l.starts_with("#import"))
        {
            preamble = format!("{first}\n\n");
        }
        let label = slug.chars().take(24).collect::<String>().trim_end_matches('-').to_string();
        let content = match lang {
            doc_tools::Lang::Typst => {
                format!("{preamble}{} {title} <ch:{label}>\n\n", "=".repeat(top_level as usize))
            }
            doc_tools::Lang::Latex if top_level == 2 => {
                format!("\\section{{{}}}\\label{{sec:{label}}}\n\n", doc_tools::escape_text(lang, title))
            }
            doc_tools::Lang::Latex => {
                format!("\\chapter{{{}}}\\label{{ch:{label}}}\n\n", doc_tools::escape_text(lang, title))
            }
        };
        tw_core::fsutil::write_atomic(&self.abs(&file), content.as_bytes())?;
        let after = manifest.outline.chapters.last().map(|c| c.file.clone());
        self.edit_manifest(|m| {
            m.outline.chapters.push(Chapter {
                file: file.clone(),
                title: title.to_string(),
                target_words: None,
                done: false,
            });
            Ok(())
        })?;
        let after = after.as_deref().map(|a| include_path(lang, a));
        let style =
            doc_tools::include_kind(lang, &main_text).unwrap_or_else(|| self.template_include_style(&manifest, lang));
        self.edit_main(&manifest.engine.main, |main| {
            doc_tools::add_include(lang, main, include_path(lang, &file), after, style)
        })
        .await?;
        self.outline_changed();
        let m = self.manifest()?;
        let i = Self::chapter_index(&m, &file)?;
        Ok(self.chapter_dto(&m.outline.chapters[i], i, top_level).await)
    }

    pub async fn rename_chapter(&self, file: &str, title: &str) -> AppResult<OutlineDto> {
        let title = title.trim();
        if title.is_empty() {
            return Err(AppError::invalid("Give the chapter a title"));
        }
        let manifest = self.manifest()?;
        Self::chapter_index(&manifest, file)?;
        let lang = lang_of(file);
        let main_text = self.text_opt(&manifest.engine.main).await.unwrap_or_default();
        let top_level = self.top_heading_level(&manifest, lang, &main_text);
        // 1. Heading at the document's top level (AST edit, keeps the label).
        let (text, _) = self.text(file).await?;
        let edits = doc_tools::rename_first_heading(lang, &text, title, top_level);
        if !edits.is_empty() {
            self.apply_edits(file, edits, EditOrigin::Outline).await?;
        }
        // 2. File name: keep the `NN-` prefix, new slug.
        let name = file.rsplit('/').next().unwrap_or(file);
        let dir = &file[..file.len() - name.len()];
        let prefix: String = {
            let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
            if !digits.is_empty() && name[digits.len()..].starts_with('-') {
                format!("{digits}-")
            } else {
                String::new()
            }
        };
        let new_file =
            format!("{dir}{prefix}{}.{}", tw_core::project::fs::folder_slug(title, "chapter"), lang.extension());
        let renamed = new_file != file && !self.abs(&new_file).exists();
        if renamed {
            let snapshot = self.rename_doc(file, &new_file).await?;
            self.edit_main(&manifest.engine.main, |main| {
                doc_tools::rename_include(lang, main, include_path(lang, file), include_path(lang, &new_file))
            })
            .await?;
            // Editors showing the old path switch to `snapshot.path`.
            self.notifier.write_event(WriteEvent::DocExternal(DocExternal {
                project_id: self.project_id.to_string(),
                path: file.to_string(),
                kind: DocExternalKind::Deleted,
                snapshot: Some(snapshot),
            }));
        } else {
            self.save(Some(file)).await?;
        }
        let target = if renamed { new_file.clone() } else { file.to_string() };
        self.edit_manifest(|m| {
            let i = Self::chapter_index(m, file)?;
            m.outline.chapters[i].file = target.clone();
            m.outline.chapters[i].title = title.to_string();
            Ok(())
        })?;
        self.outline_changed();
        self.outline().await
    }

    /// Move a file on disk together with its open buffer.
    async fn rename_doc(&self, from: &str, to: &str) -> AppResult<DocSnapshot> {
        self.save(Some(from)).await?;
        let mut store = self.store.lock().await;
        if let Some(dir) = self.abs(to).parent() {
            std::fs::create_dir_all(dir)?;
        }
        tw_core::fsutil::rename(self.abs(from), self.abs(to))?;
        let doc = store.docs.remove(from);
        let seq = self.current_seq();
        self.send(super::engine::EngineMsg::SetFile { path: from.to_string(), content: None, seq, compile: false });
        let snapshot = match doc {
            Some(d) => {
                self.send(super::engine::EngineMsg::SetFile {
                    path: to.to_string(),
                    content: Some(d.text()),
                    seq,
                    compile: false,
                });
                let s = d.snapshot(to);
                store.docs.insert(to.to_string(), d);
                s
            }
            None => {
                let text = tw_core::fsutil::read_text(self.abs(to))?;
                DocSnapshot { path: to.to_string(), text, rev: 0, dirty: false, conflict: false }
            }
        };
        Ok(snapshot)
    }

    pub async fn set_chapter_target(&self, file: &str, target_words: Option<u32>) -> AppResult<OutlineDto> {
        self.edit_manifest(|m| {
            let i = Self::chapter_index(m, file)?;
            m.outline.chapters[i].target_words = target_words.filter(|t| *t > 0);
            Ok(())
        })?;
        self.outline_changed();
        self.outline().await
    }

    pub async fn set_chapter_done(&self, file: &str, done: bool) -> AppResult<OutlineDto> {
        self.edit_manifest(|m| {
            let i = Self::chapter_index(m, file)?;
            m.outline.chapters[i].done = done;
            Ok(())
        })?;
        self.outline_changed();
        self.outline().await
    }

    pub async fn move_chapter(&self, file: &str, to_index: u32) -> AppResult<OutlineDto> {
        let m = self.edit_manifest(|m| {
            let i = Self::chapter_index(m, file)?;
            let c = m.outline.chapters.remove(i);
            let to = (to_index as usize).min(m.outline.chapters.len());
            m.outline.chapters.insert(to, c);
            Ok(())
        })?;
        let order: Vec<String> =
            m.outline.chapters.iter().map(|c| include_path(lang_of(&c.file), &c.file).to_string()).collect();
        let lang = lang_of(&m.engine.main);
        self.edit_main(&m.engine.main, |main| {
            let order: Vec<&str> = order.iter().map(String::as_str).collect();
            doc_tools::reorder_includes(lang, main, &order)
        })
        .await?;
        self.outline_changed();
        self.outline().await
    }

    /// Moves the file to the Trash and removes it from the manifest and `main.typ`.
    /// Deletion is the Folder pane's `trash_path`: one implementation keeps the
    /// open buffers, journal, `#include`, manifest and `doc://external` in sync.
    /// A chapter that is already missing on disk is only forgotten (the outline
    /// lists missing files and must let the user remove them).
    pub async fn delete_chapter(&self, file: &str) -> AppResult<OutlineDto> {
        let manifest = self.manifest()?;
        Self::chapter_index(&manifest, file)?;
        if self.abs(file).exists() {
            self.trash_path(file).await?;
        } else {
            self.edit_manifest(|m| {
                m.outline.chapters.retain(|c| c.file != file);
                Ok(())
            })?;
            let lang = lang_of(&manifest.engine.main);
            self.edit_main(&manifest.engine.main, |main| {
                doc_tools::remove_include(lang, main, include_path(lang, file))
            })
            .await?;
            self.outline_changed();
        }
        self.outline().await
    }
}

fn lang_of(file: &str) -> doc_tools::Lang {
    doc_tools::Lang::of_path(file).unwrap_or(doc_tools::Lang::Typst)
}

async fn session(state: &AppState, project_id: ProjectId) -> AppResult<Arc<WriteSession>> {
    state.write.get(state, project_id)
}

pub async fn outline_get(state: &AppState, project_id: ProjectId) -> AppResult<OutlineDto> {
    session(state, project_id).await?.outline().await
}
pub async fn outline_create_chapter(state: &AppState, project_id: ProjectId, title: &str) -> AppResult<ChapterDto> {
    session(state, project_id).await?.create_chapter(title).await
}
pub async fn outline_rename_chapter(
    state: &AppState,
    project_id: ProjectId,
    file: &str,
    title: &str,
) -> AppResult<OutlineDto> {
    session(state, project_id).await?.rename_chapter(file, title).await
}
pub async fn outline_set_target(
    state: &AppState,
    project_id: ProjectId,
    file: &str,
    target_words: Option<u32>,
) -> AppResult<OutlineDto> {
    session(state, project_id).await?.set_chapter_target(file, target_words).await
}
pub async fn outline_set_done(
    state: &AppState,
    project_id: ProjectId,
    file: &str,
    done: bool,
) -> AppResult<OutlineDto> {
    session(state, project_id).await?.set_chapter_done(file, done).await
}
pub async fn outline_move(state: &AppState, project_id: ProjectId, file: &str, to_index: u32) -> AppResult<OutlineDto> {
    session(state, project_id).await?.move_chapter(file, to_index).await
}
pub async fn outline_delete_chapter(state: &AppState, project_id: ProjectId, file: &str) -> AppResult<OutlineDto> {
    session(state, project_id).await?.delete_chapter(file).await
}

/// UTF-16 → byte for spell ranges (clamped to the text).
pub(crate) fn clamp_utf16_to_byte(text: &str, u: u32) -> usize {
    str_utf16_to_byte(text, u).unwrap_or(text.len())
}
