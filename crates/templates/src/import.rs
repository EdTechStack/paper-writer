//! "Import template…" (00D, Issue 1 §6.3): turn a user's `.typ` file or folder
//! into a template package under `<components>/templates/<id>/<version>/`.
//!
//! - A folder with a `template.toml` is validated and copied as-is (it must
//!   export `thesis(..config)` from `lib.typ`, like our first-party packages).
//! - Otherwise we look for the template function the user wrote — the common
//!   Typst idiom `#let name(…, body) = …` used with `#show: name.with(…)` —
//!   and generate a small `lib.typ` adapter exporting `thesis(..config)` that
//!   forwards only the parameters that function accepts. `template.toml` and
//!   `typst.toml` are inferred.
//! - LaTeX (Issue 6b): a folder or zip with a `.cls`/`.sty` and an example
//!   `main.tex` becomes an `engine = "latex"` template whose `scaffold/` holds
//!   the original files. Zip-slip paths, symlinks and oversize archives are
//!   refused.

use std::io::Read;
use std::path::{Path, PathBuf};

use tw_core::project::{BibTool, EngineKind, LatexCompiler, ProjectKind};
use tw_core::{AppError, AppResult, product};

use crate::package::{ChapterSpec, Field, FieldTarget, LatexTemplate, ScaffoldSpec, TemplateManifest};
use crate::registry::template_dir;
use crate::{LATEX_TEMPLATE_IDS, MUENSTER_ID, PLAIN_REPORT_ID, TYPST_BLANK_ID};

/// Version given to imported templates (re-importing replaces it).
pub const IMPORTED_VERSION: &str = "1.0.0";
/// Sub-folder holding the user's original files inside the package.
const SRC_DIR: &str = "src";
/// LaTeX files imported into `scaffold/`.
const LATEX_SRC_DIR: &str = "scaffold";
/// Zip limits (Issue 6b §10): unpacked bytes, entries, one file.
const MAX_UNPACKED: u64 = 2_000_000_000;
const MAX_ENTRIES: usize = 20_000;
const MAX_FILE: u64 = 200_000_000;

/// Result of a successful import.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub id: String,
    pub version: String,
    pub name: String,
    pub dir: PathBuf,
}

pub fn import(components_dir: &Path, source: &Path) -> AppResult<Imported> {
    // Picking a package's `lib.typ` / `template.typ` / `template.toml` means "this folder"
    // (keeps its assets); a `.cls`/`.sty`/`.tex` likewise means its folder.
    let folder_of_entry = source
        .file_name()
        .is_some_and(|n| {
            matches!(n.to_str(), Some("lib.typ" | "template.typ" | "template.toml"))
                || matches!(ext(source).as_deref(), Some("cls" | "sty" | "tex"))
        })
        .then(|| source.parent())
        .flatten();
    let source = folder_of_entry.unwrap_or(source);
    let meta = std::fs::metadata(source)
        .map_err(|e| AppError::not_found("Couldn't read the template").with_detail(e.to_string()))?;
    if meta.is_file() && ext(source).as_deref() == Some("zip") {
        return import_zip(components_dir, source);
    }
    if meta.is_file() {
        match ext(source).as_deref() {
            Some("typ") => {}
            _ => {
                return Err(AppError::invalid(
                    "Choose a Typst template (.typ file or folder) or a LaTeX template zip.",
                ));
            }
        }
    }
    if meta.is_dir() && source.join("template.toml").is_file() {
        return import_package(components_dir, source);
    }
    // A Typst template folder may keep the LaTeX original (`thesis.cls`) for reference:
    // only folders without any `.typ` file take the LaTeX path.
    let has_typ =
        meta.is_dir() && std::fs::read_dir(source)?.flatten().any(|e| ext(&e.path()).as_deref() == Some("typ"));
    if meta.is_dir()
        && !has_typ
        && (is_latex_folder(source) || has_latex_class(source) || find_latex_main(source).is_some())
    {
        return import_latex(components_dir, source, None);
    }

    let (root, entry) = if meta.is_file() {
        (source.parent().unwrap_or(Path::new(".")).to_path_buf(), source.to_path_buf())
    } else {
        (source.to_path_buf(), find_entry(source)?)
    };
    let text = std::fs::read_to_string(&entry)
        .map_err(|e| AppError::invalid("The template isn't readable text").with_detail(e.to_string()))?;
    let func = find_template_fn(&text).ok_or_else(|| {
        AppError::invalid("No template function found")
            .with_detail("Expected something like `#let template(title: none, body) = { … }`.".to_string())
    })?;

    let name = display_name(source);
    let id = unique_id(&slugify(&name));
    let dir = template_dir(components_dir, &id, IMPORTED_VERSION);
    let staging = dir.with_extension("importing");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(staging.join(SRC_DIR))?;

    // Copy the user's files (a single file, or the whole folder minus junk).
    if meta.is_file() {
        std::fs::copy(&entry, staging.join(SRC_DIR).join(entry.file_name().unwrap_or_default()))?;
    } else {
        copy_dir(&root, &staging.join(SRC_DIR))?;
    }
    let rel_entry = entry.strip_prefix(&root).unwrap_or(&entry).to_string_lossy().replace('\\', "/");

    std::fs::write(staging.join("lib.typ"), adapter_lib(&rel_entry, &func))?;
    std::fs::write(staging.join("typst.toml"), typst_toml(&id, &name))?;
    let manifest = inferred_manifest(&id, &name);
    std::fs::write(staging.join("template.toml"), toml::to_string_pretty(&manifest)?)?;

    let _ = std::fs::remove_dir_all(&dir);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    tw_core::fsutil::rename(&staging, &dir)?;
    Ok(Imported { id, version: IMPORTED_VERSION.into(), name, dir })
}

