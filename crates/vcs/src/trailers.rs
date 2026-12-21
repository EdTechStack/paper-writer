//! `Thesis-*` commit trailers (Issue 4 §1). A commit message is
//! `<title>\n\n[<body>\n\n]<Key: value>\n…`. Unknown trailers are kept in `extra`.

use std::fmt::Write as _;

pub const KIND: &str = "Thesis-Kind";
pub const AREA: &str = "Thesis-Area";
pub const VERSION: &str = "Thesis-Version";
pub const WORDS: &str = "Thesis-Words";
pub const FILES: &str = "Thesis-Files";
pub const PAPERS: &str = "Thesis-Papers";
pub const HIGHLIGHTS: &str = "Thesis-Highlights";
pub const MARGIN_NOTES: &str = "Thesis-Margin-Notes";
pub const NOTES: &str = "Thesis-Notes";
pub const COUNT: &str = "Thesis-Count";
pub const SOURCE: &str = "Thesis-Source";
pub const RESTORE_OF: &str = "Thesis-Restore-Of";
pub const RESTORE_LABEL: &str = "Thesis-Restore-Label";
/// Milestone tag message trailers.
pub const EXPORT: &str = "Thesis-Export";
pub const EXPORT_SHA: &str = "Thesis-Export-Sha";
pub const EXPORT_PAGES: &str = "Thesis-Export-Pages";

/// What a commit means in History (Issue 4 §3.1). `Version` and `Library` are
/// legacy kinds from the first plan: they are still parsed so old projects read
/// without crashing, but nothing writes them any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Autosave,
    /// Reading progress only (hidden in History).
    Progress,
    Import,
    Restore,
    /// One-time project migration (Issue 4 §13).
    Migrate,
    /// A sync merge with GitHub (the only multi-area commit).
    Sync,
    /// Legacy numbered commit; reads as a milestone.
    Version,
    /// Legacy library batch; reads as an autosave in the Papers area.
    Library,
    /// No `Thesis-*` trailers (made by another git tool).
    Other,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Autosave => "autosave",
            Kind::Progress => "progress",
            Kind::Import => "import",
            Kind::Restore => "restore",
            Kind::Migrate => "migrate",
            Kind::Sync => "sync",
            Kind::Version => "version",
            Kind::Library => "library",
            Kind::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Kind {
        match s.trim().to_ascii_lowercase().as_str() {
            "autosave" => Kind::Autosave,
            "progress" => Kind::Progress,
            "import" => Kind::Import,
            "restore" => Kind::Restore,
            "migrate" => Kind::Migrate,
            "sync" => Kind::Sync,
            "version" => Kind::Version,
            "library" => Kind::Library,
            _ => Kind::Other,
        }
    }

    /// A milestone point (a legacy numbered version, or a commit tagged
    /// `milestone/vN`; the tag itself is resolved in [`crate::history`]).
    pub fn is_milestone(self) -> bool {
        matches!(self, Kind::Version)
    }

    /// Never listed in History.
    pub fn is_hidden(self) -> bool {
        self == Kind::Progress
    }
}

/// Parsed trailers of one commit.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trailers {
    /// `Thesis-Kind`; absent + `Thesis-Version` = legacy version (the initial "Create thesis").
    pub kind: Option<Kind>,
    /// `Thesis-Area: writing|notes|papers`.
    pub area: Option<crate::Area>,
    pub version: Option<u32>,
    /// `Thesis-Words: +412/-36`.
    pub words: Option<(u32, u32)>,
    pub files: Vec<String>,
    pub papers: Vec<String>,
    pub highlights: Option<u32>,
    pub margin_notes: Option<u32>,
    pub notes: Option<u32>,
    pub count: Option<u32>,
    pub source: Option<String>,
    /// `Thesis-Restore-Of: v23`.
    pub restore_of: Option<String>,
    /// `Thesis-Restore-Label: Writing: Restored Chapter 3 from v23`.
    pub restore_label: Option<String>,
    pub export: Option<String>,
    pub export_sha: Option<String>,
    pub export_pages: Option<u32>,
    /// Other `Key: value` trailers, in order.
    pub extra: Vec<(String, String)>,
}

