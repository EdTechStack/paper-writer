//! Word tokenizer: only prose is considered; Typst and LaTeX use the same word
//! rules but different source syntax. LaTeX hyphenation (`\-`, `--`/`---`) and
//! accents (`\"a`) stay inside the word and are decoded for checking.

use std::ops::Range;

use doc_tools::Lang;

use crate::WordToken;

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}')
}

/// URLs, e-mail addresses and paths that ended up as plain text.
fn looks_like_address(chunk: &str) -> bool {
    chunk.contains("://")
        || chunk.starts_with("www.")
        || chunk.contains('@')
        || chunk.contains('/')
        || chunk.contains('\\')
        || chunk.contains('_')
}

/// Words that are not checked: digits, single letters, ALL-CAPS acronyms,
/// inner capitals (`LaTeX`, `iPhone`).
fn skip_word(w: &str) -> bool {
    let mut letters = 0;
    let mut upper = 0;
    let mut inner_upper = false;
    for (i, c) in w.chars().enumerate() {
        if c.is_numeric() {
            return true;
        }
        if c.is_alphabetic() {
            letters += 1;
            if c.is_uppercase() {
                upper += 1;
                if i > 0 {
                    inner_upper = true;
                }
            }
        }
    }
    letters < 2 || (upper == letters) || inner_upper
}

/// Split a Typst prose run into checkable words (byte ranges into `text`).
fn words_in(text: &str, run: Range<usize>, out: &mut Vec<Range<usize>>) {
    let s = &text[run.clone()];
    let mut chunk_start = None;
    let flush_chunk = |from: usize, to: usize, out: &mut Vec<Range<usize>>| {
        let chunk = &s[from..to];
        if looks_like_address(chunk) {
            return;
        }
        let mut word_start: Option<usize> = None;
        let chars: Vec<(usize, char)> = chunk.char_indices().collect();
        for (k, &(i, c)) in chars.iter().enumerate() {
            let inner_apos =
                is_apostrophe(c) && word_start.is_some() && chars.get(k + 1).is_some_and(|&(_, n)| n.is_alphabetic());
            let is_word = c.is_alphanumeric() || inner_apos || is_mark(c);
            match (is_word, word_start) {
                (true, None) => word_start = Some(i),
                (false, Some(ws)) => {
                    out.push(run.start + from + ws..run.start + from + i);
                    word_start = None;
                }
                _ => {}
            }
        }
        if let Some(ws) = word_start {
            out.push(run.start + from + ws..run.start + to);
        }
    };
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if let Some(cs) = chunk_start.take() {
                flush_chunk(cs, i, out);
            }
        } else if chunk_start.is_none() {
            chunk_start = Some(i);
        }
    }
    if let Some(cs) = chunk_start {
        flush_chunk(cs, s.len(), out);
    }
}

/// Combining marks (decomposed umlauts) belong to the word.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtomKind {
    Word,
    Apostrophe,
    Sep,
}

fn looks_like_address_latex(chunk: &str) -> bool {
    chunk.contains("://") || chunk.starts_with("www.") || chunk.contains('@') || chunk.contains('/')
}

/// One source span inside a LaTeX chunk, with the character it spells.
#[derive(Debug, Clone, Copy)]
struct Atom {
    start: usize,
    end: usize,
    kind: AtomKind,
    decoded: Option<char>,
}

/// Split a LaTeX prose run into checkable words. The source ranges include the
/// markup (`M\"uller`, `Sil\-ben`, `well--known`); the decoded text is used for
/// dictionary lookup.
fn latex_words_in(text: &str, run: Range<usize>, out: &mut Vec<Range<usize>>) {
    let s = &text[run.clone()];
    let mut chunk_start = None;
    let flush_chunk = |from: usize, to: usize, out: &mut Vec<Range<usize>>| {
        let chunk = &s[from..to];
        if looks_like_address_latex(chunk) {
            return;
        }
        let atoms = latex_atoms(chunk);
        let mut word_start: Option<usize> = None;
        let mut last_end = 0;
        for (k, a) in atoms.iter().enumerate() {
            let word = match a.kind {
                AtomKind::Word => true,
                AtomKind::Apostrophe => {
                    word_start.is_some() && atoms.get(k + 1).is_some_and(|n| n.kind == AtomKind::Word)
                }
                AtomKind::Sep => false,
            };
            match (word, word_start) {
                (true, None) => {
                    word_start = Some(a.start);
                    last_end = a.end;
                }
                (true, Some(_)) => last_end = a.end,
                (false, Some(ws)) => {
                    out.push(run.start + from + ws..run.start + from + last_end);
                    word_start = None;
                }
                _ => {}
            }
        }
        if let Some(ws) = word_start {
            out.push(run.start + from + ws..run.start + from + last_end);
        }
    };
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if let Some(cs) = chunk_start.take() {
                flush_chunk(cs, i, out);
            }
        } else if chunk_start.is_none() {
            chunk_start = Some(i);
        }
    }
    if let Some(cs) = chunk_start {
        flush_chunk(cs, s.len(), out);
    }
}

