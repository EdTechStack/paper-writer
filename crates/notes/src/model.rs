//! The note file format.

use chrono::{DateTime, Utc};
use library::{ManuscriptAnchor, Question, Relevance};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    /// About a paper (`paper` set).
    Paper,
    Idea,
    Supervisor,
    #[default]
    General,
}

/// Frontmatter between `+++` lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteMeta {
    /// ULID.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub kind: NoteKind,
    /// Cite key of the paper the note is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<String>,
    /// 0-based PDF page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Highlight the note quotes (blockquote attribution "Highlight · Abernathy et al. 2020, p. 4").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(with = "tw_core::tomldate::datetime")]
    pub created: DateTime<Utc>,
    #[serde(with = "tw_core::tomldate::datetime")]
    pub updated: DateTime<Utc>,
    /// Manuscript anchors (`[[links]]` tables: "Used in Ch 3 · §3.1, line 42").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ManuscriptAnchor>,
    /// Paper-note fields (`notes/papers/<citekey>.md`, 02A); empty on ordinary notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    #[serde(default, skip_serializing_if = "Relevance::is_none")]
    pub relevance: Relevance,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// A new ULID for a note file.
pub fn new_id() -> String {
    ulid::Ulid::new().to_string()
}

/// A parsed note file.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteFile {
    pub meta: NoteMeta,
    /// Markdown body (after the closing `+++`).
    pub body: String,
}

/// The 02A "Paper note" values. Stored as one note file per paper
/// (`notes/papers/<citekey>.md`): the structured fields in the frontmatter, the
/// summary as the markdown body. Deserialized from the old `[note]` table during the
/// Issue 4c migration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PaperNote {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    #[serde(default)]
    pub relevance: Relevance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
    #[serde(default, with = "tw_core::tomldate::opt_datetime", skip_serializing_if = "Option::is_none")]
    pub edited: Option<DateTime<Utc>>,
}

impl PaperNote {
    /// Project-relative path of the paper-note file.
    pub fn rel_path(citekey: &str) -> String {
        format!("notes/papers/{}.md", tw_core::names::key_to_stem(citekey))
    }

    /// True when the panel holds nothing the user wrote (an `edited` stamp alone is
    /// not content).
    pub fn is_empty(&self) -> bool {
        self.headline.as_deref().is_none_or(|h| h.trim().is_empty())
            && self.relevance == Relevance::None
            && self.summary.as_deref().is_none_or(|s| s.trim().is_empty())
            && self.questions.iter().all(|q| q.text.trim().is_empty())
    }

    pub fn from_note(note: &NoteFile) -> PaperNote {
        PaperNote {
            headline: note.meta.headline.clone(),
            relevance: note.meta.relevance,
            summary: (!note.body.trim().is_empty()).then(|| note.body.clone()),
            questions: note.meta.questions.clone(),
            edited: Some(note.meta.updated),
        }
    }

    /// Write the values into the note's frontmatter/body (the caller owns id/title/dates).
    pub fn write_into(&self, meta: &mut NoteMeta, body: &mut String) {
        meta.headline = self.headline.clone();
        meta.relevance = self.relevance;
        meta.questions = self.questions.clone();
        *body = self.summary.clone().unwrap_or_default();
    }
}

impl NoteFile {
    /// `notes/<ulid>-<slug>.md`.
    pub fn rel_path(id: &str, slug: &str) -> String {
        format!("notes/{id}-{slug}.md")
    }

    pub fn parse(text: &str) -> Result<NoteFile, ParseError> {
        let (fm, body) = split_frontmatter(text)?;
        let meta: NoteMeta = toml::from_str(fm).map_err(|e| ParseError::Toml(e.message().to_string()))?;
        Ok(NoteFile { meta, body: body.to_string() })
    }

    /// `+++\n<toml>+++\n<body>`; [`NoteFile::parse`] of the result equals `self`.
    pub fn to_text(&self) -> String {
        let fm = toml::to_string(&self.meta).unwrap_or_default();
        let mut out = String::with_capacity(fm.len() + self.body.len() + 10);
        out.push_str(FENCE);
        out.push('\n');
        out.push_str(&fm);
        if !fm.is_empty() && !fm.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(FENCE);
        out.push('\n');
        out.push_str(&self.body);
        out
    }

    /// The id prefix of a note file name (`<ulid>-<slug>.md` → `<ulid>`), if it has one.
    pub fn id_from_file_name(name: &str) -> Option<&str> {
        let stem = name.strip_suffix(".md")?;
        let id = stem.split_once('-').map(|(id, _)| id).unwrap_or(stem);
        (id.len() == 26 && id.chars().all(|c| c.is_ascii_alphanumeric())).then_some(id)
    }
}

/// Frontmatter delimiter (TOML, Hugo/Zola style).
pub const FENCE: &str = "+++";

/// Why a note file could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    /// The file does not start with a `+++` frontmatter block.
    NoFrontmatter,
    /// The opening `+++` has no closing line.
    Unterminated,
    /// The frontmatter is not valid TOML or misses required keys.
    Toml(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::NoFrontmatter => f.write_str("the note has no +++ frontmatter"),
            ParseError::Unterminated => f.write_str("the note's +++ frontmatter is not closed"),
            ParseError::Toml(e) => write!(f, "invalid frontmatter: {e}"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Split `+++\n<toml>\n+++\n<body>` into (frontmatter, body). Accepts a BOM, CRLF and
/// a missing newline after the closing fence.
pub fn split_frontmatter(text: &str) -> Result<(&str, &str), ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first_end = text.find('\n').unwrap_or(text.len());
    if text[..first_end].trim_end() != FENCE {
        return Err(ParseError::NoFrontmatter);
    }
    let fm_start = (first_end + 1).min(text.len());
    let mut pos = fm_start;
    while pos < text.len() {
        let end = text[pos..].find('\n').map(|i| pos + i).unwrap_or(text.len());
        if text[pos..end].trim_end() == FENCE {
            let body_start = (end + 1).min(text.len());
            return Ok((&text[fm_start..pos], &text[body_start..]));
        }
        pos = end + 1;
    }
    Err(ParseError::Unterminated)
}

/// File-name slug of a title (`Sequence vs. token retrieval` → `sequence-vs-token-retrieval`),
/// at most 60 bytes, never empty.
pub fn slugify(title: &str) -> String {
    let mut s = slug::slugify(title);
    if s.len() > 60 {
        let cut = s[..60].rfind('-').filter(|&i| i >= 20).unwrap_or(60);
        s.truncate(cut);
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "note".into() } else { s }
}
