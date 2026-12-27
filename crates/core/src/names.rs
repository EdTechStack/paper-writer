//! File names that work on every system. A project is shared between Macs and Windows
//! computers, so a name that Windows refuses is never created anywhere.

use std::path::Path;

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

/// [`check_portable`] for a new file in the project at `root`. Folders that are there already
/// stay usable, whatever their name.
pub fn check_new(root: &Path, path: &str) -> AppResult<()> {
    let mut at = root.to_path_buf();
    for name in path.split('/') {
        at.push(name);
        // Windows never has such a folder, but answers "exists" for its device names.
        if cfg!(windows) || !at.exists() {
            check_portable(name)?;
        }
    }
    Ok(())
}

/// A name inside a zip that starts at a root or drive, or steps up with `..`. Read the same way on
/// every system: `Path` sees `C:\x` only on Windows, and does not call `/x` absolute there.
pub fn leaves_folder(name: &str) -> bool {
    let name = name.replace('\\', "/");
    name.starts_with('/') || name.as_bytes().get(1) == Some(&b':') || name.split('/').any(|part| part == "..")
}

/// A generated name (slug) that is free to use: `aux` → `aux-1`.
pub fn portable_slug(slug: String) -> String {
    if is_reserved(&slug) { format!("{slug}-1") } else { slug }
}

/// A file stem that works on every system: umlauts and accents are spelled
/// out (`Universität Bonn 2024` → `universitaet-bonn-2024`), every run of
/// other characters becomes one `-`. Empty or reserved names get a usable name.
pub fn safe_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c {
            'ä' | 'Ä' => out.push_str("ae"),
            'ö' | 'Ö' => out.push_str("oe"),
            'ü' | 'Ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => out.push_str("e"),
            'á' | 'à' | 'â' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Å' => out.push_str("a"),
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => out.push_str("i"),
            'ó' | 'ò' | 'ô' | 'õ' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ø' => out.push_str("o"),
            'ú' | 'ù' | 'û' | 'Ú' | 'Ù' | 'Û' => out.push_str("u"),
            'ç' | 'Ç' => out.push_str("c"),
            'ñ' | 'Ñ' => out.push_str("n"),
            'ý' | 'ÿ' | 'Ý' => out.push_str("y"),
            'ž' | 'Ž' => out.push_str("z"),
            'š' | 'Š' => out.push_str("s"),
            'č' | 'Č' => out.push_str("c"),
            'ł' | 'Ł' => out.push_str("l"),
            c if c.is_ascii_alphanumeric() => out.push(c.to_ascii_lowercase()),
            c if c.is_alphanumeric() => out.push_str(&format!("{:x}", c as u32)),
            _ => {
                if !out.ends_with('-') && !out.is_empty() {
                    out.push('-');
                }
            }
        }
    }
    let out = out.trim_matches('-').to_string();
    let out = if out.is_empty() { "style".to_string() } else { out };
    portable_slug(out)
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

/// Today's name of a paper file or paper note. Older versions wrote the cite key as it is
/// (`library/papers/knuth:1984.toml`), also in every commit of that time.
pub fn portable_paper_path(path: &str) -> String {
    let renamed = ["library/papers/", "notes/papers/"].into_iter().find_map(|dir| {
        let name = path.strip_prefix(dir)?;
        let (stem, ext) = [".toml", ".toml.bak", ".md"].into_iter().find_map(|e| Some((name.strip_suffix(e)?, e)))?;
        Some(format!("{dir}{}{ext}", key_to_stem(&stem_to_key(stem))))
    });
    renamed.unwrap_or_else(|| path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_names_that_leave_the_folder() {
        for bad in [
            "/a.tex",
            "\\a.tex",
            "\\\\server\\a.tex",
            "C:\\a.tex",
            "C:a.tex",
            "../a.tex",
            "a/../../b.tex",
            "a\\..\\b.tex",
        ] {
            assert!(leaves_folder(bad), "{bad}");
        }
        for good in ["a.tex", "chapters/a.tex", "a..b.tex", "...", "Kapitel/Übung.tex", "ü:b.tex"] {
            assert!(!leaves_folder(good), "{good}");
        }
    }

    #[test]
    fn a_new_file_may_go_into_an_old_folder() {
        let dir = tempfile::tempdir().unwrap();
        let old = if cfg!(windows) { "Part 1" } else { "Part 1: Theory" };
        std::fs::create_dir(dir.path().join(old)).unwrap();
        assert!(check_new(dir.path(), &format!("{old}/intro.typ")).is_ok());
        assert!(check_new(dir.path(), &format!("{old}/a:b.typ")).is_err());
        assert!(check_new(dir.path(), "Part 2: Method/intro.typ").is_err());
    }

    #[test]
    fn old_paper_files_have_a_name_of_today() {
        for (old, new) in [
            ("library/papers/knuth:1984.toml", "library/papers/knuth%3A1984.toml"),
            ("library/papers/knuth%3A1984.toml", "library/papers/knuth%3A1984.toml"),
            ("library/papers/aux.toml.bak", "library/papers/%61ux.toml.bak"),
            ("notes/papers/a:b.md", "notes/papers/a%3Ab.md"),
            ("library/papers/x.y.toml", "library/papers/x.y.toml"),
            ("chapters/a:b.typ", "chapters/a:b.typ"),
        ] {
            assert_eq!(portable_paper_path(old), new);
        }
    }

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
    fn safe_stems_spell_umlauts_and_replace_other_characters() {
        assert_eq!(safe_stem("Universität Bonn 2024"), "universitaet-bonn-2024");
        assert_eq!(safe_stem("Style.With Dots"), "style-with-dots");
        assert_eq!(safe_stem("Müller & Söhne — VL"), "mueller-soehne-vl");
        assert_eq!(safe_stem("  "), "style");
        assert_eq!(safe_stem("con"), "con-1");
        assert!(check_portable(&format!("{}.csl", safe_stem("x?:y"))).is_ok());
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