/// LaTeX template: a folder with a `.cls`/`.sty` and an example main file.
fn import_latex(components_dir: &Path, source: &Path, name_hint: Option<&str>) -> AppResult<Imported> {
    let main = find_latex_main(source).ok_or_else(|| {
        AppError::invalid("This folder has no .cls or .sty file and no main.tex.")
            .with_detail(source.display().to_string())
    })?;
    if !has_latex_class(source) {
        return Err(AppError::invalid("This folder has no .cls or .sty file and no main.tex.")
            .with_detail(source.display().to_string()));
    }
    let files = latex_source_files(source)?;
    let name = name_hint.map(pretty_name).unwrap_or_else(|| display_name(source));
    let id = unique_id(&slugify(&name));
    let dir = template_dir(components_dir, &id, IMPORTED_VERSION);
    let staging = dir.with_extension("importing");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(staging.join(LATEX_SRC_DIR))?;
    for rel in &files {
        let from = source.join(rel);
        let to = staging.join(LATEX_SRC_DIR).join(rel);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&from, &to)?;
    }
    if source.join("preview.png").is_file() {
        std::fs::copy(source.join("preview.png"), staging.join("preview.png"))?;
    }

    let main_rel = main.to_string_lossy().replace('\\', "/");
    let manifest = latex_manifest(&id, &name, &main_rel, &files, source)?;
    std::fs::write(staging.join("template.toml"), toml::to_string_pretty(&manifest)?)?;

    let _ = std::fs::remove_dir_all(&dir);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    tw_core::fsutil::rename(&staging, &dir)?;
    Ok(Imported { id, version: IMPORTED_VERSION.into(), name, dir })
}

fn latex_manifest(id: &str, name: &str, main: &str, files: &[PathBuf], source: &Path) -> AppResult<TemplateManifest> {
    let main_text = std::fs::read_to_string(source.join(main)).unwrap_or_default();
    let classes = files.iter().any(|p| matches!(ext(p).as_deref(), Some("cls" | "sty")));
    if !classes {
        return Err(AppError::invalid("This folder has no .cls or .sty file and no main.tex."));
    }
    let mut m = inferred_manifest(id, name);
    m.engine = EngineKind::Latex;
    m.badge = Some("Imported".into());
    m.badge_mono = false;
    m.credit = Some("Imported template".into());
    m.fields = ["title", "author", "date"]
        .into_iter()
        .map(|key| Field {
            key: key.into(),
            label: match key {
                "title" => "Title",
                "author" => "Author",
                _ => "Date",
            }
            .into(),
            kind: if key == "date" { "date" } else { "text" }.into(),
            multiline: key == "title",
            icon: Some(
                match key {
                    "title" => "title",
                    "author" => "person",
                    _ => "calendar",
                }
                .into(),
            ),
            from_profile: (key == "author").then(|| "name".into()),
            options: vec![],
            optional: false,
            value: None,
            default: None,
            target: Some(FieldTarget { key: None, command: Some(key.into()) }),
        })
        .collect();
    m.latex = Some(LatexTemplate {
        main: main.into(),
        settings: "settings.tex".into(),
        compiler: Some(detect_latex_compiler(&main_text)),
        bibliography: Some(detect_bibliography(&main_text)),
        include: if main_text.contains("\\include{") { "include".into() } else { "input".into() },
        chapter_command: if main_text.contains("\\chapter") { "chapter".into() } else { "section".into() },
    });
    m.scaffold = ScaffoldSpec {
        files: files
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .filter(|p| p != main && p != "preview.png" && !p.starts_with("previews/"))
            .collect(),
        chapters: vec![],
    };
    Ok(m)
}

