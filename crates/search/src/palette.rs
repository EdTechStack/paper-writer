//! ⌘K palette engine: providers supply pre-encoded candidates, `Palette::search`
//! fuzzy-matches them with `nucleo-matcher` and returns ranked `PaletteResults`
//! with match indices for highlighting.

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32String};

use crate::model::{PaletteItem, PaletteResults, PaletteSection};

/// Max results returned per query (the palette shows grouped sections; more is noise).
pub const MAX_RESULTS: usize = 50;
/// Results per section when the query is empty.
pub const EMPTY_QUERY_PER_SECTION: usize = 6;

/// One searchable entry. Build once per provider refresh, not per keystroke.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: String,
    pub section: PaletteSection,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
    pub shortcut: Option<String>,
    /// Extra searchable text (short title, aliases). Matches here score lower and highlight nothing.
    pub keywords: Option<String>,
    /// Tie-breaker / empty-query order (higher first), e.g. recency.
    pub boost: u32,
    title_utf32: Utf32String,
    keywords_utf32: Option<Utf32String>,
}

impl Candidate {
    pub fn new(id: impl Into<String>, section: PaletteSection, title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            id: id.into(),
            section,
            title_utf32: Utf32String::from(title.as_str()),
            title,
            subtitle: None,
            icon: None,
            shortcut: None,
            keywords: None,
            boost: 0,
            keywords_utf32: None,
        }
    }
    pub fn subtitle(mut self, s: impl Into<String>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    pub fn icon(mut self, s: impl Into<String>) -> Self {
        self.icon = Some(s.into());
        self
    }
    pub fn shortcut(mut self, s: impl Into<String>) -> Self {
        self.shortcut = Some(s.into());
        self
    }
    pub fn keywords(mut self, s: impl Into<String>) -> Self {
        let s = s.into();
        self.keywords_utf32 = Some(Utf32String::from(s.as_str()));
        self.keywords = Some(s);
        self
    }
    pub fn boost(mut self, b: u32) -> Self {
        self.boost = b;
        self
    }

    fn to_item(&self, score: u32, matches: Vec<u32>) -> PaletteItem {
        PaletteItem {
            id: self.id.clone(),
            section: self.section,
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            icon: self.icon.clone(),
            shortcut: self.shortcut.clone(),
            matches,
            score,
            extra: None,
        }
    }
}

/// A source of palette entries. Issue 1: Actions + Projects. Issue 3 adds Papers,
/// Highlights, Notes and Manuscript providers.
pub trait PaletteProvider: Send + Sync {
    fn section(&self) -> PaletteSection;
    fn candidates(&self) -> &[Candidate];
}

/// A fixed list of candidates (good for most providers: rebuild on change).
pub struct StaticProvider {
    section: PaletteSection,
    items: Vec<Candidate>,
}

impl StaticProvider {
    pub fn new(section: PaletteSection, items: Vec<Candidate>) -> Self {
        Self { section, items }
    }
}

impl PaletteProvider for StaticProvider {
    fn section(&self) -> PaletteSection {
        self.section
    }
    fn candidates(&self) -> &[Candidate] {
        &self.items
    }
}

/// Display order of the sections (00F).
pub fn section_rank(s: PaletteSection) -> u8 {
    match s {
        // 00F order: Papers, Highlights, Notes, Manuscript, then Projects and Actions.
        PaletteSection::Papers => 0,
        PaletteSection::Highlights => 1,
        PaletteSection::Notes => 2,
        PaletteSection::Manuscript => 3,
        PaletteSection::Projects => 4,
        PaletteSection::Actions => 5,
    }
}

/// Fuzzy search across providers (at most [`MAX_RESULTS`] items).
pub fn search(query: &str, providers: &[&dyn PaletteProvider]) -> PaletteResults {
    search_limited(query, providers, MAX_RESULTS)
}

/// Fuzzy search across providers, returning at most `limit` items (`total` counts all).
pub fn search_limited(query: &str, providers: &[&dyn PaletteProvider], limit: usize) -> PaletteResults {
    let q = query.trim();
    if q.is_empty() {
        let mut items = Vec::new();
        let mut total = 0;
        let mut sorted: Vec<&&dyn PaletteProvider> = providers.iter().collect();
        sorted.sort_by_key(|p| section_rank(p.section()));
        for p in sorted {
            let mut c: Vec<&Candidate> = p.candidates().iter().collect();
            total += c.len();
            c.sort_by_key(|c| std::cmp::Reverse(c.boost));
            items.extend(c.into_iter().take(EMPTY_QUERY_PER_SECTION.min(limit)).map(|c| c.to_item(0, vec![])));
        }
        return PaletteResults { query: query.to_string(), scope: None, items, total: total as u32 };
    }

    let mut matcher = Matcher::new(Config::DEFAULT);
    let pattern = Pattern::new(q, CaseMatching::Ignore, Normalization::Smart, AtomKind::Fuzzy);

    // Pass 1: score only (cheap). Keyword-only matches are scored at half weight.
    let mut hits: Vec<(u32, bool, &Candidate)> = Vec::new();
    for p in providers {
        for c in p.candidates() {
            if let Some(s) = pattern.score(c.title_utf32.slice(..), &mut matcher) {
                hits.push((s, true, c));
            } else if let Some(k) = &c.keywords_utf32
                && let Some(s) = pattern.score(k.slice(..), &mut matcher)
            {
                hits.push((s / 2, false, c));
            }
        }
    }
    let total = hits.len() as u32;
    let rank = |(s, _, c): &(u32, bool, &Candidate)| (std::cmp::Reverse(*s), std::cmp::Reverse(c.boost));
    if hits.len() > limit {
        if limit > 0 {
            hits.select_nth_unstable_by_key(limit - 1, rank);
        }
        hits.truncate(limit);
    }
    hits.sort_by_key(rank);

    // Pass 2: match indices only for what we return.
    let mut indices = Vec::new();
    let items = hits
        .into_iter()
        .map(|(score, in_title, c)| {
            let mut matches = Vec::new();
            if in_title {
                indices.clear();
                pattern.indices(c.title_utf32.slice(..), &mut matcher, &mut indices);
                indices.sort_unstable();
                indices.dedup();
                matches = indices.clone();
            }
            c.to_item(score, matches)
        })
        .collect();
    PaletteResults { query: query.to_string(), scope: None, items, total }
}

/// One section's ranked items (best first) and its total match count.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionResults {
    pub section: PaletteSection,
    pub items: Vec<PaletteItem>,
    pub total: u32,
}

/// Merge per-provider results (00F ranking): each section keeps its top `per_section`
/// items in its own order; sections follow the 00F order (Papers, Highlights, Notes,
/// Manuscript, Projects, Actions), except that the section whose best item is the
/// exact cite-key hit `exact_id` jumps to the top. `total` = matches of all sections.
pub fn merge(
    query: &str,
    scope: Option<PaletteSection>,
    mut sections: Vec<SectionResults>,
    per_section: usize,
    exact_id: Option<&str>,
) -> PaletteResults {
    let is_exact = |s: &SectionResults| exact_id.is_some_and(|k| s.items.first().is_some_and(|i| i.id == k));
    sections.sort_by_key(|s| (!is_exact(s), section_rank(s.section)));
    let total = sections.iter().map(|s| s.total).sum();
    let items = sections.into_iter().flat_map(|s| s.items.into_iter().take(per_section)).collect();
    PaletteResults { query: query.to_string(), scope, items, total }
}