impl Trailers {
    /// Effective kind: explicit, else version if numbered, else other.
    pub fn effective_kind(&self) -> Kind {
        match (self.kind, self.version) {
            (Some(k), _) => k,
            (None, Some(_)) => Kind::Version,
            (None, None) => Kind::Other,
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Trailers::default()
    }

    fn lines(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut push = |k: &str, v: String| out.push((k.to_string(), v));
        if let Some(k) = self.kind {
            push(KIND, k.as_str().into());
        }
        if let Some(a) = self.area {
            push(AREA, a.key().into());
        }
        if let Some(v) = self.version {
            push(VERSION, v.to_string());
        }
        if let Some((a, r)) = self.words {
            push(WORDS, format!("+{a}/-{r}"));
        }
        if !self.files.is_empty() {
            push(FILES, self.files.join(", "));
        }
        if !self.papers.is_empty() {
            push(PAPERS, self.papers.join(", "));
        }
        if let Some(n) = self.highlights {
            push(HIGHLIGHTS, n.to_string());
        }
        if let Some(n) = self.margin_notes {
            push(MARGIN_NOTES, n.to_string());
        }
        if let Some(n) = self.notes {
            push(NOTES, n.to_string());
        }
        if let Some(n) = self.count {
            push(COUNT, n.to_string());
        }
        if let Some(s) = &self.source {
            push(SOURCE, s.clone());
        }
        if let Some(s) = &self.restore_of {
            push(RESTORE_OF, s.clone());
        }
        if let Some(s) = &self.restore_label {
            push(RESTORE_LABEL, s.clone());
        }
        if let Some(s) = &self.export {
            push(EXPORT, s.clone());
        }
        if let Some(s) = &self.export_sha {
            push(EXPORT_SHA, s.clone());
        }
        if let Some(n) = self.export_pages {
            push(EXPORT_PAGES, n.to_string());
        }
        for (k, v) in &self.extra {
            push(k, v.clone());
        }
        out
    }

    fn set(&mut self, key: &str, value: &str) {
        let v = value.trim();
        let list = |v: &str| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        match key {
            KIND => self.kind = Some(Kind::parse(v)),
            AREA => self.area = crate::Area::from_key(v),
            VERSION => self.version = v.trim_start_matches('v').parse().ok(),
            WORDS => self.words = parse_words(v),
            FILES => self.files = list(v),
            PAPERS => self.papers = list(v),
            HIGHLIGHTS => self.highlights = v.parse().ok(),
            MARGIN_NOTES => self.margin_notes = v.parse().ok(),
            NOTES => self.notes = v.parse().ok(),
            COUNT => self.count = v.parse().ok(),
            SOURCE => self.source = Some(v.to_string()),
            RESTORE_OF => self.restore_of = Some(v.to_string()),
            RESTORE_LABEL => self.restore_label = Some(v.to_string()),
            EXPORT => self.export = Some(v.to_string()),
            EXPORT_SHA => self.export_sha = Some(v.to_string()),
            EXPORT_PAGES => self.export_pages = v.parse().ok(),
            _ => self.extra.push((key.to_string(), v.to_string())),
        }
    }
}

/// `+412/-36` (also accepts `−` and spaces).
fn parse_words(v: &str) -> Option<(u32, u32)> {
    let v = v.replace('−', "-").replace(' ', "");
    let (a, r) = v.split_once('/')?;
    Some((a.trim_start_matches('+').parse().ok()?, r.trim_start_matches('-').parse().ok()?))
}

/// A parsed commit (or tag) message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub title: String,
    /// Free text between title and trailers (milestone notes).
    pub body: String,
    pub trailers: Trailers,
}

fn trailer_line(line: &str) -> Option<(&str, &str)> {
    let (k, v) = line.split_once(':')?;
    let ok = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !k.starts_with('-');
    ok.then_some((k, v))
}