/// `% !TEX program`, else fontspec/unicode-math → LuaLaTeX, else pdfLaTeX.
fn detect_latex_compiler(main: &str) -> LatexCompiler {
    for line in main.lines().take(30) {
        let l = line.trim().to_lowercase();
        if let Some(rest) = l.strip_prefix("% !tex program") {
            let v = rest.trim_start_matches([' ', '=', ':']);
            if v.starts_with("xelatex") {
                return LatexCompiler::Xelatex;
            }
            if v.starts_with("lualatex") {
                return LatexCompiler::Lualatex;
            }
            if v.starts_with("pdflatex") {
                return LatexCompiler::Pdflatex;
            }
        }
    }
    if main.contains("fontspec") || main.contains("unicode-math") {
        LatexCompiler::Lualatex
    } else {
        LatexCompiler::Pdflatex
    }
}

fn detect_bibliography(main: &str) -> BibTool {
    if main.contains("biblatex") {
        if main.contains("backend=bibtex") { BibTool::Bibtex } else { BibTool::Biber }
    } else if main.contains("\\bibliography{") {
        BibTool::Bibtex
    } else {
        BibTool::None
    }
}

/// Root-level example main, else `thesis.tex`, else the only `.tex` with a document class.
fn find_latex_main(dir: &Path) -> Option<PathBuf> {
    for name in ["main.tex", "thesis.tex"] {
        if dir.join(name).is_file() {
            return Some(PathBuf::from(name));
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    walk_files(dir, &mut |rel| {
        if ext(rel).as_deref() == Some("tex")
            && std::fs::read_to_string(dir.join(rel))
                .is_ok_and(|t| t.contains("\\documentclass") && t.contains("\\begin{document}"))
        {
            candidates.push(rel.to_path_buf());
        }
    });
    candidates.sort();
    candidates.into_iter().next()
}

fn has_latex_class(dir: &Path) -> bool {
    let mut found = false;
    walk_files(dir, &mut |rel| {
        found |= matches!(ext(rel).as_deref(), Some("cls" | "sty"));
    });
    found
}

fn is_latex_folder(dir: &Path) -> bool {
    find_latex_main(dir).is_some() && has_latex_class(dir)
}

/// Project files copied into the template's `scaffold/` (no caches, VCS or build output).
fn latex_source_files(dir: &Path) -> AppResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    walk_files(dir, &mut |rel| {
        let first = rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("");
        if matches!(first, ".git" | ".thesis" | "exports" | "node_modules" | "target" | "__MACOSX") {
            return;
        }
        let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == ".DS_Store" {
            return;
        }
        out.push(rel.to_path_buf());
    });
    out.sort();
    Ok(out)
}

fn walk_files(dir: &Path, visit: &mut impl FnMut(&Path)) {
    let mut stack = vec![PathBuf::new()];
    while let Some(rel_dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir.join(&rel_dir)) else { continue };
        for e in entries.flatten() {
            let name = e.file_name();
            let name_str = name.to_string_lossy();
            let rel = rel_dir.join(&name);
            if name_str.starts_with('.') || matches!(name_str.as_ref(), "node_modules" | "target" | "__MACOSX") {
                continue;
            }
            let Ok(ty) = e.file_type() else { continue };
            if ty.is_dir() {
                stack.push(rel);
            } else if ty.is_file() {
                visit(&rel);
            }
        }
    }
}

/// Zip import: safe unpack, flatten one top folder, then the LaTeX path.
fn import_zip(components_dir: &Path, zip_path: &Path) -> AppResult<Imported> {
    let tmp =
        tempfile::tempdir().map_err(|e| AppError::internal("Couldn't unpack the zip").with_detail(e.to_string()))?;
    unpack_zip(zip_path, tmp.path())?;
    let top = single_top_dir(tmp.path());
    let (root, hint) = match &top {
        Some(dir) => (tmp.path().join(dir), None),
        None => (tmp.path().to_path_buf(), zip_path.file_stem().and_then(|s| s.to_str())),
    };
    if !is_latex_folder(&root) {
        return Err(AppError::invalid("This folder has no .cls or .sty file and no main.tex."));
    }
    import_latex(components_dir, &root, hint)
}

