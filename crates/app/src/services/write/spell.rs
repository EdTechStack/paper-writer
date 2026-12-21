//! Spell check commands (Issue 2 §5) over the `spell` crate: dictionaries from
//! `<components>/dicts` (installed on first use as `dict:<lang>` components),
//! the project's `dictionary.txt`, and a per-session ignore list.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use spell::Speller;
use tw_core::{AppError, AppResult, ProjectId};

use super::outline::clamp_utf16_to_byte;
use super::store::str_byte_to_utf16;
use crate::commands::outline::{Misspelling, SpellLanguage, SpellStatus, TextRange};
use crate::state::AppState;

/// Languages offered in Settings › Editor › Spell check.
pub const SPELL_LANGUAGES: &[(&str, &str)] = &[("en_US", "English (US)"), ("de_DE", "German")];

/// Loaded dictionaries, shared by all sessions.
#[derive(Default)]
pub struct SpellCache {
    speller: Mutex<Option<(Vec<String>, Arc<Speller>)>>,
    /// `dict:<lang>` installs already started (once per run).
    installing: Mutex<HashSet<String>>,
}

impl SpellCache {
    /// Speller for the installed subset of `langs`; starts installing the rest.
    fn get(&self, state: &AppState, langs: &[String]) -> Option<Arc<Speller>> {
        let dir = state.components.components_dir();
        let mut sources = Vec::new();
        let mut missing = Vec::new();
        for l in langs {
            match spell::dictionary_source(dir, l) {
                Some(s) => sources.push(s),
                None => missing.push(format!("dict:{l}")),
            }
        }
        self.install(state, missing);
        if sources.is_empty() {
            return None;
        }
        let key: Vec<String> = sources.iter().map(|s| s.lang.clone()).collect();
        let mut cached = self.speller.lock().expect("speller lock");
        if let Some((k, s)) = cached.as_ref()
            && *k == key
        {
            return Some(s.clone());
        }
        match Speller::load(&sources) {
            Ok(s) => {
                let s = Arc::new(s);
                *cached = Some((key, s.clone()));
                Some(s)
            }
            Err(e) => {
                tracing::warn!(error = %e, "loading dictionaries failed");
                None
            }
        }
    }

    fn install(&self, state: &AppState, ids: Vec<String>) {
        let ids: Vec<String> = {
            let mut started = self.installing.lock().expect("installing lock");
            ids.into_iter().filter(|id| started.insert(id.clone())).collect()
        };
        if ids.is_empty() {
            return;
        }
        let manager = state.components.clone();
        let notifier = state.notifier();
        super::spawn(async move {
            for (id, r) in manager.install(&ids, Arc::new(|_| {})).await {
                if let Err(e) = r {
                    tracing::warn!(%id, error = %e, "dictionary install failed");
                }
            }
            notifier.components_changed();
        });
    }
}

fn speller(state: &AppState) -> Option<Arc<Speller>> {
    let langs = state.settings().editor.spell_languages;
    if langs.is_empty() {
        return None;
    }
    state.write.spell.get(state, &langs)
}

pub async fn spell_check(
    state: &AppState,
    project_id: ProjectId,
    path: &str,
    ranges: Vec<TextRange>,
) -> AppResult<Vec<Misspelling>> {
    let Some(speller) = speller(state) else { return Ok(Vec::new()) };
    let lang = doc_tools::Lang::of_path(path).unwrap_or(doc_tools::Lang::Typst);
    // `.sty`/`.cls` are LaTeX code, not prose.
    if lang == doc_tools::Lang::Latex && !doc_tools::Lang::is_prose_path(path) {
        return Ok(Vec::new());
    }
    let session = state.write.get(state, project_id)?;
    let (text, _) = session.text(path).await?;
    let mut extra = spell::read_project_dictionary(session.root());
    extra.extend(session.spell_ignored.lock().expect("ignored lock").iter().cloned());
    let mut out: Vec<Misspelling> = Vec::new();
    for r in ranges {
        let range = clamp_utf16_to_byte(&text, r.from)..clamp_utf16_to_byte(&text, r.to.max(r.from));
        for m in spell::check_text_lang(&speller, &text, range, &extra, lang) {
            out.push(Misspelling {
                from: str_byte_to_utf16(&text, m.range.start),
                to: str_byte_to_utf16(&text, m.range.end),
                word: m.word,
            });
        }
    }
    out.sort_by_key(|m| (m.from, m.to));
    out.dedup();
    Ok(out)
}

pub async fn spell_suggest(state: &AppState, project_id: ProjectId, word: &str) -> AppResult<Vec<String>> {
    let _ = project_id;
    Ok(speller(state).map(|s| s.suggest(word, 5)).unwrap_or_default())
}

pub async fn spell_add_word(state: &AppState, project_id: ProjectId, word: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    spell::add_to_project_dictionary(session.root(), word)
        .map_err(|e| AppError::invalid("Could not add the word").with_detail(e.to_string()))
}

pub async fn spell_ignore_word(state: &AppState, project_id: ProjectId, word: &str) -> AppResult<()> {
    let session = state.write.get(state, project_id)?;
    session.spell_ignored.lock().expect("ignored lock").insert(word.to_string());
    Ok(())
}

pub async fn spell_status(state: &AppState) -> AppResult<SpellStatus> {
    let sizes = state.components.download_sizes();
    let dir = state.components.components_dir();
    Ok(SpellStatus {
        languages: SPELL_LANGUAGES
            .iter()
            .map(|(id, label)| SpellLanguage {
                id: id.to_string(),
                label: label.to_string(),
                installed: spell::dictionary_source(dir, id).is_some(),
                size_bytes: sizes.get(&format!("dict:{id}")).copied(),
            })
            .collect(),
        active: state.settings().editor.spell_languages,
    })
}
