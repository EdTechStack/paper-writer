//! Cite key generation and validation (Issue 3 §1.2; owner: slice `library`).
//! Pattern tokens: `{author}` (first author's family name, lowercased, ASCII-folded:
//! ü→u, ß→ss), `{year}`, `{shorttitle}` (prefix before ":" if ≤ 12 chars, else a
//! parenthesized acronym, else the first significant word). Collisions append b, c, …
//! Imported keys (BibTeX/Zotero/Better BibTeX) are kept as-is; this module only makes
//! keys for papers without one.

use crate::model::Author;

pub const DEFAULT_PATTERN: &str = "{author}{year}{shorttitle}";

/// Longest title prefix before ":" that counts as a short name ("Quarry:", "Tessera:").
const SHORT_NAME_MAX: usize = 12;

/// Words skipped by `{shorttitle}` rule (c).
const STOP_WORDS: &[&str] = &[
    "a", "an", "the", "on", "of", "for", "to", "in", "and", "with", "via", "is", "are", "how", "what", "when",
    "towards", "from", "by",
];

/// What the generator looks at.
#[derive(Debug, Clone, Default)]
pub struct CitekeyInput<'a> {
    pub authors: &'a [Author],
    pub year: Option<i32>,
    pub title: &'a str,
}

/// Generate a key for `input` with `pattern`; `taken(key)` reports collisions.
pub fn generate(pattern: &str, input: &CitekeyInput<'_>, taken: &dyn Fn(&str) -> bool) -> String {
    let base = expand(if pattern.trim().is_empty() { DEFAULT_PATTERN } else { pattern }, input);
    let base = if is_valid(&base) { base } else { "paper".to_string() };
    disambiguate(&base, taken)
}

/// The pattern applied without collision handling (Settings › Citations live example).
pub fn expand(pattern: &str, input: &CitekeyInput<'_>) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.push_str(&literal(&rest[..open]));
        let Some(close) = rest[open..].find('}') else {
            rest = &rest[open..];
            break;
        };
        let token = &rest[open + 1..open + close];
        out.push_str(&match token.to_ascii_lowercase().as_str() {
            "author" | "auth" => author_part(input.authors),
            "year" => input.year.map(|y| y.to_string()).unwrap_or_default(),
            "shorttitle" | "title" => shorttitle(input.title),
            _ => String::new(),
        });
        rest = &rest[open + close + 1..];
    }
    out.push_str(&literal(rest));
    out
}

fn literal(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')).collect()
}

/// `base`, else `base` + b, c, … z, then `base` + 2, 3, …
pub fn disambiguate(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    for c in b'b'..=b'z' {
        let k = format!("{base}{}", c as char);
        if !taken(&k) {
            return k;
        }
    }
    (2u32..).map(|n| format!("{base}{n}")).find(|k| !taken(k)).expect("unbounded")
}

fn author_part(authors: &[Author]) -> String {
    let Some(first) = authors.first() else { return "anon".into() };
    let folded: String = fold(&first.family).chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if folded.is_empty() { "anon".into() } else { folded.to_ascii_lowercase() }
}

/// `{shorttitle}`: (a) short name before ":", (b) parenthesized acronym, (c) first
/// significant word. Lowercase ASCII letters/digits only.
pub fn shorttitle(title: &str) -> String {
    let title = title.replace(['{', '}'], "");
    let title = title.trim();
    // (a) "Quarry: …", "Tessera: …"
    if let Some((prefix, _)) = title.split_once(':') {
        let prefix = prefix.trim();
        if !prefix.is_empty() && prefix.chars().count() <= SHORT_NAME_MAX {
            let k = squash(prefix);
            if !k.is_empty() {
                return k;
            }
        }
    }
    // (b) "… Retrieval-Grounded Generation (RAG) …"
    let mut rest = title;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else { break };
        let inner = after[..close].trim();
        if is_acronym(inner) {
            return squash(inner);
        }
        rest = &after[close + 1..];
    }
    // (c) first word that is not a stop word.
    for word in title.split(|c: char| c.is_whitespace() || c == '/' || c == '—' || c == '–') {
        let k = squash(word);
        if !k.is_empty() && !STOP_WORDS.contains(&k.as_str()) {
            return k;
        }
    }
    String::new()
}

/// "RAG", "BM25", "QuillQA", "TeSSA": ≤ 12 chars, no spaces, ≥ 2 capitals.
fn is_acronym(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= SHORT_NAME_MAX
        && !s.contains(char::is_whitespace)
        && s.chars().all(|c| c.is_alphanumeric() || c == '-')
        && s.chars().filter(|c| c.is_uppercase()).count() >= 2
}

