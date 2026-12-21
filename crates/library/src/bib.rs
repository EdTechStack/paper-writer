//! `refs.bib` two-way sync (Issue 3 §1.3; owner: slice `library`): the managed part
//! holds every library paper (sorted by key, aligned `=`), entries below the marker
//! whose key is not in the library are kept verbatim; manual edits are merged back
//! into the paper files (field-level last-writer-wins against the last written file).
//!
//! Field maps ([`fields_of`] / [`apply_fields`]) are the normalized form both directions
//! go through: BibTeX field name → unescaped value. Rendering escapes and protects
//! capitals; parsing (`biblatex`) resolves LaTeX and strips braces, so
//! `parse(render(p)) == p` for every field we write.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use biblatex::{Bibliography, ChunksExt, Person};
use chrono::{DateTime, Utc};

use crate::model::{Author, PAPER_SCHEMA, PaperFile};

pub const HEADER: &str = "% Managed by Paper Writer — entries below the marker are kept verbatim";
/// Header written before the rename; such files still parse.
pub const LEGACY_HEADER: &str = "% Managed by Thesis Writer — entries below the marker are kept verbatim";
pub const MARKER: &str = "% ── Not in your library (kept as written) ──";

/// Project-relative path of the synced bibliography.
pub const REFS_BIB: &str = "refs.bib";

/// Fields written in this order (then the rest alphabetically).
const FIELD_ORDER: &[&str] = &[
    "author",
    "title",
    "journal",
    "booktitle",
    "school",
    "institution",
    "howpublished",
    "publisher",
    "year",
    "volume",
    "number",
    "pages",
    "doi",
    "eprint",
    "archiveprefix",
    "url",
];

/// Fields never written to / merged from refs.bib (kept in the paper file only, or dropped:
/// `file` holds machine-local paths from Zotero/JabRef).
const SKIP_FIELDS: &[&str] = &["abstract", "file"];

/// Fields `biblatex` reads verbatim (no LaTeX escapes).
const VERBATIM_FIELDS: &[&str] = &["doi", "eprint", "url", "uri", "file", "verba", "verbb", "verbc", "pdf"];

/// The BibTeX field holding `venue` for an entry type.
pub fn venue_field(entry_type: &str) -> &'static str {
    match entry_type.to_ascii_lowercase().as_str() {
        "article" | "periodical" | "suppperiodical" => "journal",
        "inproceedings" | "conference" | "incollection" | "inbook" | "proceedings" | "inreference" => "booktitle",
        "phdthesis" | "mastersthesis" | "thesis" => "school",
        "techreport" | "report" => "institution",
        "book" | "mvbook" | "booklet" => "publisher",
        _ => "howpublished",
    }
}

/// Fields that may carry the venue when reading (first present wins after [`venue_field`]).
const VENUE_ALIASES: &[&str] = &["journal", "journaltitle", "booktitle", "school", "institution", "howpublished"];

// ── Field maps ──────────────────────────────────────────────────────────────

/// Normalized BibTeX fields of a paper (what [`entry_bibtex`] writes, unescaped).
pub fn fields_of(paper: &PaperFile) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    // Extras first: the model fields below win over same-named extras.
    for (k, v) in &paper.bibtex_extra {
        let k = k.to_ascii_lowercase();
        if !SKIP_FIELDS.contains(&k.as_str()) && !v.trim().is_empty() {
            m.insert(k, v.clone());
        }
    }
    if !paper.authors.is_empty() {
        m.insert("author".into(), authors_to_bib(&paper.authors));
    }
    if !paper.title.trim().is_empty() {
        m.insert("title".into(), paper.title.clone());
    }
    if let Some(v) = nonempty(&paper.venue) {
        m.insert(venue_field(&paper.entry_type).into(), v);
    }
    if let Some(y) = paper.year {
        m.insert("year".into(), y.to_string());
    }
    if let Some(v) = nonempty(&paper.pages) {
        m.insert("pages".into(), v);
    }
    if let Some(v) = nonempty(&paper.doi) {
        m.insert("doi".into(), v);
    }
    if let Some(v) = nonempty(&paper.arxiv) {
        m.insert("eprint".into(), v);
        m.insert("archiveprefix".into(), "arXiv".into());
    }
    if let Some(v) = nonempty(&paper.url) {
        m.insert("url".into(), v);
    }
    m
}

