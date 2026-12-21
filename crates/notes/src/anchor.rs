//! Manuscript anchors (overview §5.2): text-quote selectors (`exact` + `prefix` /
//! `suffix`) plus a line hint, re-resolved against the current chapter text:
//! exact match (best context, nearest the hint) → fuzzy match with `similar` within
//! ±[`FUZZY_LINES`] lines of the hint → lost.

use std::time::{Duration, Instant};

use library::{ManuscriptAnchor, TextQuote};
use similar::{Algorithm, DiffOp, TextDiff};

/// Context stored before/after the quote (characters).
pub const CONTEXT_CHARS: usize = 32;
/// Fuzzy search window around the line hint.
pub const FUZZY_LINES: u32 = 200;
/// Minimum similarity (0–1) of a fuzzy match.
pub const FUZZY_MIN_SCORE: f32 = 0.7;
/// Longest quote kept as `exact` (characters); longer selections are cut.
pub const MAX_EXACT_CHARS: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// Byte range of the quote in the text.
    pub start: usize,
    pub end: usize,
    /// 1-based line of `start`.
    pub line: u32,
    /// Found verbatim (else: fuzzy).
    pub exact: bool,
}

// ── offsets ─────────────────────────────────────────────────────────────────

/// UTF-16 offset → byte offset (clamped, on a char boundary).
pub fn byte_of_utf16(text: &str, utf16: u32) -> usize {
    let mut n = 0u32;
    for (i, c) in text.char_indices() {
        if n >= utf16 {
            return i;
        }
        n += c.len_utf16() as u32;
    }
    text.len()
}

pub fn utf16_of_byte(text: &str, byte: usize) -> u32 {
    let byte = floor_boundary(text, byte);
    text[..byte].encode_utf16().count() as u32
}

/// 1-based line of a byte offset.
pub fn line_of_byte(text: &str, byte: usize) -> u32 {
    text.as_bytes()[..byte.min(text.len())].iter().filter(|&&b| b == b'\n').count() as u32 + 1
}

fn floor_boundary(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Byte offsets of the start of every line.
fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect()
}

fn last_chars(s: &str, n: usize) -> &str {
    let start = s.char_indices().rev().nth(n.saturating_sub(1)).map(|(i, _)| i).unwrap_or(0);
    if n == 0 { "" } else { &s[start..] }
}

fn first_chars(s: &str, n: usize) -> &str {
    let end = s.char_indices().nth(n).map(|(i, _)| i).unwrap_or(s.len());
    &s[..end]
}

// ── creating ────────────────────────────────────────────────────────────────

/// Anchor for the byte range `start..end` of `text`.
pub fn anchor_at(file: &str, text: &str, start: usize, end: usize) -> ManuscriptAnchor {
    let start = floor_boundary(text, start);
    let end = floor_boundary(text, end.max(start));
    let exact = first_chars(&text[start..end], MAX_EXACT_CHARS);
    let end = start + exact.len();
    ManuscriptAnchor {
        file: file.to_string(),
        quote: TextQuote {
            exact: exact.to_string(),
            prefix: last_chars(&text[..start], CONTEXT_CHARS).to_string(),
            suffix: first_chars(&text[end..], CONTEXT_CHARS).to_string(),
        },
        line_hint: line_of_byte(text, start),
    }
}

/// Anchor from a UI position: `exact` starting at UTF-16 `offset`; an empty `exact`
/// (or one not found there) anchors the trimmed line at `offset` (or the nearest
/// occurrence of `exact`).
pub fn anchor_from_input(file: &str, text: &str, offset_utf16: u32, exact: &str) -> ManuscriptAnchor {
    let at = byte_of_utf16(text, offset_utf16);
    if !exact.is_empty() {
        if text[at..].starts_with(exact) {
            return anchor_at(file, text, at, at + exact.len());
        }
        if let Some(i) = text.match_indices(exact).map(|(i, _)| i).min_by_key(|&i| i.abs_diff(at)) {
            return anchor_at(file, text, i, i + exact.len());
        }
    }
    let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[at..].find('\n').map(|i| at + i).unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let lead = line.len() - line.trim_start().len();
    let start = line_start + lead;
    let end = (line_start + line.trim_end().len()).max(start);
    if start == end {
        // Blank line: anchor the next non-empty text, if any.
        let rest = &text[line_end..];
        if let Some(off) = rest.find(|c: char| !c.is_whitespace()) {
            let s = line_end + off;
            let e = text[s..].find('\n').map(|i| s + i).unwrap_or(text.len());
            return anchor_at(file, text, s, e);
        }
    }
    anchor_at(file, text, start, end)
}

