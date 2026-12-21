//! Spell checking (Issue 2 §5): `spellbook` (pure-Rust Hunspell) with
//! dictionaries installed as components (`dict:en_US`, `dict:de_DE`) and a
//! language-aware tokenizer: only prose is checked; math, code, raw, labels,
//! refs/cites, URLs, commands and words containing digits are skipped. LaTeX
//! hyphenation and accents are decoded (`doc-tools::prose_runs`).
//! A word is correct if any active dictionary (or the project dictionary)
//! accepts it. Budget: ≤ 5 ms for a visible page of text.
//!
//! CONTRACT (Issue 2 lead): signatures are fixed; the syntax slice implements them.

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};

use doc_tools::Lang;
use tw_core::product;

mod tokenize;

/// Project dictionary file at the project root (versioned with the project).
pub const PROJECT_DICTIONARY: &str = "dictionary.txt";

#[derive(Debug, thiserror::Error)]
pub enum SpellError {
    #[error("dictionary {0} is not installed")]
    NotInstalled(String),
    #[error("dictionary {lang}: {message}")]
    Invalid { lang: String, message: String },
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
}

/// An installed dictionary: `<components>/dicts/<lang>/<lang>.{aff,dic}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictionarySource {
    /// `en_US`, `de_DE`
    pub lang: String,
    pub aff: PathBuf,
    pub dic: PathBuf,
}

/// Locate `<components>/dicts/<lang>/` (component layout).
pub fn dictionary_source(components_dir: &Path, lang: &str) -> Option<DictionarySource> {
    if lang.is_empty() || lang.contains(['/', '\\', '.']) {
        return None;
    }
    let dir = components_dir.join("dicts").join(lang);
    let aff = dir.join(format!("{lang}.aff"));
    let dic = dir.join(format!("{lang}.dic"));
    (aff.is_file() && dic.is_file()).then(|| DictionarySource { lang: lang.to_string(), aff, dic })
}

/// Loaded dictionaries for a set of languages. Cheap to share (`Arc`).
pub struct Speller {
    dicts: Vec<(String, spellbook::Dictionary)>,
}

impl Speller {
    pub fn load(sources: &[DictionarySource]) -> Result<Self, SpellError> {
        let mut dicts = Vec::with_capacity(sources.len());
        for s in sources {
            let read = |p: &Path| {
                std::fs::read_to_string(p).map_err(|e| match e.kind() {
                    std::io::ErrorKind::NotFound => SpellError::NotInstalled(s.lang.clone()),
                    _ => SpellError::Io(e),
                })
            };
            let aff = read(&s.aff)?;
            let dic = read(&s.dic)?;
            let d = spellbook::Dictionary::new(&aff, &dic)
                .map_err(|e| SpellError::Invalid { lang: s.lang.clone(), message: e.to_string() })?;
            dicts.push((s.lang.clone(), d));
        }
        Ok(Self { dicts })
    }

    /// Languages loaded, in order.
    pub fn langs(&self) -> Vec<&str> {
        self.dicts.iter().map(|(l, _)| l.as_str()).collect()
    }

    pub fn check(&self, word: &str) -> bool {
        // Without dictionaries nothing is flagged.
        self.dicts.is_empty() || self.dicts.iter().any(|(_, d)| d.check(word))
    }

    /// Up to `max` suggestions, best first.
    pub fn suggest(&self, word: &str, max: usize) -> Vec<String> {
        let mut per_dict: Vec<Vec<String>> = self
            .dicts
            .iter()
            .map(|(_, d)| {
                let mut out = Vec::new();
                d.suggest(word, &mut out);
                out
            })
            .collect();
        // Interleave so every language contributes its best guesses first.
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let longest = per_dict.iter().map(Vec::len).max().unwrap_or(0);
        for i in 0..longest {
            for list in &mut per_dict {
                if let Some(s) = list.get_mut(i).map(std::mem::take)
                    && seen.insert(s.clone())
                {
                    out.push(s);
                    if out.len() == max {
                        return out;
                    }
                }
            }
        }
        out
    }
}

/// A word to check (byte range into the text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordToken {
    pub range: Range<usize>,
}

/// Typst-aware tokenization of `range` (bytes; widened to whole words).
pub fn tokenize(text: &str, range: Range<usize>) -> Vec<WordToken> {
    tokenize::tokenize(text, range)
}

/// Tokenize for `lang` (LaTeX accents decoded for checking, ranges into source).
pub fn tokenize_lang(text: &str, range: Range<usize>, lang: Lang) -> Vec<WordToken> {
    tokenize::tokenize_lang(text, range, lang)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misspelling {
    pub range: Range<usize>,
    pub word: String,
}

/// Tokenize + check. `extra` = project dictionary + ignored words (exact match,
/// also lower-cased match for sentence-initial capitals).
pub fn check_text(speller: &Speller, text: &str, range: Range<usize>, extra: &HashSet<String>) -> Vec<Misspelling> {
    check_text_lang(speller, text, range, extra, Lang::Typst)
}

/// [`check_text`] for a source language; LaTeX words are decoded before lookup.
pub fn check_text_lang(
    speller: &Speller,
    text: &str,
    range: Range<usize>,
    extra: &HashSet<String>,
    lang: Lang,
) -> Vec<Misspelling> {
    tokenize_lang(text, range, lang)
        .into_iter()
        .filter_map(|t| {
            let word = tokenize::word_text(text, &t.range, lang);
            if extra.contains(&word) || extra.contains(&word.to_lowercase()) || speller.check(&word) {
                return None;
            }
            Some(Misspelling { range: t.range, word })
        })
        .collect()
}

/// Read `dictionary.txt` (one word per line, `#` comments).
pub fn read_project_dictionary(project_root: &Path) -> HashSet<String> {
    let Ok(s) = std::fs::read_to_string(project_root.join(PROJECT_DICTIONARY)) else {
        return HashSet::new();
    };
    s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect()
}

/// Append a word to `dictionary.txt` (sorted, deduplicated, atomic write).
pub fn add_to_project_dictionary(project_root: &Path, word: &str) -> Result<(), SpellError> {
    let word = word.trim();
    if word.is_empty() || word.contains(char::is_whitespace) || word.starts_with('#') {
        return Err(SpellError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("not a single word: {word:?}"),
        )));
    }
    let path = project_root.join(PROJECT_DICTIONARY);
    let existing = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    // Leading comment block stays on top; words below, sorted and unique.
    let mut header = Vec::new();
    let mut words = std::collections::BTreeSet::new();
    for line in existing.lines() {
        let l = line.trim();
        if l.starts_with('#') && words.is_empty() {
            header.push(line.to_string());
        } else if !l.is_empty() && !l.starts_with('#') {
            words.insert(l.to_string());
        }
    }
    if !words.insert(word.to_string()) && !existing.is_empty() {
        return Ok(());
    }
    if header.is_empty() {
        header.push(format!("# Project dictionary ({} spell check): one word per line.", product::NAME));
    }
    let mut out = header.join("\n");
    out.push('\n');
    for w in &words {
        out.push_str(w);
        out.push('\n');
    }
    tw_core::fsutil::write_atomic(&path, out.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests;
