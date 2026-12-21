//! `templates_match_university` (onboarding 11B chip, 00C default template):
//! case-insensitive alias matching with umlaut folding plus typo tolerance.

use crate::model::UniversityMatch;
use crate::package::TemplateManifest;

/// Words that carry no identity ("University of …").
const GENERIC: &[&str] = &[
    "university",
    "universitat",
    "universitaet",
    "universite",
    "universidad",
    "uni",
    "univ",
    "of",
    "the",
    "at",
    "in",
    "zu",
    "der",
    "die",
    "das",
    "de",
    "and",
];

/// Words naming a *different* kind of institution (e.g. "Münster University of
/// Applied Sciences" = FH Münster, which the template does not cover).
const EXCLUDE: &[&str] = &[
    "applied",
    "fachhochschule",
    "fh",
    "hochschule",
    "technical",
    "technische",
    "tu",
    "college",
    "school",
    "academy",
    "akademie",
    "kunstakademie",
    "musikhochschule",
];

/// Lowercase, fold umlauts/ß (incl. the `ue`/`ae`/`oe` spellings of the
/// distinctive words), turn punctuation into spaces.
pub fn normalize(s: &str) -> Vec<String> {
    let mut folded = String::with_capacity(s.len());
    for ch in s.to_lowercase().chars() {
        match ch {
            'ä' | 'á' | 'à' | 'â' => folded.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' => folded.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => folded.push('u'),
            'é' | 'è' | 'ê' => folded.push('e'),
            'ß' => folded.push_str("ss"),
            c if c.is_alphanumeric() => folded.push(c),
            _ => folded.push(' '),
        }
    }
    folded
        .split_whitespace()
        .map(|w| match w {
            "muenster" => "munster".to_string(),
            "westfaelische" => "westfalische".to_string(),
            "universitaet" => "universitat".to_string(),
            other => other.to_string(),
        })
        .collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn fuzzy_eq(input: &str, token: &str) -> bool {
    if input == token {
        return true;
    }
    let len = input.chars().count().min(token.chars().count());
    let allowed = if len >= 9 {
        2
    } else if len >= 5 {
        1
    } else {
        0
    };
    allowed > 0 && levenshtein(input, token) <= allowed
}

/// Generic word, tolerating typos in the long ones ("Univeristy").
fn is_generic(t: &str) -> bool {
    GENERIC.contains(&t) || (t.len() >= 6 && GENERIC.iter().any(|g| g.len() >= 6 && fuzzy_eq(t, g)))
}

/// Does `input` name the university described by `aliases`?
pub fn matches(input: &str, aliases: &[String]) -> bool {
    let tokens = normalize(input);
    if tokens.is_empty() || tokens.iter().any(|t| EXCLUDE.contains(&t.as_str())) {
        return false;
    }
    let distinctive: Vec<String> =
        aliases.iter().flat_map(|a| normalize(a)).filter(|t| !GENERIC.contains(&t.as_str())).collect();
    let specific: Vec<&String> = tokens.iter().filter(|t| !is_generic(t)).collect();
    !specific.is_empty() && specific.iter().all(|t| distinctive.iter().any(|d| fuzzy_eq(t, d)))
}

/// First template whose university aliases match.
pub fn match_in<'a>(input: &str, manifests: impl IntoIterator<Item = &'a TemplateManifest>) -> Option<UniversityMatch> {
    manifests.into_iter().find(|m| !m.universities.is_empty() && matches(input, &m.universities)).map(|m| {
        let university = m.university.clone().or_else(|| m.universities.first().cloned()).unwrap_or_default();
        UniversityMatch {
            template_id: m.id.clone(),
            label: m.match_label.clone().unwrap_or_else(|| format!("{} template available", m.name)),
            unofficial: m.unofficial,
            disclaimer: if m.unofficial { m.disclaimer.clone() } else { None },
            university,
        }
    })
}

/// Match against the first-party templates (embedded metadata; works offline
/// and before anything is installed).
pub fn match_university(input: &str) -> Option<UniversityMatch> {
    let manifests: Vec<TemplateManifest> =
        [crate::MUENSTER_ID].iter().filter_map(|id| crate::embedded::manifest(id).ok()).collect();
    match_in(input, &manifests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn munster_aliases_and_typos() {
        for yes in [
            "University of Münster",
            "university of munster",
            "Universität Münster",
            "Universitaet Muenster",
            "Uni Münster",
            "uni-muenster",
            "WWU",
            "WWU Münster",
            "Westfälische Wilhelms-Universität",
            "Münster",
            "  MÜNSTER university ",
            "Univeristy of Munster",
            "Münster Univerity",
            "University of Monster",
        ] {
            let m = match_university(yes).unwrap_or_else(|| panic!("{yes} should match"));
            assert_eq!(m.template_id, "uni-ms-thesis");
            assert_eq!(m.university, "University of Münster");
            assert_eq!(m.label, "Münster template available");
            assert!(m.unofficial);
            assert_eq!(
                m.disclaimer.as_deref(),
                Some(
                    "Community template, not endorsed by the University of Münster. Check your examination office's requirements."
                )
            );
        }
    }

    #[test]
    fn other_universities_do_not_match() {
        for no in [
            "",
            "University",
            "Technical University of Munich",
            "TU Munich",
            "LMU Munich",
            "Münster University of Applied Sciences",
            "FH Münster",
            "Westfälische Hochschule",
            "University of Mannheim",
            "Universität Münster und Bielefeld",
        ] {
            assert!(match_university(no).is_none(), "{no} should not match");
        }
    }
}