/// The anchor rewritten to where it was found (fresh context and line hint), or
/// `None` when it is already up to date.
pub fn refreshed(anchor: &ManuscriptAnchor, text: &str, r: &Resolved) -> Option<ManuscriptAnchor> {
    let next = anchor_at(&anchor.file, text, r.start, r.end);
    (next != *anchor).then_some(next)
}

// ── resolving ───────────────────────────────────────────────────────────────

pub fn resolve(text: &str, anchor: &ManuscriptAnchor) -> Option<Resolved> {
    let q = &anchor.quote;
    if q.exact.is_empty() {
        return None;
    }
    resolve_exact(text, anchor).or_else(|| resolve_fuzzy(text, anchor))
}

/// Length (chars) of the common suffix of `a` and `b`.
fn common_suffix(a: &str, b: &str) -> usize {
    a.chars().rev().zip(b.chars().rev()).take_while(|(x, y)| x == y).count()
}

fn common_prefix(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

fn resolve_exact(text: &str, anchor: &ManuscriptAnchor) -> Option<Resolved> {
    let q = &anchor.quote;
    let hint = anchor.line_hint;
    text.match_indices(q.exact.as_str())
        .map(|(i, m)| {
            let end = i + m.len();
            let ctx = common_suffix(&text[..i], &q.prefix) + common_prefix(&text[end..], &q.suffix);
            let line = line_of_byte(text, i);
            (ctx, line.abs_diff(hint), Resolved { start: i, end, line, exact: true })
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, _, r)| r)
}

fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> =
        s.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 3).map(|w| w.to_lowercase()).collect();
    out.sort();
    out.dedup();
    out
}

/// Fuzzy search for the whole selector (`prefix + exact + suffix`, so short quotes
/// still have enough text to match) in windows of lines around the hint; the quote
/// is then mapped through the diff to its new range.
fn resolve_fuzzy(text: &str, anchor: &ManuscriptAnchor) -> Option<Resolved> {
    let q = &anchor.quote;
    let needle = format!("{}{}{}", q.prefix, q.exact, q.suffix);
    let needle_chars = needle.chars().count();
    let exact_from = q.prefix.chars().count();
    let exact_to = exact_from + q.exact.chars().count();
    let starts = line_starts(text);
    let n_lines = starts.len() as u32;
    let hint = anchor.line_hint.clamp(1, n_lines.max(1));
    let (lo, hi) = if anchor.line_hint == 0 {
        (1, n_lines)
    } else {
        (hint.saturating_sub(FUZZY_LINES).max(1), (hint + FUZZY_LINES).min(n_lines))
    };
    // One extra line of slack for edits that add a line break.
    let span_lines = needle.matches('\n').count() as u32 + 2;
    let wanted = words(&needle);
    let deadline = Instant::now() + Duration::from_millis(50);

    let mut best: Option<(f32, u32, Resolved)> = None;
    for line in lo..=hi {
        let s = starts[(line - 1) as usize];
        let last = (line - 1 + span_lines).min(n_lines);
        let e = if last >= n_lines { text.len() } else { starts[last as usize] };
        let window = &text[s..e];
        if window.trim().is_empty() {
            continue;
        }
        // Cheap prefilter: the window shares at least half of the quote's words.
        let region = if wanted.is_empty() {
            (0, window.len())
        } else {
            let lower = window.to_lowercase();
            let hits: Vec<(usize, usize)> = wanted
                .iter()
                .filter_map(|w| lower.match_indices(w.as_str()).next().map(|(i, m)| (i, i + m.len())))
                .collect();
            if hits.len() * 2 < wanted.len() {
                continue;
            }
            if lower.len() != window.len() {
                // Case folding changed byte lengths: search the whole window.
                (0, window.len())
            } else {
                let first = hits.iter().map(|h| h.0).min().unwrap_or(0);
                let lastb = hits.iter().map(|h| h.1).max().unwrap_or(window.len());
                let pad = needle.len();
                (
                    floor_boundary(window, first.saturating_sub(pad)),
                    floor_boundary(window, (lastb + pad).min(window.len())),
                )
            }
        };
        let cand = &window[region.0..region.1];
        let Some(m) = best_span(&needle, needle_chars, (exact_from, exact_to), cand, deadline) else { continue };
        if m.score < FUZZY_MIN_SCORE || m.end <= m.start {
            continue;
        }
        let start = s + region.0 + m.start;
        let end = s + region.0 + m.end;
        let r = Resolved { start, end, line: line_of_byte(text, start), exact: false };
        let dist = r.line.abs_diff(hint);
        let better = match &best {
            None => true,
            Some((bs, bd, _)) => m.score > *bs + 1e-4 || ((m.score - *bs).abs() <= 1e-4 && dist < *bd),
        };
        if better {
            best = Some((m.score, dist, r));
        }
        if Instant::now() > deadline {
            break;
        }
    }
    best.map(|(_, _, r)| r)
}

