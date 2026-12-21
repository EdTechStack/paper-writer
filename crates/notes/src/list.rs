//! List helpers (07A/07B/03B/00H): date buckets, filters, search matching with
//! UTF-16 match ranges, search excerpts, paper short labels.

use chrono::{DateTime, Datelike, Duration, FixedOffset, TimeZone, Utc};
use library::Author;

use crate::markdown::{EXCERPT_CHARS, collapse_ws, truncate_words};
use crate::model::NoteKind;
use crate::view::{NoteBucket, NotesFilter};

/// PINNED, THIS WEEK (since Monday 00:00 of `now`'s week in `tz`), EARLIER.
pub fn bucket(pinned: bool, updated: DateTime<Utc>, now: DateTime<Utc>, tz: FixedOffset) -> NoteBucket {
    if pinned {
        return NoteBucket::Pinned;
    }
    let local = now.with_timezone(&tz);
    let monday = local.date_naive() - Duration::days(local.weekday().num_days_from_monday() as i64);
    let start = tz
        .from_local_datetime(&monday.and_hms_opt(0, 0, 0).expect("midnight"))
        .single()
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or(now - Duration::days(7));
    if updated >= start { NoteBucket::ThisWeek } else { NoteBucket::Earlier }
}

pub fn filter_matches(filter: NotesFilter, kind: NoteKind, paper: Option<&str>) -> bool {
    match filter {
        NotesFilter::All => true,
        NotesFilter::OnPapers => kind == NoteKind::Paper || paper.is_some(),
        NotesFilter::Ideas => kind == NoteKind::Idea,
        NotesFilter::Supervisor => kind == NoteKind::Supervisor,
    }
}

/// "Abernathy et al. 2020" / "Corrigan and Vogel 2020" / "Abernathy 2020".
pub fn short_label(authors: &[Author], year: Option<i32>) -> String {
    let names = library::dto::authors_etal(authors);
    match (names.is_empty(), year) {
        (false, Some(y)) => format!("{names} {y}"),
        (false, None) => names,
        (true, Some(y)) => y.to_string(),
        (true, None) => String::new(),
    }
}

/// Lower-cased search tokens.
pub fn tokens(query: &str) -> Vec<String> {
    let mut t: Vec<String> = query.split_whitespace().map(fold).filter(|t| !t.is_empty()).collect();
    t.dedup();
    t
}

fn fold_char(c: char) -> char {
    let mut l = c.to_lowercase();
    match (l.next(), l.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

/// Case-insensitive matches of any token in `hay` as merged UTF-16 `[start, end)` ranges.
pub fn match_ranges(hay: &str, tokens: &[String]) -> Vec<[u32; 2]> {
    if tokens.is_empty() {
        return Vec::new();
    }
    // Folded chars with their UTF-16 start offsets.
    let mut chars = Vec::with_capacity(hay.len());
    let mut offs = Vec::with_capacity(hay.len() + 1);
    let mut u = 0u32;
    for c in hay.chars() {
        chars.push(fold_char(c));
        offs.push(u);
        u += c.len_utf16() as u32;
    }
    offs.push(u);
    let mut ranges: Vec<[u32; 2]> = Vec::new();
    for t in tokens {
        let tc: Vec<char> = t.chars().collect();
        if tc.is_empty() || tc.len() > chars.len() {
            continue;
        }
        let mut i = 0;
        while i + tc.len() <= chars.len() {
            if chars[i..i + tc.len()] == tc[..] {
                ranges.push([offs[i], offs[i + tc.len()]]);
                i += tc.len();
            } else {
                i += 1;
            }
        }
    }
    ranges.sort();
    let mut merged: Vec<[u32; 2]> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match merged.last_mut() {
            Some(last) if r[0] <= last[1] => last[1] = last[1].max(r[1]),
            _ => merged.push(r),
        }
    }
    merged
}

/// Every token occurs in `title` or `plain` (AND across tokens).
pub fn matches_all(title: &str, plain: &str, tokens: &[String]) -> bool {
    let t = fold(title);
    let p = fold(plain);
    tokens.iter().all(|tok| t.contains(tok.as_str()) || p.contains(tok.as_str()))
}

/// Excerpt for a search hit: the normal excerpt if it shows a match, else a window
/// of the body around the first match ("…context match context…").
pub fn search_excerpt(excerpt: &str, plain: &str, tokens: &[String]) -> String {
    if tokens.is_empty() || !match_ranges(excerpt, tokens).is_empty() {
        return excerpt.to_string();
    }
    let collapsed = collapse_ws(plain);
    let folded = fold(&collapsed);
    let first = tokens.iter().filter_map(|t| folded.find(t.as_str())).min();
    let Some(byte) = first else { return excerpt.to_string() };
    // `fold` keeps char counts, so map via char index.
    let char_idx = folded[..byte].chars().count();
    let start_char = char_idx.saturating_sub(40);
    let start = collapsed.char_indices().nth(start_char).map(|(i, _)| i).unwrap_or(0);
    let start = if start == 0 {
        0
    } else {
        collapsed[start..]
            .find(' ')
            .map(|i| start + i + 1)
            .filter(|&i| i <= byte_of_char(&collapsed, char_idx))
            .unwrap_or(start)
    };
    let body = truncate_words(&collapsed[start..], EXCERPT_CHARS);
    if start > 0 { format!("…{body}") } else { body }
}

fn byte_of_char(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(i, _)| i).unwrap_or(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    #[test]
    fn buckets() {
        let tz = FixedOffset::east_opt(3600).unwrap();
        // Saturday 2026-11-14 10:00 local; the week started Monday 2026-11-09 00:00 local.
        let now = utc("2026-11-14T09:00:00Z");
        assert_eq!(bucket(true, utc("2020-01-01T00:00:00Z"), now, tz), NoteBucket::Pinned);
        assert_eq!(bucket(false, utc("2026-11-09T00:30:00+01:00"), now, tz), NoteBucket::ThisWeek);
        assert_eq!(bucket(false, utc("2026-11-08T23:30:00+01:00"), now, tz), NoteBucket::Earlier);
    }

    #[test]
    fn short_labels() {
        let a = |f: &str| Author { family: f.into(), given: None };
        assert_eq!(short_label(&[a("Abernathy"), a("Ferraro"), a("Hargrove")], Some(2020)), "Abernathy et al. 2020");
        assert_eq!(short_label(&[a("Corrigan"), a("Vogel")], Some(2020)), "Corrigan and Vogel 2020");
        assert_eq!(short_label(&[a("Corrigan")], None), "Corrigan");
    }

    #[test]
    fn ranges_are_utf16_and_merged() {
        let t = tokens("GRAN granularity");
        assert_eq!(match_ranges("Token granularity matters", &t), vec![[6, 17]]);
        let t = tokens("ret");
        // "😀" is 2 UTF-16 units.
        assert_eq!(match_ranges("😀 Retrieval, retry", &t), vec![[3, 6], [14, 17]]);
        assert!(matches_all("Sequence vs. token", "granularity of retrieval", &tokens("token gran")));
        assert!(!matches_all("Sequence", "granularity", &tokens("token gran")));
    }

    #[test]
    fn search_excerpts_show_the_match() {
        let plain = format!("{} the granularity question appears late.", "lorem ipsum dolor ".repeat(30));
        let ex = crate::markdown::excerpt_of(&plain);
        let s = search_excerpt(&ex, &plain, &tokens("granularity"));
        assert!(s.starts_with('…') && s.contains("granularity"), "{s}");
        assert_eq!(search_excerpt(&ex, &plain, &tokens("lorem")), ex);
    }
}