fn nonempty(v: &Option<String>) -> Option<String> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// Set the bibliographic fields of `paper` from a normalized field map (inverse of
/// [`fields_of`]). Fields missing from `fields` are cleared; non-BibTeX state (reading,
/// highlights, notes, collections, attachments, abstract) is untouched.
pub fn apply_fields(paper: &mut PaperFile, entry_type: &str, fields: &BTreeMap<String, String>) {
    let mut rest: BTreeMap<String, String> = fields.iter().map(|(k, v)| (k.to_ascii_lowercase(), v.clone())).collect();
    paper.entry_type = entry_type.to_ascii_lowercase();
    paper.authors = rest.remove("author").map(|a| authors_from_bib(&a)).unwrap_or_default();
    if let Some(t) = rest.remove("title") {
        paper.title = t;
    }
    paper.year = match rest.remove("year") {
        Some(y) => parse_year(&y),
        None => match rest.get("date").and_then(|d| parse_year(d)) {
            Some(y) => {
                if rest.get("date").is_some_and(|d| d.trim().len() == 4) {
                    rest.remove("date");
                }
                Some(y)
            }
            None => None,
        },
    };
    let primary = venue_field(&paper.entry_type);
    paper.venue = rest
        .remove(primary)
        .or_else(|| VENUE_ALIASES.iter().find_map(|f| if *f == primary { None } else { rest.remove(*f) }));
    paper.pages = rest.remove("pages");
    paper.doi = rest.remove("doi");
    let is_arxiv = |v: Option<&String>| v.is_some_and(|v| v.eq_ignore_ascii_case("arxiv"));
    paper.arxiv = if is_arxiv(rest.get("archiveprefix")) || is_arxiv(rest.get("eprinttype")) {
        rest.remove("archiveprefix");
        rest.remove("eprinttype");
        rest.remove("eprint")
    } else {
        None
    };
    paper.url = rest.remove("url");
    if let Some(a) = rest.remove("abstract") {
        paper.abstract_text = Some(a);
    }
    rest.retain(|k, v| !SKIP_FIELDS.contains(&k.as_str()) && !v.trim().is_empty());
    paper.bibtex_extra = rest;
}

fn parse_year(s: &str) -> Option<i32> {
    let digits: String = s.trim().chars().take_while(char::is_ascii_digit).collect();
    if digits.len() == 4 { digits.parse().ok() } else { None }
}

/// `Abernathy, Dario and Ferraro, Sven` (corporate names braced).
pub fn authors_to_bib(authors: &[Author]) -> String {
    authors
        .iter()
        .map(|a| match a.given.as_deref().map(str::trim).filter(|g| !g.is_empty()) {
            Some(g) => format!("{}, {g}", a.family.trim()),
            None if a.family.trim().contains(char::is_whitespace) => format!("{{{}}}", a.family.trim()),
            None => a.family.trim().to_string(),
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// Parse a normalized author list (`Family, Given and {Corp Name} and Given Family`).
pub fn authors_from_bib(s: &str) -> Vec<Author> {
    split_top_level(s, " and ")
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            if p.starts_with('{') && p.ends_with('}') && !p[1..p.len() - 1].contains(['{', '}']) {
                return Author { family: p[1..p.len() - 1].trim().to_string(), given: None };
            }
            match split_top_level(p, ",").as_slice() {
                [family, given, ..] => Author {
                    family: strip_braces(family).trim().to_string(),
                    given: Some(strip_braces(given).trim().to_string()).filter(|g| !g.is_empty()),
                },
                _ => {
                    let p = strip_braces(p);
                    match p.trim().rsplit_once(' ') {
                        Some((given, family)) => {
                            Author { family: family.to_string(), given: Some(given.trim().to_string()) }
                        }
                        None => Author { family: p.trim().to_string(), given: None },
                    }
                }
            }
        })
        .collect()
}

fn split_top_level<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < s.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ if depth == 0 && bytes[i..].starts_with(sep.as_bytes()) => {
                out.push(&s[start..i]);
                i += sep.len();
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[start..]);
    out
}

fn strip_braces(s: &str) -> String {
    s.chars().filter(|c| *c != '{' && *c != '}').collect()
}