fn atom(start: usize, end: usize, kind: AtomKind, decoded: Option<char>) -> Atom {
    Atom { start, end, kind, decoded }
}

/// LaTeX accent commands that take one base letter.
fn accent(c: char) -> bool {
    matches!(c, '"' | '\'' | '`' | '^' | '~' | '=' | '.' | 'u' | 'v' | 'H' | 'c' | 'k' | 'r' | 'b' | 'd')
}

/// Base letter + accent symbol → accented letter.
fn accented(base: char, mark: char) -> char {
    let table: &[(char, &[(char, char)])] = &[
        ('"', &[('a', 'ä'), ('e', 'ë'), ('i', 'ï'), ('o', 'ö'), ('u', 'ü'), ('y', 'ÿ')]),
        ('\'', &[('a', 'á'), ('e', 'é'), ('i', 'í'), ('o', 'ó'), ('u', 'ú'), ('y', 'ý'), ('c', 'ć'), ('n', 'ń')]),
        ('`', &[('a', 'à'), ('e', 'è'), ('i', 'ì'), ('o', 'ò'), ('u', 'ù')]),
        ('^', &[('a', 'â'), ('e', 'ê'), ('i', 'î'), ('o', 'ô'), ('u', 'û')]),
        ('~', &[('a', 'ã'), ('n', 'ñ'), ('o', 'õ')]),
        ('=', &[('a', 'ā'), ('e', 'ē'), ('i', 'ī'), ('o', 'ō'), ('u', 'ū')]),
        ('.', &[('a', 'ȧ'), ('e', 'ė'), ('o', 'ȯ'), ('z', 'ż')]),
        ('u', &[('a', 'ă'), ('e', 'ĕ'), ('i', 'ĭ'), ('o', 'ŏ'), ('u', 'ŭ')]),
        ('v', &[('c', 'č'), ('s', 'š'), ('z', 'ž'), ('r', 'ř'), ('e', 'ě')]),
        ('H', &[('o', 'ő'), ('u', 'ű')]),
        ('c', &[('c', 'ç'), ('s', 'ş'), ('t', 'ţ')]),
        ('k', &[('a', 'ą'), ('e', 'ę')]),
        ('r', &[('a', 'å')]),
        ('b', &[('a', 'a'), ('o', 'o')]),
        ('d', &[('a', 'ạ'), ('e', 'ẹ'), ('o', 'ọ'), ('u', 'ụ')]),
    ];
    for (m, list) in table {
        if *m == mark {
            let up = base.is_uppercase();
            let lower = base.to_ascii_lowercase();
            if let Some(&(_, a)) = list.iter().find(|(b, _)| *b == lower) {
                return if up { a.to_uppercase().next().unwrap_or(a) } else { a };
            }
        }
    }
    base
}

/// Letter commands that stand for one character (`\ss`, `\ae`, …).
fn letter_command(name: &str) -> Option<char> {
    Some(match name {
        "ss" => 'ß',
        "ae" => 'æ',
        "AE" => 'Æ',
        "oe" => 'œ',
        "OE" => 'Œ',
        "o" => 'ø',
        "O" => 'Ø',
        "l" => 'ł',
        "L" => 'Ł',
        "aa" => 'å',
        "AA" => 'Å',
        "i" => 'ı',
        "j" => 'ȷ',
        _ => return None,
    })
}

