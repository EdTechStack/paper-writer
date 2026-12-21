//! Text normalization for search, quotes and import (Issue 3 §13: ligatures,
//! hyphenation). Shared with `search`/`import` (`pdf::normalize_text`, `pdf::join_lines`).

/// Expansion of a typographic ligature / presentation form, if `c` is one.
pub fn expand_ligature(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{FB00}' => "ff",
        '\u{FB01}' => "fi",
        '\u{FB02}' => "fl",
        '\u{FB03}' => "ffi",
        '\u{FB04}' => "ffl",
        '\u{FB05}' | '\u{FB06}' => "st",
        '\u{0132}' => "IJ",
        '\u{0133}' => "ij",
        '\u{01C7}' => "LJ",
        '\u{01C8}' => "Lj",
        '\u{01C9}' => "lj",
        '\u{01CA}' => "NJ",
        '\u{01CB}' => "Nj",
        '\u{01CC}' => "nj",
        _ => return None,
    })
}

/// One character as it should appear in extracted text: ligatures expanded, odd
/// spaces/hyphens unified, invisible characters dropped (empty string).
pub fn normalize_char(c: char, out: &mut String) {
    if let Some(s) = expand_ligature(c) {
        out.push_str(s);
        return;
    }
    match c {
        // soft hyphen, zero-width space/joiners, BOM, replacement char from broken fonts
        '\u{00AD}' | '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}' => {}
        '\u{00A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => out.push(' '),
        '\u{2010}' | '\u{2011}' => out.push('-'),
        '\u{0000}'..='\u{0008}' | '\u{000B}' | '\u{000C}' | '\u{000E}'..='\u{001F}' => {}
        _ => out.push(c),
    }
}

/// Ligatures expanded, odd spaces/hyphens unified, invisible characters dropped.
pub fn normalize_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        normalize_char(c, &mut out);
    }
    out
}

/// Is `c` a hyphen that may end a line in the middle of a word?
fn is_line_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{00AD}')
}

/// Join lines of running text: a line ending in a hyphen directly followed by a
/// lowercase letter is joined without the hyphen ("retrie-" + "val" → "retrieval");
/// other lines are joined with a single space. Empty lines become paragraph breaks.
pub fn join_lines<S: AsRef<str>>(lines: &[S]) -> String {
    let mut out = String::new();
    let mut pending_break = false;
    for line in lines {
        let line = line.as_ref().trim();
        if line.is_empty() {
            if !out.is_empty() {
                pending_break = true;
            }
            continue;
        }
        if out.is_empty() {
            out.push_str(line);
            continue;
        }
        if pending_break {
            out.push('\n');
            out.push_str(line);
            pending_break = false;
            continue;
        }
        let joins = out.chars().last().is_some_and(is_line_hyphen)
            && out.chars().rev().nth(1).is_some_and(char::is_alphabetic)
            && line.chars().next().is_some_and(char::is_lowercase);
        if joins {
            out.pop();
        } else {
            out.push(' ');
        }
        out.push_str(line);
    }
    out
}

/// Collapse runs of whitespace into single spaces and trim.
pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ligatures_and_invisibles() {
        assert_eq!(normalize_text("e\u{FB03}cient \u{FB01}ne-tuning of \u{FB02}ows"), "efficient fine-tuning of flows");
        assert_eq!(normalize_text("non\u{00AD}parametric\u{00A0}memory"), "nonparametric memory");
        assert_eq!(normalize_text("pre\u{2010}trained\u{200B}"), "pre-trained");
    }

    #[test]
    fn hyphenated_line_breaks_join() {
        assert_eq!(
            join_lines(&["Retrieval-augmented gener-", "ation models combine para-", "metric memory"]),
            "Retrieval-augmented generation models combine parametric memory"
        );
        // A real hyphenated compound split before an uppercase word keeps its hyphen and a space.
        assert_eq!(join_lines(&["the Self-", "RAG model"]), "the Self- RAG model");
        // Number ranges are not joined.
        assert_eq!(join_lines(&["pages 10-", "20"]), "pages 10- 20");
        assert_eq!(join_lines(&["One.", "", "Two."]), "One.\nTwo.");
    }
}
