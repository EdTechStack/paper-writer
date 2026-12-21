//! Body analysis with `pulldown-cmark` for the index: plain text (search, excerpt),
//! `[[wikilinks]]` (backlinks), `@cites` and blockquotes (highlight verification).

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

/// Plain-text excerpt length (characters) before it is cut at a word boundary.
pub const EXCERPT_CHARS: usize = 220;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyIndex {
    /// The body as plain text: markdown syntax removed, one line per block.
    pub plain: String,
    /// Whitespace-collapsed start of `plain` (≤ [`EXCERPT_CHARS`] + "…").
    pub excerpt: String,
    /// `[[Title]]` / `[[Title|label]]` targets, in order, deduplicated.
    pub wikilinks: Vec<String>,
    /// `@key` citations outside code, in order, deduplicated.
    pub cites: Vec<String>,
    /// Text of each top-level blockquote (whitespace-collapsed).
    pub quotes: Vec<String>,
}

fn options() -> Options {
    Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_WIKILINKS | Options::ENABLE_TABLES
}

pub fn analyze(body: &str) -> BodyIndex {
    let mut out = BodyIndex::default();
    let mut quote_depth = 0usize;
    let mut quote = String::new();
    let mut in_wikilink = false;
    for event in Parser::new_ext(body, options()) {
        match event {
            Event::Start(Tag::Link { link_type: LinkType::WikiLink { .. }, dest_url, .. }) => {
                in_wikilink = true;
                let target = dest_url.trim().to_string();
                if !target.is_empty() && !out.wikilinks.contains(&target) {
                    out.wikilinks.push(target);
                }
            }
            Event::End(TagEnd::Link) => in_wikilink = false,
            Event::Start(Tag::BlockQuote(_)) => {
                if quote_depth == 0 {
                    quote.clear();
                }
                quote_depth += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                quote_depth = quote_depth.saturating_sub(1);
                if quote_depth == 0 {
                    let q = collapse_ws(&quote);
                    if !q.is_empty() {
                        out.quotes.push(q);
                    }
                }
            }
            Event::Text(t) => {
                if !in_wikilink {
                    for key in cites_in(&t) {
                        if !out.cites.iter().any(|c| c == key) {
                            out.cites.push(key.to_string());
                        }
                    }
                }
                out.plain.push_str(&t);
                if quote_depth > 0 {
                    quote.push_str(&t);
                }
            }
            Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                out.plain.push_str(&t);
                if quote_depth > 0 {
                    quote.push_str(&t);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                out.plain.push(' ');
                if quote_depth > 0 {
                    quote.push(' ');
                }
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock | TagEnd::TableRow,
            ) => {
                if !out.plain.ends_with('\n') && !out.plain.is_empty() {
                    out.plain.push('\n');
                }
                if quote_depth > 0 {
                    quote.push(' ');
                }
            }
            Event::End(TagEnd::TableCell) => out.plain.push(' '),
            _ => {}
        }
    }
    out.excerpt = excerpt_of(&out.plain);
    out
}

/// Whitespace-collapsed text, cut at a word boundary after [`EXCERPT_CHARS`] characters.
pub fn excerpt_of(plain: &str) -> String {
    let collapsed = collapse_ws(plain);
    truncate_words(&collapsed, EXCERPT_CHARS)
}

pub fn truncate_words(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let cut = s.char_indices().nth(max_chars).map(|(i, _)| i).unwrap_or(s.len());
    let head = &s[..cut];
    let head = match head.rfind(' ') {
        Some(i) if i > cut / 2 => &head[..i],
        _ => head,
    };
    format!("{}…", head.trim_end_matches([',', ';', ':', '.', ' ']))
}

pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_key_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '/')
}

/// `@key` occurrences in plain text (`@` not preceded by a word character, so e-mail
/// addresses don't count); trailing punctuation is not part of the key.
pub fn cites_in(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut prev: Option<char> = None;
    for (i, c) in text.char_indices() {
        if c == '@' && !prev.is_some_and(|p| p.is_alphanumeric() || p == '_') {
            let rest = &text[i + 1..];
            let end = rest.find(|c: char| !is_key_char(c)).unwrap_or(rest.len());
            let key = rest[..end].trim_end_matches(['.', ':', '-', '/']);
            if key.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                out.push(key);
            }
        }
        prev = Some(c);
    }
    out
}

/// Replace `[[old]]` / `[[old|label]]` with the new title (title renames).
pub fn rename_wikilinks(body: &str, old: &str, new: &str) -> Option<String> {
    let a = format!("[[{old}]]");
    let b = format!("[[{old}|");
    if !body.contains(&a) && !body.contains(&b) {
        return None;
    }
    Some(body.replace(&a, &format!("[[{new}]]")).replace(&b, &format!("[[{new}|")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_links_cites_and_quotes() {
        let body = "## Granularity\n\nLattice-Sequence commits to one passage @abernathy2020selecting, cf. [[Tessera reflection tokens]].\n\n\
> the whole output is conditioned\n> on one passage\n\n- [x] Add Table 3.1 comparing **granularity**\n- see [[Other|the other note]] and `@notacite`\n\nmail me at lena@uni-muenster.de";
        let ix = analyze(body);
        assert_eq!(ix.wikilinks, vec!["Tessera reflection tokens", "Other"]);
        assert_eq!(ix.cites, vec!["abernathy2020selecting"]);
        assert_eq!(ix.quotes, vec!["the whole output is conditioned on one passage"]);
        assert!(ix.plain.starts_with("Granularity\nLattice-Sequence commits"), "{}", ix.plain);
        assert!(ix.plain.contains("Add Table 3.1 comparing granularity"));
        assert!(!ix.excerpt.contains('#') && !ix.excerpt.contains("**"));
    }

    #[test]
    fn cite_keys() {
        assert_eq!(
            cites_in("see @corrigan2024segmentlevel. And @abernathy2020selecting[p. 4]"),
            vec!["corrigan2024segmentlevel", "abernathy2020selecting"]
        );
        assert!(cites_in("a@b.c").is_empty());
    }

    #[test]
    fn excerpt_is_cut_at_a_word() {
        let long = "word ".repeat(100);
        let e = excerpt_of(&long);
        assert!(e.ends_with('…') && e.chars().count() <= EXCERPT_CHARS + 1);
    }

    #[test]
    fn renames_wikilinks() {
        let b = "x [[Old]] y [[Old|z]] [[Older]]";
        assert_eq!(rename_wikilinks(b, "Old", "New").unwrap(), "x [[New]] y [[New|z]] [[Older]]");
        assert!(rename_wikilinks("nothing", "Old", "New").is_none());
    }
}