/// Parse `title\n\nbody\n\nKey: value…`. The trailer block is the last paragraph
/// when every line is `Key: value`.
pub fn parse(message: &str) -> Message {
    let message = message.replace("\r\n", "\n");
    let mut paragraphs: Vec<&str> = message.trim().split("\n\n").collect();
    let title = paragraphs.first().map(|t| t.lines().collect::<Vec<_>>().join(" ")).unwrap_or_default();
    if !paragraphs.is_empty() {
        paragraphs.remove(0);
    }
    let mut trailers = Trailers::default();
    if let Some(last) = paragraphs.last()
        && last.lines().all(|l| trailer_line(l).is_some())
    {
        for l in last.lines() {
            if let Some((k, v)) = trailer_line(l) {
                trailers.set(k, v);
            }
        }
        paragraphs.pop();
    } else if paragraphs.is_empty() {
        // "Title only" or the trailer block glued to the title ("Create thesis\nThesis-Version: 1").
    }
    Message { title: title.trim().to_string(), body: paragraphs.join("\n\n").trim().to_string(), trailers }
}

/// Format a message; trailers last, one per line; ends with a newline.
pub fn format(title: &str, body: Option<&str>, trailers: &Trailers) -> String {
    let mut out = title.trim().replace('\n', " ");
    out.push('\n');
    if let Some(b) = body.map(str::trim).filter(|b| !b.is_empty()) {
        out.push('\n');
        out.push_str(b);
        out.push('\n');
    }
    let lines = trailers.lines();
    if !lines.is_empty() {
        out.push('\n');
        for (k, v) in lines {
            let _ = writeln!(out, "{k}: {}", v.replace('\n', " "));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_commit_is_version_one() {
        let m = parse(crate::INITIAL_MESSAGE);
        assert_eq!(m.title, "Create thesis");
        assert_eq!(m.trailers.version, Some(1));
        assert_eq!(m.trailers.kind, None);
        assert_eq!(m.trailers.effective_kind(), Kind::Version);
    }

    #[test]
    fn version_roundtrip() {
        let t = Trailers {
            kind: Some(Kind::Version),
            version: Some(24),
            words: Some((412, 36)),
            files: vec!["chapters/03-retrieval.typ".into()],
            ..Default::default()
        };
        let msg = format("Drafted Table 3.1 and §3.1", None, &t);
        assert_eq!(
            msg,
            "Drafted Table 3.1 and §3.1\n\nThesis-Kind: version\nThesis-Version: 24\nThesis-Words: +412/-36\n\
             Thesis-Files: chapters/03-retrieval.typ\n"
        );
        let m = parse(&msg);
        assert_eq!(m.title, "Drafted Table 3.1 and §3.1");
        assert_eq!(m.trailers, t);
        assert!(m.body.is_empty());
    }

    #[test]
    fn library_import_restore_and_milestone_trailers() {
        for t in [
            Trailers {
                kind: Some(Kind::Library),
                papers: vec!["abernathy2020selecting".into()],
                highlights: Some(14),
                notes: Some(3),
                ..Default::default()
            },
            Trailers { kind: Some(Kind::Import), count: Some(12), source: Some("zotero".into()), ..Default::default() },
            Trailers { kind: Some(Kind::Restore), restore_of: Some("v23".into()), ..Default::default() },
            Trailers {
                export: Some("exports/Thesis_v22_review.pdf".into()),
                export_sha: Some("ab12".into()),
                export_pages: Some(38),
                extra: vec![("Signed-off-by".into(), "Lena".into())],
                ..Default::default()
            },
        ] {
            let m = parse(&format("Title", Some("A note\nover two lines"), &t));
            assert_eq!(m.trailers, t);
            assert_eq!(m.body, "A note\nover two lines");
        }
    }

    #[test]
    fn plain_messages_and_lenient_values() {
        let m = parse("Fix typo\n\nJust a body: with colon text here.\n");
        assert!(m.trailers.is_empty(), "a prose paragraph is not a trailer block");
        assert_eq!(m.trailers.effective_kind(), Kind::Other);
        assert_eq!(parse("x\n\nThesis-Words: +5 / −2\nThesis-Version: v7").trailers.words, Some((5, 2)));
        assert_eq!(parse("x\n\nThesis-Version: v7").trailers.version, Some(7));
        assert_eq!(parse("").title, "");
    }
}