fn single_top_dir(dir: &Path) -> Option<String> {
    let mut dirs = Vec::new();
    let mut files = 0;
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "__MACOSX" {
            continue;
        }
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            dirs.push(name);
        } else {
            files += 1;
        }
    }
    (files == 0 && dirs.len() == 1).then(|| dirs.remove(0))
}

fn unpack_zip(path: &Path, dest: &Path) -> AppResult<()> {
    let file = std::fs::File::open(path)
        .map_err(|e| AppError::not_found("Couldn't read the zip").with_detail(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| AppError::invalid("That file is not a zip archive").with_detail(e.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(AppError::invalid("The zip has too many files"));
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index_with_options(i, zip::ZipReadOptions::new().enforce_header_consistency(true))
            .map_err(|e| AppError::invalid("Couldn't unpack the zip").with_detail(e.to_string()))?;
        let name = entry.name().map_err(|e| AppError::invalid("Couldn't unpack the zip").with_detail(e.to_string()))?;
        if tw_core::names::leaves_folder(&name) {
            return Err(AppError::invalid("The zip contains an unsafe path"));
        }
        let Some(rel) = entry.enclosed_name() else {
            return Err(AppError::invalid("The zip contains an unsafe path"));
        };
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(AppError::invalid("The zip contains a symlink"));
        }
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if entry.size() > MAX_FILE {
            return Err(AppError::invalid("A file in the zip is too large"));
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut to = std::fs::File::create(&out)?;
        let copied = std::io::copy(&mut (&mut entry).take(MAX_FILE + 1), &mut to)?;
        if copied > MAX_FILE {
            return Err(AppError::invalid("A file in the zip is too large"));
        }
        total = total.saturating_add(copied);
        if total > MAX_UNPACKED {
            return Err(AppError::invalid("The zip is too large"));
        }
    }
    Ok(())
}

/// A ready-made package (has `template.toml`): validate and copy.
fn import_package(components_dir: &Path, source: &Path) -> AppResult<Imported> {
    let manifest = TemplateManifest::parse(&std::fs::read_to_string(source.join("template.toml"))?)?;
    if manifest.id == MUENSTER_ID || manifest.id == PLAIN_REPORT_ID || manifest.id == TYPST_BLANK_ID {
        return Err(AppError::conflict(format!("“{}” is a built-in template id", manifest.id)));
    }
    let lib = std::fs::read_to_string(source.join("lib.typ"))
        .map_err(|_| AppError::invalid("The template package has no lib.typ"))?;
    if !lib.contains("thesis") {
        return Err(AppError::invalid("lib.typ must export a `thesis(..config)` function"));
    }
    if !source.join("typst.toml").is_file() {
        return Err(AppError::invalid("The template package has no typst.toml"));
    }
    let dir = template_dir(components_dir, &manifest.id, &manifest.version);
    let staging = dir.with_extension("importing");
    let _ = std::fs::remove_dir_all(&staging);
    copy_dir(source, &staging)?;
    let _ = std::fs::remove_dir_all(&dir);
    tw_core::fsutil::rename(&staging, &dir)?;
    Ok(Imported { id: manifest.id.clone(), version: manifest.version.clone(), name: manifest.name, dir })
}

/// The template function: `#let <name>(<params>) =` whose last positional
/// parameter is the document body.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateFn {
    pub name: String,
    /// Named parameters (without the body), e.g. `title`, `authors`.
    pub named: Vec<String>,
}

pub fn find_template_fn(src: &str) -> Option<TemplateFn> {
    let mut best: Option<TemplateFn> = None;
    let mut rest = src;
    while let Some(i) = rest.find("#let ") {
        rest = &rest[i + 5..];
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
        let after = rest[name.len()..].trim_start();
        let Some(params_src) = after.strip_prefix('(').and_then(balanced_params) else { continue };
        let params = split_params(params_src);
        let positional: Vec<&str> = params.iter().filter(|p| !p.contains(':')).map(|p| p.trim()).collect();
        let body_like = positional.last().is_some_and(|p| matches!(*p, "body" | "doc" | "content" | "it"));
        if name.is_empty() || !body_like {
            continue;
        }
        let named = params
            .iter()
            .filter_map(|p| p.split_once(':').map(|(k, _)| k.trim().trim_start_matches("..").to_string()))
            .filter(|k| !k.is_empty())
            .collect();
        let candidate = TemplateFn { name, named };
        // Prefer conventional names when a file defines several helpers.
        let preferred = |n: &str| matches!(n, "template" | "project" | "conf" | "thesis" | "report" | "paper");
        if best.is_none() || (preferred(&candidate.name) && !best.as_ref().is_some_and(|b| preferred(&b.name))) {
            best = Some(candidate);
        }
    }
    best
}

/// Contents of the parentheses starting right after `(`, or `None` if unbalanced.
fn balanced_params(s: &str) -> Option<&str> {
    let mut depth = 1usize;
    let mut in_str = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '(' | '[' | '{' if !in_str => depth += 1,
            ')' | ']' | '}' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[..i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split a parameter list on top-level commas.
fn split_params(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut in_str) = (Vec::new(), String::new(), 0i32, false);
    for c in s.chars() {
        match c {
            '"' => in_str = !in_str,
            '(' | '[' | '{' if !in_str => depth += 1,
            ')' | ']' | '}' if !in_str => depth -= 1,
            ',' if depth == 0 && !in_str => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// `lib.typ` exporting `thesis(..config)`: forwards the config keys the user's
/// function declares (title, author(s), date, …) and applies it to the document.
fn adapter_lib(rel_entry: &str, f: &TemplateFn) -> String {
    let keys = f.named.iter().map(|k| format!("{:?}", k)).collect::<Vec<_>>().join(", ");
    let keys = if f.named.len() == 1 { format!("{keys},") } else { keys };
    format!(
        r#"// Generated by {product} when this template was imported.
// The original files are in `src/`; edit them, not this adapter.
#import "{SRC_DIR}/{rel_entry}": {name} as user-template

// Config keys the original template accepts.
#let accepted = ({keys})
// A few common aliases between our form fields and template parameters.
#let aliases = (authors: "author", author: "authors", date: "submission")

#let thesis(..config) = doc => {{
  let c = config.named()
  let args = (:)
  for key in accepted {{
    if key in c {{
      args.insert(key, c.at(key))
    }} else if key in aliases and aliases.at(key) in c {{
      let v = c.at(aliases.at(key))
      args.insert(key, if key == "authors" and type(v) == str {{ (v,) }} else {{ v }})
    }}
  }}
  user-template(..args, doc)
}}
"#,
        product = product::NAME,
        name = f.name
    )
}

fn typst_toml(id: &str, name: &str) -> String {
    format!(
        "[package]\nname = {id:?}\nversion = {IMPORTED_VERSION:?}\nentrypoint = \"lib.typ\"\nauthors = [\"Imported\"]\ndescription = {:?}\n",
        format!("{name} (imported into {})", product::NAME)
    )
}

fn inferred_manifest(id: &str, name: &str) -> TemplateManifest {
    let mut m = crate::embedded::manifest(PLAIN_REPORT_ID).expect("embedded plain report manifest");
    m.id = id.into();
    m.version = IMPORTED_VERSION.into();
    m.name = name.into();
    m.builtin = false;
    m.unofficial = false;
    m.credit = Some("Imported template".into());
    m.disclaimer = None;
    m.university = None;
    m.universities = vec![];
    m.match_label = None;
    m.kinds = ProjectKind::ALL.to_vec();
    m.badge = Some("Imported".into());
    m.variants = vec![];
    m.fields.retain(|f| matches!(f.key.as_str(), "title" | "author" | "submission"));
    m.front_matter = vec![];
    m.typography = None;
    m.rules = None;
    m.scaffold = ScaffoldSpec {
        files: vec![],
        chapters: vec![ChapterSpec {
            file: "chapters/01-introduction.typ".into(),
            title: [("en".to_string(), "Introduction".to_string()), ("de".to_string(), "Einleitung".to_string())]
                .into(),
            target_words: None,
            variants: vec![],
        }],
    };
    m
}

/// Entry file of a folder: `lib.typ`, `template.typ`, `main.typ`, or the only `.typ`.
fn find_entry(dir: &Path) -> AppResult<PathBuf> {
    for name in ["lib.typ", "template.typ", "main.typ"] {
        let p = dir.join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    let typ: Vec<PathBuf> =
        std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| ext(p).as_deref() == Some("typ")).collect();
    match typ.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(AppError::invalid("This folder contains no .typ file")),
        _ => Err(AppError::invalid("Several .typ files: name the entry lib.typ or template.typ")),
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let name = e.file_name();
        let n = name.to_string_lossy();
        if n.starts_with('.') || n == "node_modules" || n == "target" {
            continue;
        }
        let src = e.path();
        if src.is_dir() {
            copy_dir(&src, &to.join(&name))?;
        } else {
            std::fs::copy(&src, to.join(&name))?;
        }
    }
    Ok(())
}

fn ext(p: &Path) -> Option<String> {
    p.extension().map(|e| e.to_string_lossy().to_lowercase())
}

fn display_name(source: &Path) -> String {
    let stem = if source.is_dir() { source.file_name() } else { source.file_stem() };
    let raw = stem.map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Imported template".into());
    let raw = if matches!(raw.as_str(), "lib" | "template" | "main") {
        source.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or(raw)
    } else {
        raw
    };
    pretty_name(&raw)
}

fn pretty_name(raw: &str) -> String {
    let words: Vec<String> = raw
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect();
    if words.is_empty() { "Imported template".into() } else { words.join(" ") }
}

fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => out.push(c),
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            _ => {}
        }
    }
    let s = out.trim_end_matches('-').to_string();
    if s.is_empty() { "imported-template".into() } else { tw_core::names::portable_slug(s) }
}