/// Tokenize one whitespace-free LaTeX chunk into atoms.
fn latex_atoms(s: &str) -> Vec<Atom> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i..].chars().next().expect("char boundary");
        if c == '\\' {
            let rest = &s[i + 1..];
            // Discretionary hyphen: zero-width joiner inside a word.
            if let Some(r) = rest.strip_prefix('-') {
                let end = s.len() - r.len();
                out.push(atom(i, end, AtomKind::Word, None));
                i = end;
                continue;
            }
            let mut chars = rest.char_indices();
            let (_, first) = match chars.next() {
                Some(x) => x,
                None => break,
            };
            if accent(first) {
                let after = i + 1 + first.len_utf8();
                let mut base = None;
                let mut end = after;
                if s[after..].starts_with('{') {
                    let close = s[after..].find('}').map(|k| after + k).unwrap_or(s.len());
                    let inner = &s[after + 1..close];
                    base = inner.chars().find(|c| c.is_alphabetic() && *c != '\\');
                    if base.is_none() && matches!(inner.trim_start_matches('\\'), "i" | "j") {
                        base = inner.trim_start_matches('\\').chars().next();
                    }
                    end = (close + 1).min(s.len());
                } else if s[after..].starts_with('\\') {
                    // `\"\i`
                    let cmd: String = s[after + 1..].chars().take_while(|c: &char| c.is_alphabetic()).collect();
                    base = Some(match cmd.as_str() {
                        "i" => 'i',
                        "j" => 'j',
                        _ => ' ',
                    });
                    end = after + 1 + cmd.len();
                } else if let Some(b) = s[after..].chars().next() {
                    base = Some(b);
                    end = after + b.len_utf8();
                }
                if let Some(b) = base
                    && b != ' '
                {
                    out.push(atom(i, end, AtomKind::Word, Some(accented(b, first))));
                } else {
                    out.push(atom(i, end, AtomKind::Sep, None));
                }
                i = end;
                continue;
            }
            let name: String = rest.chars().take_while(|c: &char| c.is_alphabetic()).collect();
            if !name.is_empty() {
                let mut end = i + 1 + name.len();
                // `Stra\ss{}e`: an empty group after a control word keeps the letters apart.
                if s[end..].starts_with("{}") {
                    end += 2;
                }
                match letter_command(&name) {
                    Some(ch) => out.push(atom(i, end, AtomKind::Word, Some(ch))),
                    None => out.push(atom(i, end, AtomKind::Sep, None)),
                }
                i = end;
                continue;
            }
            // Unknown control symbol: separator.
            let end = i + 1 + first.len_utf8();
            out.push(atom(i, end, AtomKind::Sep, None));
            i = end;
            continue;
        }
        if c == '-' {
            // `-`, `--`, `---` stay inside the word.
            let mut end = i + 1;
            while end < s.len() && s[end..].starts_with('-') && end - i < 3 {
                end += 1;
            }
            out.push(atom(i, end, AtomKind::Word, Some('-')));
            i = end;
            continue;
        }
        let end = i + c.len_utf8();
        let kind = if c.is_alphanumeric() || is_mark(c) {
            AtomKind::Word
        } else if is_apostrophe(c) {
            AtomKind::Apostrophe
        } else {
            AtomKind::Sep
        };
        out.push(atom(i, end, kind, (kind != AtomKind::Sep).then_some(c)));
        i = end;
    }
    out
}

/// Decoded text of a LaTeX source slice (accents resolved, hyphenation joined).
pub(crate) fn latex_decoded(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for a in latex_atoms(src) {
        match (a.kind, a.decoded) {
            (AtomKind::Word, Some(c)) => out.push(c),
            (AtomKind::Apostrophe, Some(c)) => out.push(c),
            _ => {}
        }
    }
    out
}

/// Tokenize a whole LaTeX text as if it were entirely prose (unit tests; the
/// real path uses `doc_tools::prose_runs` to skip commands and math).
#[cfg(test)]
pub(crate) fn latex_words(text: &str) -> Vec<(Range<usize>, String)> {
    let mut ranges = Vec::new();
    latex_words_in(text, 0..text.len(), &mut ranges);
    ranges
        .into_iter()
        .map(|r| {
            let w = latex_decoded(&text[r.clone()]);
            (r, w)
        })
        .collect()
}

pub(crate) fn word_text(text: &str, range: &Range<usize>, lang: Lang) -> String {
    match lang {
        Lang::Typst => text[range.clone()].to_string(),
        Lang::Latex => latex_decoded(&text[range.clone()]),
    }
}

pub(crate) fn tokenize(text: &str, range: Range<usize>) -> Vec<WordToken> {
    tokenize_lang(text, range, Lang::Typst)
}

pub(crate) fn tokenize_lang(text: &str, range: Range<usize>, lang: Lang) -> Vec<WordToken> {
    let start = range.start.min(text.len());
    let end = range.end.clamp(start, text.len());
    // Words never span lines: widen to whole lines so partially covered words
    // are seen in full.
    let start = text.floor_char_boundary(start);
    let end = text.ceil_char_boundary(end);
    let win_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let win_end = text[end..].find('\n').map_or(text.len(), |i| end + i);

    let runs = doc_tools::prose_runs(lang, text);
    let mut words = Vec::new();
    for run in runs {
        let run = run.start.max(win_start)..run.end.min(win_end);
        if run.is_empty() {
            continue;
        }
        match lang {
            Lang::Typst => words_in(text, run, &mut words),
            Lang::Latex => latex_words_in(text, run, &mut words),
        }
    }
    words
        .into_iter()
        // Overlaps the requested range (an empty range selects the word at it).
        .filter(|w| if start == end { w.start <= start && start <= w.end } else { w.start < end && w.end > start })
        .filter(|w| !skip_word(&word_text(text, w, lang)))
        .map(|range| WordToken { range })
        .collect()
}