fn person_to_author(p: &Person) -> Author {
    let mut family =
        [p.prefix.trim(), p.name.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
    if !p.suffix.trim().is_empty() {
        family = format!("{family} {}", p.suffix.trim());
    }
    Author { family, given: Some(p.given_name.trim().to_string()).filter(|g| !g.is_empty()) }
}

// ── Rendering ───────────────────────────────────────────────────────────────

/// Render one paper as a BibTeX entry (deterministic formatting: fixed field order,
/// `=` aligned, values in braces, no trailing comma, no trailing newline).
pub fn entry_bibtex(paper: &PaperFile) -> String {
    render_entry(&paper.entry_type, &paper.citekey, &fields_of(paper))
}

fn render_entry(entry_type: &str, key: &str, fields: &BTreeMap<String, String>) -> String {
    let mut names: Vec<&str> = FIELD_ORDER.iter().copied().filter(|f| fields.contains_key(*f)).collect();
    names.extend(fields.keys().map(String::as_str).filter(|k| !FIELD_ORDER.contains(k)));
    let width = names.iter().map(|n| n.len()).max().unwrap_or(0);
    let mut out = format!("@{}{{{key}", if entry_type.is_empty() { "misc" } else { entry_type });
    for name in names {
        let value = &fields[name];
        let value = match name {
            "title" | "booktitle" | "journal" => escape_value(&protect_capitals(value)),
            n if VERBATIM_FIELDS.contains(&n) => escape_verbatim(value),
            _ => escape_value(value),
        };
        out.push_str(&format!(",\n  {name:<width$} = {{{value}}}"));
    }
    out.push_str("\n}");
    out
}

/// Escape LaTeX specials (`& % # _`) not already escaped; unbalanced braces are escaped.
fn escape_value(v: &str) -> String {
    let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
    let balanced = braces_balanced(&v);
    let mut out = String::with_capacity(v.len() + 8);
    let mut prev = '\0';
    for c in v.chars() {
        match c {
            '&' | '%' | '#' | '_' if prev != '\\' => {
                out.push('\\');
                out.push(c);
            }
            '{' | '}' if !balanced && prev != '\\' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
        prev = c;
    }
    out
}

fn escape_verbatim(v: &str) -> String {
    let v = v.trim();
    if braces_balanced(v) { v.to_string() } else { v.replace(['{', '}'], "") }
}

fn braces_balanced(s: &str) -> bool {
    let mut depth = 0i32;
    let mut prev = '\0';
    for c in s.chars() {
        if prev != '\\' {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                _ => {}
            }
        }
        prev = c;
    }
    depth == 0
}

/// Brace words whose capitals must survive sentence-casing styles (APA): any part of a
/// word with a capital after its first letter ("NLP", "Quarry", "Tessera", "Mosaic").
pub fn protect_capitals(title: &str) -> String {
    if title.contains(['{', '}', '$', '\\']) {
        return title.to_string(); // already marked up
    }
    let mut out = String::with_capacity(title.len() + 8);
    for (i, word) in title.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let needs = word.split(['-', '/']).any(|part| part.chars().skip(1).any(char::is_uppercase));
        if needs {
            // Keep trailing punctuation outside the braces ("Quarry:" → "{Quarry}:").
            let core_end = word.trim_end_matches([':', ',', ';', '.', '?', '!', ')']).len();
            let core_start = word.len() - word.trim_start_matches(['(', '"', '\'']).len();
            if core_start < core_end {
                out.push_str(&word[..core_start]);
                out.push('{');
                out.push_str(&word[core_start..core_end]);
                out.push('}');
                out.push_str(&word[core_end..]);
                continue;
            }
        }
        out.push_str(word);
    }
    out
}

/// The whole `refs.bib`: header, managed entries (sorted by key), marker, `foreign`
/// verbatim (exactly the bytes after the marker line).
pub fn render_refs_bib(papers: &[PaperFile], foreign: &str) -> String {
    let mut sorted: Vec<&PaperFile> = papers.iter().collect();
    sorted.sort_by(|a, b| a.citekey.to_lowercase().cmp(&b.citekey.to_lowercase()).then(a.citekey.cmp(&b.citekey)));
    let mut out = String::with_capacity(papers.len() * 400 + foreign.len() + 200);
    out.push_str(HEADER);
    out.push_str("\n\n");
    for p in sorted {
        out.push_str(&entry_bibtex(p));
        out.push_str("\n\n");
    }
    out.push_str(MARKER);
    out.push('\n');
    out.push_str(foreign);
    out
}