/// Imported ids never shadow first-party templates.
fn unique_id(slug: &str) -> String {
    if slug == MUENSTER_ID || slug == PLAIN_REPORT_ID || slug == TYPST_BLANK_ID || LATEX_TEMPLATE_IDS.contains(&slug) {
        format!("{slug}-imported")
    } else {
        slug.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHARGED_IEEE_LIKE: &str = r#"
#let helper(x) = x * 2
#let ieee(
  title: [Paper Title],
  authors: (),
  abstract: none,
  index-terms: (),
  paper-size: "us-letter",
  bibliography: none,
  body
) = {
  set document(title: title)
  body
}
"#;

    #[test]
    fn finds_the_template_function_and_its_named_params() {
        let f = find_template_fn(CHARGED_IEEE_LIKE).unwrap();
        assert_eq!(f.name, "ieee");
        assert_eq!(f.named, ["title", "authors", "abstract", "index-terms", "paper-size", "bibliography"]);
        assert!(find_template_fn("#let f(x) = x").is_none());
        assert!(find_template_fn("#set page(margin: 2cm)").is_none());
    }

    #[test]
    fn prefers_conventional_names() {
        let src = "#let box-it(it) = it\n#let project(title: \"\", body) = body\n";
        assert_eq!(find_template_fn(src).unwrap().name, "project");
    }

    #[test]
    fn a_typst_folder_keeping_its_latex_original_imports_as_typst() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("uni-template");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("template.typ"), CHARGED_IEEE_LIKE).unwrap();
        std::fs::write(src.join("thesis.cls"), "\\NeedsTeXFormat{LaTeX2e}\n\\ProvidesClass{thesis}\n").unwrap();
        let imp = import(&tmp.path().join("components"), &src).unwrap();
        assert!(imp.dir.join("lib.typ").is_file(), "imported as Typst");
    }

    #[test]
    fn imports_a_single_typ_file() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("my-lab-report.typ");
        std::fs::write(&src, CHARGED_IEEE_LIKE).unwrap();
        let comps = tmp.path().join("components");
        let imp = import(&comps, &src).unwrap();
        assert_eq!(imp.id, "my-lab-report");
        assert_eq!(imp.name, "My Lab Report");
        let lib = std::fs::read_to_string(imp.dir.join("lib.typ")).unwrap();
        assert!(lib.contains(r#"#import "src/my-lab-report.typ": ieee as user-template"#), "{lib}");
        assert!(lib.contains("\"authors\""));
        let m = TemplateManifest::parse(&std::fs::read_to_string(imp.dir.join("template.toml")).unwrap()).unwrap();
        assert_eq!(m.id, "my-lab-report");
        assert_eq!(m.badge.as_deref(), Some("Imported"));
        // Shows up in the gallery.
        let list = crate::registry::list(&comps, &Default::default());
        assert!(list.iter().any(|t| t.id == "my-lab-report" && t.installed));
    }

    #[test]
    fn imported_latex_template_scaffolds_and_compiles() {
        use tw_core::process::tool;
        use tw_core::profile::{Degree, Profile};
        use tw_core::project::{CreateProjectParams, Language};

        let Some(bin) = std::env::var_os("TW_TEX_ROOT").map(PathBuf::from).and_then(|root| {
            std::fs::read_dir(root.join("bin"))
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| tool(p, "pdflatex").is_file())
        }) else {
            eprintln!("skipped: set TW_TEX_ROOT (TeX Live with pdflatex)");
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let src = tmp.path().join("seminar-style");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("main.tex"),
            "\\documentclass{article}\n\\title{Example}\n\\author{Imported}\n\\begin{document}\n\
             \\maketitle\n\\section{One}\nText.\n\\end{document}\n",
        )
        .unwrap();
        std::fs::write(src.join("seminar.sty"), "% seminar style\n").unwrap();
        let imported = import(&comps, &src).unwrap();
        let scaffold = crate::scaffold_project(&crate::ScaffoldRequest {
            params: CreateProjectParams {
                title: "Example".into(),
                kind: ProjectKind::Paper,
                engine: EngineKind::Latex,
                template_id: imported.id.clone(),
                template_variant: None,
                field: None,
                due: None,
                language: Language::En,
                location: None,
                github: None,
                citation_style: None,
                body_font: None,
                body_size: None,
                parts: None,
                page_limit: None,
                abstract_languages: None,
            },
            profile: Profile { name: Some("Lena Hoffmann".into()), degree: Some(Degree::Master), ..Default::default() },
            components_dir: comps,
            citation_style: None,
            own_style: None,
        })
        .unwrap();
        let root = tmp.path().join("project");
        for file in &scaffold.files {
            let path = root.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let program = tool(&bin, scaffold.latex.unwrap().compiler.program());
        std::fs::create_dir_all(root.join("build")).unwrap();
        let out = std::process::Command::new(program)
            .args(["-interaction=nonstopmode", "-file-line-error", "-output-directory=build", &scaffold.main])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "pdflatex failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let stem = Path::new(&scaffold.main).file_stem().and_then(|s| s.to_str()).unwrap();
        assert!(root.join("build").join(format!("{stem}.pdf")).is_file());
    }

    #[test]
    fn imports_a_ready_made_package_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let pkg = tmp.path().join("pkg");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("lib.typ"), "#let thesis(..config) = doc => doc\n").unwrap();
        std::fs::write(pkg.join("typst.toml"), typst_toml("my-pkg", "My Pkg")).unwrap();
        std::fs::write(
            pkg.join("template.toml"),
            toml::to_string_pretty(&inferred_manifest("my-pkg", "My Pkg")).unwrap(),
        )
        .unwrap();
        let imp = import(&comps, &pkg).unwrap();
        assert_eq!(imp.id, "my-pkg");
        assert!(imp.dir.join("lib.typ").is_file());
        // Picking the package's lib.typ imports the whole folder.
        assert_eq!(import(&comps, &pkg.join("lib.typ")).unwrap().id, "my-pkg");
    }

    #[test]
    fn imports_a_latex_template_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let src = tmp.path().join("my-thesis-style");
        std::fs::create_dir_all(src.join("chapters")).unwrap();
        std::fs::write(
            src.join("main.tex"),
            "\\documentclass{article}\n\\usepackage{fontspec}\n\\title{Example}\n\\author{Me}\n\
             \\begin{document}\\maketitle\\include{chapters/01}\\end{document}\n",
        )
        .unwrap();
        std::fs::write(src.join("mythesis.cls"), "\\NeedsTeXFormat{LaTeX2e}").unwrap();
        std::fs::write(src.join("chapters/01.tex"), "\\section{One}\n").unwrap();

        let imp = import(&comps, &src).unwrap();
        assert_eq!(imp.id, "my-thesis-style");
        assert_eq!(imp.name, "My Thesis Style");
        let manifest =
            TemplateManifest::parse(&std::fs::read_to_string(imp.dir.join("template.toml")).unwrap()).unwrap();
        assert_eq!(manifest.engine, EngineKind::Latex);
        assert_eq!(manifest.badge.as_deref(), Some("Imported"));
        let latex = manifest.latex();
        assert_eq!(latex.main, "main.tex");
        assert_eq!(latex.compiler, Some(LatexCompiler::Lualatex));
        assert_eq!(latex.include, "include");
        assert_eq!(manifest.scaffold.files, ["chapters/01.tex", "mythesis.cls"]);
        assert!(imp.dir.join("scaffold/main.tex").is_file());
        assert!(imp.dir.join("scaffold/mythesis.cls").is_file());
        let fields: Vec<_> = manifest.fields.iter().map(|f| (f.key.as_str(), f.target.as_ref())).collect();
        assert_eq!(fields[0].0, "title");
        assert_eq!(fields[0].1.and_then(|t| t.command.as_deref()), Some("title"));

        // The gallery shows the imported LaTeX template.
        let list = crate::registry::list(&comps, &Default::default());
        let card = list.iter().find(|t| t.id == "my-thesis-style").unwrap();
        assert_eq!(card.engine, EngineKind::Latex);
        assert_eq!(card.badge.as_deref(), Some("Imported"));
    }

    #[test]
    fn latex_template_without_a_class_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("plain");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("main.tex"), "\\documentclass{article}\n\\begin{document}x\\end{document}\n").unwrap();
        let e = import(&tmp.path().join("components"), &src).unwrap_err();
        assert_eq!(e.message, "This folder has no .cls or .sty file and no main.tex.");
        assert!(!tmp.path().join("components/templates/plain").exists());
    }

    fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            use std::io::Write;
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn imports_a_latex_template_zip_and_flattens_one_top_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let archive = tmp.path().join("uni-style.zip");
        zip_of(
            &archive,
            &[
                ("uni-style/main.tex", b"\\documentclass{article}\n\\begin{document}x\\end{document}\n"),
                ("uni-style/uni.sty", b"% style\n"),
                ("uni-style/chapters/01.tex", b"\\section{One}\n"),
            ],
        );
        let imp = import(&comps, &archive).unwrap();
        assert_eq!(imp.id, "uni-style");
        assert_eq!(imp.name, "Uni Style");
        assert!(imp.dir.join("scaffold/uni.sty").is_file());
        assert!(imp.dir.join("scaffold/chapters/01.tex").is_file());
    }

    #[test]
    fn zip_slip_and_symlinks_are_refused_without_writing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let archive = tmp.path().join("evil.zip");
        zip_of(&archive, &[("../escape.tex", b"\\documentclass{article}\n"), ("ok/main.tex", b"x")]);
        let e = import(&comps, &archive).unwrap_err();
        assert!(e.message.contains("unsafe path"), "{e}");
        assert!(!tmp.path().join("escape.tex").exists());

        let link_zip = tmp.path().join("link.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&link_zip).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.add_symlink("main.tex", "target.tex", opts).unwrap();
        zip.finish().unwrap();
        let e = import(&comps, &link_zip).unwrap_err();
        assert!(e.message.contains("symlink"), "{e}");
    }

    /// Rewrite one entry's local header name so it differs from the central
    /// directory name (same length, so no offsets move).
    fn zip_with_mismatched_local_name(path: &Path, central: &str, local: &str) {
        assert_eq!(central.len(), local.len());
        let mut bytes = std::fs::read(path).unwrap();
        let at = (0..bytes.len().saturating_sub(30 + central.len()))
            .filter(|&i| bytes[i..i + 4] == *b"PK\x03\x04")
            .find(|&i| &bytes[i + 30..i + 30 + central.len()] == central.as_bytes())
            .expect("local file header");
        bytes[at + 30..at + 30 + local.len()].copy_from_slice(local.as_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn zip_with_a_different_local_header_name_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let comps = tmp.path().join("components");
        let archive = tmp.path().join("mismatch.zip");
        zip_of(
            &archive,
            &[
                ("main.tex", b"\\documentclass{article}\n\\begin{document}x\\end{document}\n"),
                ("uni/uni.sty", b"% style\n"),
            ],
        );
        zip_with_mismatched_local_name(&archive, "uni/uni.sty", "../evil.txt");
        let e = import(&comps, &archive).unwrap_err();
        assert!(e.message.contains("Couldn't unpack the zip"), "{e}");
        assert!(e.detail.as_deref().is_some_and(|d| d.contains("header inconsistency")), "{e:?}");
        assert!(!tmp.path().join("evil.txt").exists(), "nothing lands outside the target folder");
        assert!(!comps.exists(), "no template package is written");
    }

    #[test]
    fn folder_without_template_function_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("notes");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.typ"), "= Hello\n").unwrap();
        let e = import(&tmp.path().join("components"), &dir).unwrap_err();
        assert_eq!(e.message, "No template function found");
    }
}