/// Folded, lowercased, letters and digits only ("Quill-QA" → "quillqa").
fn squash(s: &str) -> String {
    fold(s).chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// ASCII folding for keys: ü→u, ß→ss, é→e, ø→o, æ→ae, ł→l, …; other non-ASCII dropped.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            out.push(c);
            continue;
        }
        let r: &str = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
            'æ' => "ae",
            'Æ' => "AE",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' => "C",
            'ď' | 'đ' | 'ð' => "d",
            'Ď' | 'Đ' | 'Ð' => "D",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' => "E",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' => "G",
            'ĥ' | 'ħ' => "h",
            'Ĥ' | 'Ħ' => "H",
            'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' => "I",
            'ĵ' => "j",
            'Ĵ' => "J",
            'ķ' => "k",
            'Ķ' => "K",
            'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
            'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' => "L",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'Ñ' | 'Ń' | 'Ņ' | 'Ň' => "N",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' => "O",
            'œ' => "oe",
            'Œ' => "OE",
            'ŕ' | 'ŗ' | 'ř' => "r",
            'Ŕ' | 'Ŗ' | 'Ř' => "R",
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
            'Ś' | 'Ŝ' | 'Ş' | 'Š' | 'Ș' => "S",
            'ß' => "ss",
            'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
            'Ţ' | 'Ť' | 'Ŧ' | 'Ț' => "T",
            'þ' => "th",
            'Þ' => "TH",
            'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' => "U",
            'ŵ' => "w",
            'Ŵ' => "W",
            'ý' | 'ÿ' | 'ŷ' => "y",
            'Ý' | 'Ÿ' | 'Ŷ' => "Y",
            'ź' | 'ż' | 'ž' => "z",
            'Ź' | 'Ż' | 'Ž' => "Z",
            '‐' | '‑' | '‒' | '–' | '—' => "-",
            _ => "",
        };
        out.push_str(r);
    }
    out
}

/// Charset `[A-Za-z0-9_:\-.]`, non-empty.
pub fn is_valid(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-' | '.'))
}