// ── Parsing ─────────────────────────────────────────────────────────────────

/// One `@type{key, …}` (or `@comment`/`@string`/`@preamble`) in a `.bib` text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    /// Lowercased entry type (`inproceedings`, `string`, …).
    pub kind: String,
    /// `None` for `@comment`, `@string`, `@preamble`.
    pub key: Option<String>,
    /// Bytes of the entry, from `@` through the closing delimiter.
    pub range: Range<usize>,
}

/// Find the entries of a `.bib` text (brace-matching scan; tolerant of junk between entries).
pub fn scan_entries(text: &str) -> Vec<RawEntry> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'@' || !line_start(text, i) {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + 1;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        let kind = text[i + 1..j].to_ascii_lowercase();
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if kind.is_empty() || j >= bytes.len() || !matches!(bytes[j], b'{' | b'(') {
            i = j.max(i + 1);
            continue;
        }
        let open = bytes[j];
        let body_start = j + 1;
        let mut depth = 0i32;
        let mut quoted = false;
        let mut k = body_start;
        let mut end = None;
        while k < bytes.len() {
            match bytes[k] {
                b'"' if depth == 0 => quoted = !quoted,
                _ if quoted => {}
                b'{' => depth += 1,
                b'}' if open == b'{' && depth == 0 => {
                    end = Some(k + 1);
                    break;
                }
                b'}' => depth -= 1,
                b')' if open == b'(' && depth == 0 => {
                    end = Some(k + 1);
                    break;
                }
                _ => {}
            }
            k += 1;
        }
        // Unterminated (a manual edit in progress): the entry runs up to the next entry
        // (it then fails to parse, so it is reported instead of overwritten).
        let end = end.unwrap_or_else(|| {
            let next = text[body_start..].find("\n@").map(|p| body_start + p).unwrap_or(text.len());
            body_start + text[body_start..next].trim_end().len()
        });
        let key = if matches!(kind.as_str(), "comment" | "string" | "preamble") {
            None
        } else {
            let body = &text[body_start..(end - 1).max(body_start)];
            let key = body.split([',', '\n']).next().unwrap_or("").trim();
            (!key.is_empty()).then(|| key.to_string())
        };
        out.push(RawEntry { kind, key, range: start..end });
        i = end;
    }
    out
}

fn line_start(text: &str, i: usize) -> bool {
    text[..i].rsplit('\n').next().is_none_or(|l| l.trim().is_empty())
}

/// Normalized fields of one entry's source (`None` = does not parse).
pub fn parse_entry_fields(src: &str) -> Option<(String, String, BTreeMap<String, String>)> {
    let bib = Bibliography::parse(src).ok()?;
    let entry = bib.into_iter().next()?;
    let kind = scan_entries(src).first().map(|r| r.kind.clone()).unwrap_or_else(|| "misc".into());
    let mut m = BTreeMap::new();
    for (name, chunks) in &entry.fields {
        let name = name.to_ascii_lowercase();
        let value = if name == "author" {
            match entry.author() {
                Ok(persons) => authors_to_bib(&persons.iter().map(person_to_author).collect::<Vec<_>>()),
                Err(_) => chunks.format_verbatim(),
            }
        } else {
            chunks.format_verbatim()
        };
        let mut value = value.split_whitespace().collect::<Vec<_>>().join(" ");
        if name == "pages" {
            // biblatex turns `--` into an en dash; page ranges keep the BibTeX spelling.
            value = value.replace('–', "--").replace('—', "---");
        }
        if !value.is_empty() {
            m.insert(name, value);
        }
    }
    Some((kind, entry.key.clone(), m))
}

/// Papers from BibTeX text (BibTeX import, foreign "Add to library"). Keys are kept;
/// entries that don't parse are reported by key/offset in the second list.
pub fn papers_from_bibtex(text: &str, added: DateTime<Utc>) -> (Vec<PaperFile>, Vec<String>) {
    let mut papers = Vec::new();
    let mut failed = Vec::new();
    for raw in scan_entries(text) {
        let Some(key) = raw.key.clone() else { continue };
        match parse_entry_fields(&text[raw.range.clone()]) {
            Some((kind, _, fields)) => {
                let mut p = PaperFile::new(&key, added);
                apply_fields(&mut p, &kind, &fields);
                papers.push(p);
            }
            None => failed.push(key),
        }
    }
    (papers, failed)
}

