//! DOI / arXiv id detection in PDF text (Issue 3 §2.2 step 2). Owner: slice `pdf`
//! (the `import` slice reuses these for pasted text).

use std::sync::LazyLock;

use regex::Regex;

static DOI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b10\.\d{4,9}/[-._;()/:A-Za-z0-9]+").unwrap());
/// `arXiv:9912.10000v4`, `arxiv.org/abs/9912.10000`, `arxiv.org/pdf/9912.10000v2.pdf`.
static ARXIV_NEW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:\barXiv:\s?|arxiv\.org/(?:abs|pdf)/)(\d{4}\.\d{4,5})(v\d+)?").unwrap());
/// Legacy ids need the `arXiv:` prefix or an arxiv.org URL (`cs/0112017`, `math.GT/0309136`).
static ARXIV_OLD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\barXiv:\s?|arxiv\.org/(?:abs|pdf)/)([a-z\-]+(?:\.[A-Z]{2})?/\d{7})(v\d+)?").unwrap()
});
/// A bare new-style id is accepted only when it is the whole input (a paste).
static ARXIV_BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}\.\d{4,5})(v\d+)?$").unwrap());

/// First DOI in `text` (`\b10\.\d{4,9}/[-._;()/:A-Za-z0-9]+`, trailing punctuation trimmed).
pub fn detect_doi(text: &str) -> Option<String> {
    DOI.find_iter(text).find_map(|m| {
        let doi = trim_doi(m.as_str());
        // At least one character after the slash.
        (doi.len() > doi.find('/')? + 1).then(|| doi.to_string())
    })
}

/// Trailing `.,;:` are sentence punctuation; a trailing `)` is kept only when balanced
/// (`10.1016/S0140-6736(20)30183-5` vs. "(see 10.1145/123)").
fn trim_doi(mut s: &str) -> &str {
    loop {
        let before = s;
        s = s.trim_end_matches(['.', ',', ';', ':', '/']);
        if s.ends_with(')') && s.matches('(').count() < s.matches(')').count() {
            s = &s[..s.len() - 1];
        }
        if s == before {
            return s;
        }
    }
}

/// First arXiv id in `text` (`arXiv:\s?(\d{4}\.\d{4,5})(v\d+)?` or legacy `[a-z\-]+/\d{7}`), version stripped.
pub fn detect_arxiv(text: &str) -> Option<String> {
    let new = ARXIV_NEW.captures(text).and_then(|c| Some((c.get(0)?.start(), c[1].to_string())));
    let old = ARXIV_OLD.captures(text).and_then(|c| Some((c.get(0)?.start(), c[1].to_string())));
    match (new, old) {
        (Some(a), Some(b)) => Some(if a.0 <= b.0 { a.1 } else { b.1 }),
        (Some(a), None) => Some(a.1),
        (None, Some(b)) => Some(b.1),
        (None, None) => ARXIV_BARE.captures(text.trim()).map(|c| c[1].to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dois() {
        let cases = [
            ("doi: 10.5555/2020.7777.", Some("10.5555/2020.7777")),
            ("https://doi.org/10.5555/2020.1211, and more", Some("10.5555/2020.1211")),
            ("10.1016/S0140-6736(20)30183-5", Some("10.1016/S0140-6736(20)30183-5")),
            ("(see 10.1145/123456)", Some("10.1145/123456")),
            ("DOI:10.48550/arXiv.9912.10000;", Some("10.48550/arXiv.9912.10000")),
            ("ISBN 978-3-16-148410-0", None),
            ("version 10.1/2", None),
            ("10.1234/", None),
        ];
        for (input, want) in cases {
            assert_eq!(detect_doi(input).as_deref(), want, "{input}");
        }
    }

    #[test]
    fn arxiv_ids() {
        let cases = [
            ("arXiv:9912.10000v4 [cs.CL] 12 Apr 2021", Some("9912.10000")),
            ("ARXIV: 9912.11370", Some("9912.11370")),
            ("https://arxiv.org/abs/9912.11370", Some("9912.11370")),
            ("https://arxiv.org/pdf/9912.10822v3.pdf", Some("9912.10822")),
            ("arXiv:cs/0112017v1", Some("cs/0112017")),
            ("arxiv.org/abs/math.GT/0309136", Some("math.GT/0309136")),
            ("  9912.10685v2 ", Some("9912.10685")),
            ("see 9912.10685 in the text", None),
            ("Table 1204.56789 shows", None),
            ("arXiv preprint", None),
            ("cs/0112017", None),
        ];
        for (input, want) in cases {
            assert_eq!(detect_arxiv(input).as_deref(), want, "{input}");
        }
    }

    #[test]
    fn first_match_wins() {
        assert_eq!(detect_arxiv("arXiv:cs/0112017 then arXiv:9912.10000").as_deref(), Some("cs/0112017"));
        assert_eq!(detect_doi("10.1000/a1 and 10.1000/b2").as_deref(), Some("10.1000/a1"));
    }
}
