//! File names that work on every system. A project is shared between Macs and Windows
//! computers, so a name that Windows refuses is never created anywhere.

use crate::{AppError, AppResult};

/// Device names Windows keeps for itself, with any extension (`aux.tex`).
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_lowercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix).is_some_and(|n| n.len() == 1 && n.bytes().all(|b| (b'1'..=b'9').contains(&b)))
    };
    matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

/// Refuse a new project path (`chapters/intro.typ`) with a part Windows can't store.
pub fn check_portable(path: &str) -> AppResult<()> {
    let bad = |name: &str| {
        name.ends_with(['.', ' '])
            || name.contains(['<', '>', ':', '"', '|', '?', '*', '\\'])
            || name.chars().any(char::is_control)
    };
    match path.split('/').find(|name| bad(name) || is_reserved(name)) {
        None => Ok(()),
        Some(name) if is_reserved(name) => {
            Err(AppError::invalid("Windows keeps this name for itself. Choose another one")
                .with_detail(name.to_string()))
        }
        Some(name) => Err(AppError::invalid("A name can't contain < > : \" | ? * \\ or end with a dot or space")
            .with_detail(name.to_string())),
    }
}

/// A generated name (slug) that is free to use: `aux` → `aux-1`.
pub fn portable_slug(slug: String) -> String {
    if is_reserved(&slug) { format!("{slug}-1") } else { slug }
}

/// File name (without extension) of the paper `key`. Cite keys may contain `:`, which
/// Windows can't store, so it is written as `%3A` (`%` is not allowed in a key).
pub fn key_to_stem(key: &str) -> String {
    let stem = key.replace(':', "%3A");
    match stem.chars().next() {
        Some(first) if is_reserved(&stem) => format!("%{:02X}{}", first as u32, &stem[1..]),
        _ => stem,
    }
}

/// The cite key of a file name written by [`key_to_stem`].
pub fn stem_to_key(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len());
    let mut rest = stem;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let code = rest.get(at + 1..at + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok()).filter(u8::is_ascii);
        match code {
            Some(code) => out.push(code as char),
            None => out.push_str(rest.get(at..at + 1).unwrap_or_default()),
        }
        rest = &rest[at + if code.is_some() { 3 } else { 1 }..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_names_windows_cannot_store() {
        for ok in ["main.typ", "chapters/01 Intro.typ", "Übersicht (2).png", "console.tex", "com10.tex", ".gitignore"]
        {
            assert!(check_portable(ok).is_ok(), "{ok}");
        }
        for bad in ["aux.tex", "chapters/CON", "nul.tar.gz", "Com1.typ", "What?.typ", "a:b.typ", "x.", "x ", "dir /a"] {
            assert!(check_portable(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn cite_keys_round_trip_through_file_names() {
        assert_eq!(key_to_stem("vaswani2017attention"), "vaswani2017attention");
        assert_eq!(key_to_stem("knuth:1984"), "knuth%3A1984");
        assert_eq!(key_to_stem("aux"), "%61ux");
        for key in ["a:b:c", "Con", "lpt1", "x.y-z_1", ":", "constant"] {
            let stem = key_to_stem(key);
            assert!(check_portable(&format!("{stem}.toml")).is_ok(), "{stem}");
            assert_eq!(stem_to_key(&stem), key);
        }
        assert_eq!(stem_to_key("100%"), "100%");
        assert_eq!(stem_to_key("%zzä"), "%zzä");
    }
}