impl PaperFile {
    /// An empty paper with `citekey` (fields set by the caller).
    pub fn new(citekey: &str, added: DateTime<Utc>) -> PaperFile {
        PaperFile {
            schema: PAPER_SCHEMA,
            citekey: citekey.to_string(),
            title: String::new(),
            authors: Vec::new(),
            year: None,
            venue: None,
            entry_type: "article".into(),
            doi: None,
            arxiv: None,
            url: None,
            pages: None,
            abstract_text: None,
            collections: Vec::new(),
            added,
            needs_review: false,
            bibtex_extra: BTreeMap::new(),
            attachments: Vec::new(),
            reading: Default::default(),
            highlights: Vec::new(),
            extra: Default::default(),
        }
    }
}

// ── Two-way sync ────────────────────────────────────────────────────────────

/// Result of [`merge_refs_bib`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BibMerge {
    /// Papers whose fields changed because of manual refs.bib edits.
    pub changed: Vec<String>,
    /// Text kept verbatim below the marker.
    pub foreign: String,
    /// Keys of the foreign entries (for Citations "Not in library").
    pub foreign_keys: Vec<String>,
    /// Library entries that did not parse: the manual edit was not merged (refs.bib is
    /// left as the user wrote it until it parses again).
    pub unparsable: Vec<String>,
}

/// Split a managed refs.bib into (managed part, foreign part). Without the marker the
/// whole text is "managed" (first adoption: unknown entries move below the marker).
pub fn split_refs_bib(text: &str) -> (&str, Option<&str>) {
    let marker_line = text.match_indices(MARKER).find(|(i, _)| line_start(text, *i));
    match marker_line {
        Some((i, _)) => {
            let after = &text[i + MARKER.len()..];
            let after = after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after);
            (&text[..i], Some(after))
        }
        None => (text, None),
    }
}