struct Span {
    score: f32,
    /// Byte range of the quote (the `exact` part of the needle) in the candidate.
    start: usize,
    end: usize,
}

/// Best approximate occurrence of `needle` in `cand`; `exact` = char range of the
/// quote inside the needle, mapped through the diff.
fn best_span(needle: &str, needle_chars: usize, exact: (usize, usize), cand: &str, deadline: Instant) -> Option<Span> {
    let diff = TextDiff::configure().algorithm(Algorithm::Myers).deadline(deadline).diff_chars(needle, cand);
    let mut matched = 0usize;
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    let (ps, pe) = exact;
    let mut start: Option<usize> = None;
    let mut end: Option<usize> = None;
    let mut prev_new_end = 0usize;
    for op in diff.ops() {
        let DiffOp::Equal { old_index, new_index, len } = *op else { continue };
        // Ignore single stray characters: they inflate the match without meaning.
        if len < 2 && needle_chars > 4 {
            continue;
        }
        matched += len;
        first.get_or_insert(new_index);
        last = new_index + len;
        let old_end = old_index + len;
        if start.is_none() {
            if (old_index..old_end).contains(&ps) {
                start = Some(new_index + (ps - old_index));
            } else if old_index > ps {
                // The quote's start was rewritten: begin where the change begins.
                start = Some(if first == Some(new_index) { new_index } else { prev_new_end });
            }
        }
        if end.is_none() && pe > 0 {
            if (old_index..old_end).contains(&(pe - 1)) {
                end = Some(new_index + (pe - old_index));
            } else if old_index >= pe {
                end = Some(new_index);
            }
        }
        prev_new_end = new_index + len;
    }
    let first = first?;
    let span = last - first;
    let score = 2.0 * matched as f32 / (needle_chars + span) as f32;
    let start = start.unwrap_or(prev_new_end);
    let end = end.unwrap_or(last).max(start);
    let byte_of = |ci: usize| cand.char_indices().nth(ci).map(|(i, _)| i).unwrap_or(cand.len());
    Some(Span { score, start: byte_of(start), end: byte_of(end) })
}

// ── labels ──────────────────────────────────────────────────────────────────