/// Why `key` is not acceptable (charset), for the 01C pencil / inspector.
pub fn invalid_reason(key: &str) -> Option<&'static str> {
    if key.is_empty() {
        Some("Enter a cite key")
    } else if !is_valid(key) {
        Some("Only letters, digits and _ : - .")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn au(family: &str) -> Vec<Author> {
        vec![Author { family: family.into(), given: Some("X".into()) }]
    }

    fn key(family: &str, year: i32, title: &str) -> String {
        let authors = au(family);
        generate(DEFAULT_PATTERN, &CitekeyInput { authors: &authors, year: Some(year), title }, &|_| false)
    }

    /// Every cite key in the designs / demo refs.bib. `generated = true`: the default
    /// pattern produces the design key; `false`: an imported key (kept as-is), listed with
    /// what the pattern would make instead.
    #[test]
    fn design_keys() {
        #[rustfmt::skip]
        let table: &[(&str, i32, &str, &str, bool)] = &[
            ("Bellweather", 2020, "Hidden Index Lookup during Language Model Pre-Training", "bellweather2020hidden", true),
            ("Corrigan", 2024, "Segment-Level Checking for Grounded Answer Generation", "corrigan2024segmentlevel", true),
            ("Falkner", 2021, "A Cross-Domain Benchmark for Zero-Shot Passage Ranking", "falkner2021crossdomain", true),
            ("Dahlgren", 2020, "Token-Level Matching for First-Stage Passage Ranking", "dahlgren2020tokenlevel", true),
            ("Ashcombe", 2017, "Layered Query-Key Networks for Sequence Transduction", "ashcombe2017layered", true),
            ("Grimshaw", 2023, "Budgeted provenance trails for code search", "grimshaw2023budgeted", true),
            ("Dunsmore", 2023, "External Interfaces Learned from Self-Labelled Text", "dunsmore2023external", true),
            ("Dagnino", 2023, "Few-Shot Question Answering with a Frozen Retriever", "dagnino2023fewshot", true),
            ("Abernathy", 2020, "Selecting Evidence before Writing Grounded Answers", "abernathy2020selecting", true),
            ("Ballard", 2020, "Two-Tower Models for Open-Domain Passage Search", "ballard2020twotower", true),
            ("Hargrove", 2021, "Evidence sets for low-resource search under tight latency budgets", "hargrove2021evidence", true),
            ("Cresswell", 2022, "Conditioning Text Generation on a Huge Document Store", "cresswell2022conditioning", true),
            ("Everhart", 2023, "Look-Ahead Evidence Selection during Generation", "everhart2023lookahead", true),
            ("Fairbanks", 2023, "When Stored Facts Fail on Rare Entities", "fairbanks2023stored", true),
            ("Fenwick", 2009, "Weighted Matching with Length Normalization for Search", "fenwick2009weighted", true),
            ("Ferraro", 2020, "Selecting coverage signals under tight latency budgets", "ferraro2020selecting", true),
            ("Galloway", 2019, "Cache maintenance for low-resource search", "galloway2019cache", true),
            ("Garrow", 2023, "How document collection maintenance affects open-domain question answering", "garrow2023document", true),
            ("Halloran", 2023, "Budgeted document summaries for multilingual search", "halloran2023budgeted", true),
        ];
        for (family, year, title, want, _) in table {
            assert_eq!(&key(family, *year, title), want, "{title}");
        }
        assert_eq!(table.iter().filter(|r| r.4).count(), 19);
    }

    #[test]
    fn parenthesized_acronym() {
        assert_eq!(
            key("Abernathy", 2020, "Retrieval-Grounded Generation (RAG) for Knowledge-Intensive Tasks"),
            "abernathy2020rag"
        );
        assert_eq!(key("Ballard", 2020, "Dense Passage Retrieval (Dune) for Open-Domain QA"), "ballard2020dense");
        // Parentheses that are not an acronym are skipped.
        assert_eq!(key("Smith", 2021, "Retrieval (revisited) at scale"), "smith2021retrieval");
    }

    #[test]
    fn folding_and_edge_cases() {
        assert_eq!(key("Brückner", 2020, "On Things"), "bruckner2020things");
        assert_eq!(key("Weiß", 2024, "Über Retrieval"), "weiss2024uber");
        assert_eq!(key("Rothwell", 2022, "The A of B"), "rothwell2022b");
        assert_eq!(key("van der Berg", 2019, "How to cite"), "vanderberg2019cite");
        assert_eq!(key("O'Neil", 2018, "Ćwiczenia"), "oneil2018cwiczenia");
        assert_eq!(key("Łukasiewicz", 1920, "—"), "lukasiewicz1920");
        // Long prefix before ":" is not a short name.
        assert_eq!(key("Doe", 2020, "A Very Long Name Indeed: Subtitle"), "doe2020very");
        // No author / year / title.
        let k = generate(DEFAULT_PATTERN, &CitekeyInput { authors: &[], year: None, title: "" }, &|_| false);
        assert_eq!(k, "anon");
        // Non-Latin family names fold to nothing → anon.
        let a = au("王");
        let k =
            generate(DEFAULT_PATTERN, &CitekeyInput { authors: &a, year: Some(2023), title: "Compass: x" }, &|_| false);
        assert_eq!(k, "anon2023compass");
    }

    #[test]
    fn collisions_append_letters() {
        let authors = au("Abernathy");
        let input = CitekeyInput { authors: &authors, year: Some(2020), title: "Retrieval: x" };
        let taken = |k: &str| matches!(k, "abernathy2020retrieval" | "abernathy2020retrievalb");
        assert_eq!(generate(DEFAULT_PATTERN, &input, &taken), "abernathy2020retrievalc");
        let all = |k: &str| {
            k == "abernathy2020retrieval"
                || (k.len() == "abernathy2020retrieval".len() + 1 && k.ends_with(|c: char| c.is_ascii_lowercase()))
        };
        assert_eq!(generate(DEFAULT_PATTERN, &input, &all), "abernathy2020retrieval2");
    }

    #[test]
    fn custom_patterns() {
        let authors = au("Abernathy");
        let input = CitekeyInput { authors: &authors, year: Some(2020), title: "Retrieval: x" };
        assert_eq!(expand("{author}_{year}", &input), "abernathy_2020");
        assert_eq!(expand("{shorttitle}:{year}", &input), "retrieval:2020");
        assert_eq!(expand("{Author}{year} (x)", &input), "abernathy2020x");
        assert_eq!(generate("", &input, &|_| false), "abernathy2020retrieval");
    }

    #[test]
    fn validation() {
        for ok in ["abernathy2020selecting", "a:b-c_d.e", "X1"] {
            assert!(is_valid(ok), "{ok}");
        }
        for bad in ["", "a b", "über", "a,b", "a@b", "a{b}"] {
            assert!(!is_valid(bad), "{bad}");
        }
        assert_eq!(invalid_reason("a b"), Some("Only letters, digits and _ : - ."));
    }
}