/// Merge the current `refs.bib` (`current`) into `papers`: entries of library papers that
/// differ from `base` (the refs.bib we wrote last; `None` = unknown, then refs.bib wins
/// for every differing field) update the paper field by field. Entries whose key is not
/// in the library are kept verbatim below the marker. Library papers missing from the
/// file are simply written again by the next render.
pub fn merge_refs_bib(current: &str, base: Option<&str>, papers: &mut [PaperFile]) -> BibMerge {
    let mut out = BibMerge::default();
    let keys: BTreeSet<String> = papers.iter().map(|p| p.citekey.clone()).collect();
    let (managed, foreign) = split_refs_bib(current);

    // Foreign part: verbatim, except entries that now belong to the library (merged).
    let mut foreign_text = foreign.unwrap_or("").to_string();
    let mut library_entries: Vec<(String, String)> = Vec::new(); // (key, source)
    if let Some(f) = foreign {
        let mut cut: Vec<Range<usize>> = Vec::new();
        for raw in scan_entries(f) {
            match &raw.key {
                Some(k) if keys.contains(k) => {
                    library_entries.push((k.clone(), f[raw.range.clone()].to_string()));
                    cut.push(extend_to_line_end(f, raw.range.clone()));
                }
                Some(k) => out.foreign_keys.push(k.clone()),
                None => {}
            }
        }
        if !cut.is_empty() {
            foreign_text = remove_ranges(f, &cut);
        }
    }

    // Keys we wrote ourselves last time: if such a key is no longer in the library the
    // paper was removed or renamed, so its entry goes (it is not a hand-written entry).
    // Without a base (first sync of a managed file) the managed part itself is what we wrote.
    let base_text = base.or(foreign.is_some().then_some(current));
    let base_managed: BTreeSet<String> = base_text
        .map(|b| scan_entries(split_refs_bib(b).0).into_iter().filter_map(|r| r.key).collect())
        .unwrap_or_default();

    // Managed part: library entries merge; anything else moves below the marker.
    let mut moved = String::new();
    for raw in scan_entries(managed) {
        let src = &managed[raw.range.clone()];
        match &raw.key {
            Some(k) if keys.contains(k) => library_entries.push((k.clone(), src.to_string())),
            Some(k) if base_managed.contains(k) => {}
            Some(k) => {
                out.foreign_keys.push(k.clone());
                moved.push_str(src);
                moved.push_str("\n\n");
            }
            // @string/@preamble/@comment the user added to the managed part.
            None => {
                moved.push_str(src);
                moved.push_str("\n\n");
            }
        }
    }
    if foreign.is_none() {
        // First adoption: keep loose comments too (everything but entries and our header).
        let mut cut: Vec<Range<usize>> =
            scan_entries(managed).into_iter().map(|r| extend_to_line_end(managed, r.range)).collect();
        if let Some(h) = managed.find(HEADER).or_else(|| managed.find(LEGACY_HEADER)) {
            let len = if managed[h..].starts_with(HEADER) { HEADER.len() } else { LEGACY_HEADER.len() };
            cut.push(extend_to_line_end(managed, h..h + len));
        }
        let loose = remove_ranges(managed, &cut);
        let loose: String = loose.lines().filter(|l| !l.trim().is_empty()).map(|l| format!("{l}\n")).collect();
        if !loose.is_empty() {
            moved = format!("{loose}\n{moved}");
        }
    }
    if !moved.is_empty() {
        let moved = moved.trim_end().to_string() + "\n";
        foreign_text = if foreign_text.trim().is_empty() {
            format!("\n{moved}")
        } else {
            format!("{}\n\n{moved}", foreign_text.trim_end())
        };
    }
    out.foreign = foreign_text;

    // Base entries by key.
    let base_entries: BTreeMap<String, (String, BTreeMap<String, String>)> = base
        .map(|b| {
            scan_entries(b)
                .into_iter()
                .filter_map(|r| parse_entry_fields(&b[r.range]))
                .map(|(kind, key, fields)| (key, (kind, fields)))
                .collect()
        })
        .unwrap_or_default();

    for (key, src) in library_entries {
        let Some((kind, _, theirs)) = parse_entry_fields(&src) else {
            out.unparsable.push(key);
            continue;
        };
        let Some(paper) = papers.iter_mut().find(|p| p.citekey == key) else { continue };
        let mine = fields_of(paper);
        let (base_kind, base_fields) = match base_entries.get(&key) {
            Some((k, f)) => (k.clone(), f.clone()),
            None => (paper.entry_type.clone(), mine.clone()),
        };
        let mut result = mine.clone();
        let names: BTreeSet<&String> = theirs.keys().chain(base_fields.keys()).collect();
        for name in names {
            if SKIP_FIELDS.contains(&name.as_str()) {
                continue;
            }
            let t = theirs.get(name);
            if t != base_fields.get(name) {
                match t {
                    Some(v) => result.insert(name.clone(), v.clone()),
                    None => result.remove(name),
                };
            }
        }
        let kind = if kind != base_kind { kind } else { paper.entry_type.clone() };
        if result != mine || kind != paper.entry_type {
            // Re-apply venue under the (possibly new) type's field name.
            let abstract_text = paper.abstract_text.clone();
            apply_fields(paper, &kind, &result);
            paper.abstract_text = abstract_text;
            out.changed.push(key);
        }
    }
    out
}

fn extend_to_line_end(text: &str, r: Range<usize>) -> Range<usize> {
    let rest = &text[r.end..];
    let ws = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let mut end = r.end + ws;
    if text[end..].starts_with("\r\n") {
        end += 2;
    } else if text[end..].starts_with('\n') {
        end += 1;
    }
    r.start..end
}

fn remove_ranges(text: &str, ranges: &[Range<usize>]) -> String {
    let mut sorted = ranges.to_vec();
    sorted.sort_by_key(|r| r.start);
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for r in sorted {
        if r.start >= pos {
            out.push_str(&text[pos..r.start]);
            pos = r.end;
        }
    }
    out.push_str(&text[pos..]);
    // Collapse the blank lines left behind.
    let mut collapsed = String::with_capacity(out.len());
    let mut blank = 0;
    for line in out.split_inclusive('\n') {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        collapsed.push_str(line);
    }
    collapsed
}

#[cfg(test)]
mod tests;