/// "Ch 3 · §3.1" for a 1-based `line` in a chapter (1-based `chapter` number, the
/// file's headings as `(level, 0-based line)`), else the file name ("abstract.typ").
pub fn usage_label(file: &str, chapter: Option<usize>, headings: &[(u8, u32)], line: u32) -> String {
    let Some(ch) = chapter else {
        return file.rsplit('/').next().unwrap_or(file).to_string();
    };
    let mut counters: Vec<u32> = Vec::new();
    for &(level, l) in headings {
        if l + 1 > line {
            break;
        }
        if level <= 1 {
            counters.clear();
            continue;
        }
        let depth = (level - 1) as usize;
        counters.resize(depth, 0);
        counters[depth - 1] += 1;
    }
    if counters.is_empty() || counters.iter().all(|&c| c == 0) {
        return format!("Ch {ch}");
    }
    let sec: Vec<String> = std::iter::once(ch.to_string()).chain(counters.iter().map(u32::to_string)).collect();
    format!("Ch {ch} · §{}", sec.join("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CH3: &str = "= Retrieval Strategies\n\nIntro paragraph.\n\n== Granularity\n\nLattice-Token may draw on a different passage for every token, while Lattice-Sequence commits to one passage for the whole output, Tessera decides per segment.\n\nMore text here.\n";

    fn anchor() -> ManuscriptAnchor {
        let i = CH3.find("the whole output").unwrap();
        anchor_at("chapters/03-retrieval.typ", CH3, i, i + "the whole output".len())
    }

    #[test]
    fn creates_selectors_with_context() {
        let a = anchor();
        assert_eq!(a.quote.exact, "the whole output");
        assert!(a.quote.prefix.ends_with("commits to one passage for "), "{:?}", a.quote.prefix);
        assert!(a.quote.suffix.starts_with(", Tessera"));
        assert_eq!(a.line_hint, 7);
    }

    #[test]
    fn edits_above_the_anchored_line_survive() {
        let a = anchor();
        let edited =
            CH3.replace("Intro paragraph.\n", "Intro paragraph.\n\nA whole new paragraph.\nAnd another line.\n\n");
        let r = resolve(&edited, &a).unwrap();
        assert!(r.exact);
        assert_eq!(&edited[r.start..r.end], "the whole output");
        assert_eq!(r.line, 11);
        // The refreshed selector carries the new line hint.
        assert_eq!(refreshed(&a, &edited, &r).unwrap().line_hint, 11);
    }

    #[test]
    fn duplicate_quotes_pick_the_best_context() {
        let a = anchor();
        let text = format!("the whole output is elsewhere too.\n{CH3}");
        let r = resolve(&text, &a).unwrap();
        assert_eq!(r.line, 8);
    }

    #[test]
    fn edits_inside_the_quote_resolve_fuzzily() {
        let phrase = "commits to one passage for the whole output";
        let i = CH3.find(phrase).unwrap();
        let a = anchor_at("c.typ", CH3, i, i + phrase.len());
        let edited = CH3.replace(phrase, "commits to a single passage for the entire output");
        let r = resolve(&edited, &a).unwrap();
        assert!(!r.exact);
        assert_eq!(&edited[r.start..r.end], "commits to a single passage for the entire output");
        assert_eq!(r.line, 7);

        // A short quote is carried by its context.
        let a = anchor();
        let edited = CH3.replace("the whole output", "the entire output");
        let r = resolve(&edited, &a).unwrap();
        assert!(!r.exact);
        assert_eq!(&edited[r.start..r.end], "the entire output");

        // A rewritten start maps to where the change begins.
        let edited = CH3.replace("the whole output", "all of the whole output");
        let r = resolve(&edited, &a).unwrap();
        assert!(r.exact, "still verbatim");
        let edited = CH3.replace("the whole output", "its whole output");
        let r = resolve(&edited, &a).unwrap();
        assert_eq!(&edited[r.start..r.end], "its whole output");
    }

    #[test]
    fn far_or_deleted_quotes_are_lost() {
        let a = anchor();
        let gone = CH3.replace("Lattice-Token may draw on a different passage for every token, while Lattice-Sequence commits to one passage for the whole output, Tessera decides per segment.", "Completely rewritten.");
        assert!(resolve(&gone, &a).is_none());
        // Fuzzy matching only looks ±200 lines around the hint.
        let mut far = a.clone();
        far.quote.exact = "the whole outputs".into();
        far.line_hint = 1;
        let text = format!("{}{CH3}", "filler\n".repeat(400));
        assert!(resolve(&text, &far).is_none());
        far.line_hint = 405;
        assert!(resolve(&text, &far).is_some());
    }

    #[test]
    fn input_offsets_are_utf16() {
        let text = "Ünïcödé 😀 line one\nsecond line here\n";
        let off = utf16_of_byte(text, text.find("line one").unwrap());
        let a = anchor_from_input("a.typ", text, off, "line one");
        assert_eq!(a.quote.exact, "line one");
        assert_eq!(a.line_hint, 1);
        // Empty exact = the line at the offset.
        let off2 = utf16_of_byte(text, text.find("here").unwrap());
        let b = anchor_from_input("a.typ", text, off2, "");
        assert_eq!(b.quote.exact, "second line here");
        assert_eq!(b.line_hint, 2);
    }

    #[test]
    fn labels() {
        let heads = [(1, 0), (2, 4), (2, 20), (3, 25)];
        assert_eq!(usage_label("chapters/03-retrieval.typ", Some(3), &heads, 3), "Ch 3");
        assert_eq!(usage_label("chapters/03-retrieval.typ", Some(3), &heads, 7), "Ch 3 · §3.1");
        assert_eq!(usage_label("chapters/03-retrieval.typ", Some(3), &heads, 30), "Ch 3 · §3.2.1");
        assert_eq!(usage_label("abstract.typ", None, &[], 3), "abstract.typ");
    }
}
