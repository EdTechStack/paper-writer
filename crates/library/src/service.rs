//! `LibraryService`: one per open project root (owner: slice `library`). Reads/writes
//! `library/papers/*.toml` + `library/pdf/`, `library/collections.toml`, and keeps
//! `refs.bib` in sync ([`LibraryService::sync_bib`]). The `import` slice adds papers
//! through [`LibraryService::add_paper`]; `crates/app` (services/library) indexes the
//! result into `app.db` (`store::library`) and emits `library://changed`.
//!
//! All methods are blocking (disk); call them from `spawn_blocking`. Writes are atomic.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use tw_core::project::{COLLECTIONS_FILE, CollectionDef, CollectionSpecial, CollectionsFile, MANIFEST_FILE, Manifest};
use tw_core::{AppError, AppResult, fsutil, names};

use crate::bib::{self, REFS_BIB};
use crate::citekey::{self, CitekeyInput};
use crate::import::resolve::is_pdf_file;
use crate::model::{Attachment, Highlight, PaperFile, ReadingState, pdf_rel_path};

/// Collection dot colors (sidebar): the design's three blues, four muted blues and a
/// neutral gray. New collections take the first unused one.
pub const COLLECTION_COLORS: &[&str] =
    &["#2F6BEB", "#7FA3F2", "#B9CBF7", "#4A78C9", "#93A9D6", "#5F7FB5", "#C8D3EA", "#8E8E93"];

/// Original file name of an imported PDF, for the paper TOML (`file_name`).
pub fn file_name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Where `refs.bib` as last written by us is kept (base of the 3-way merge).
const BIB_BASE: &str = ".thesis/library/refs.bib.base";
/// Removed papers wait here for "Undo" (`<token>/papers/*.toml`, `<token>/pdf/*.pdf`).
const TRASH: &str = ".thesis/library/trash";

// Test-only pause after the PDF was stored and inspected, before the paper is updated.
#[cfg(test)]
thread_local! {
    pub(crate) static AFTER_PDF_STORED: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

pub struct LibraryService {
    root: PathBuf,
}

/// Outcome of [`LibraryService::add_paper`].
#[derive(Debug, Clone, PartialEq)]
pub enum Added {
    Added {
        citekey: String,
    },
    /// Same PDF hash / DOI / arXiv id / normalized title ("Already in library").
    Duplicate {
        citekey: String,
    },
}

/// Outcome of [`LibraryService::add_pdf_to_paper`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfJoin {
    /// The paper had no PDF; this file is now its primary PDF.
    Added { sha: String },
    /// The paper already has a PDF; nothing was replaced.
    AlreadyHasPdf,
}

/// Outcome of [`LibraryService::sync_bib`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BibSync {
    /// Papers updated from manual refs.bib edits.
    pub changed: Vec<String>,
    /// refs.bib was (re)written.
    pub wrote: bool,
    /// Keys of entries kept below the marker (Citations "Not in library").
    pub foreign_keys: Vec<String>,
    /// Library entries in refs.bib that don't parse; refs.bib was left alone.
    pub unparsable: Vec<String>,
}

impl LibraryService {
    pub fn new(root: &Path) -> Self {
        Self { root: root.to_path_buf() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn papers_dir(&self) -> PathBuf {
        self.root.join("library/papers")
    }

    pub fn paper_path(&self, citekey: &str) -> PathBuf {
        self.root.join(PaperFile::rel_path(citekey))
    }

    pub fn pdf_path(&self, sha16: &str) -> PathBuf {
        self.root.join(pdf_rel_path(sha16))
    }

    // ── Reading ────────────────────────────────────────────────────────────

    /// Every paper of the project (parsed `library/papers/*.toml`, sorted by key).
    /// Files that don't parse are skipped (logged).
    pub fn papers(&self) -> AppResult<Vec<PaperFile>> {
        Ok(self.paper_files()?.into_iter().map(|(p, _)| p).collect())
    }

    /// Papers with the content hash of their file (index skips unchanged files).
    pub fn paper_files(&self) -> AppResult<Vec<(PaperFile, String)>> {
        let dir = self.papers_dir();
        make_names_portable(&self.root);
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            match read_paper(&self.root, &path) {
                Ok(pair) => out.push(pair),
                Err(e) => tracing::warn!(path = %path.display(), error = %e, "skipping unreadable paper file"),
            }
        }
        out.sort_by(|a, b| a.0.citekey.cmp(&b.0.citekey));
        Ok(out)
    }

    pub fn paper(&self, citekey: &str) -> AppResult<PaperFile> {
        let path = self.paper_path(citekey);
        if !path.is_file() {
            return Err(AppError::not_found("Paper not found").with_detail(citekey.to_string()));
        }
        Ok(read_paper(&self.root, &path)?.0)
    }

    /// Is the key used by a paper (collision check for cite key generation)?
    pub fn key_taken(&self, key: &str) -> bool {
        // Case-insensitive file systems: `Abernathy2020` and `abernathy2020` are the same file.
        self.paper_path(key).exists()
    }

    // ── Writing ────────────────────────────────────────────────────────────

    /// Write a paper file (atomic, with a `.bak` of the last good copy). The file
    /// name follows `paper.citekey`.
    pub fn save(&self, paper: &PaperFile) -> AppResult<()> {
        if !citekey::is_valid(&paper.citekey) {
            return Err(AppError::invalid("Invalid cite key").with_detail(paper.citekey.clone()));
        }
        fsutil::write_toml_backup(&self.paper_path(&paper.citekey), &paper.to_toml())?;
        Ok(())
    }

    /// Read-modify-write one paper.
    pub fn update<T>(
        &self,
        citekey: &str,
        f: impl FnOnce(&mut PaperFile) -> AppResult<T>,
    ) -> AppResult<(PaperFile, T)> {
        let mut p = self.paper(citekey)?;
        let out = f(&mut p)?;
        self.save(&p)?;
        Ok((p, out))
    }

    /// Generate a key for `paper` with `pattern` (unique in this library).
    pub fn generate_key(&self, pattern: &str, paper: &PaperFile) -> String {
        let input = CitekeyInput { authors: &paper.authors, year: paper.year, title: &paper.title };
        citekey::generate(pattern, &input, &|k| self.key_taken(k))
    }

    /// Copy (APFS: clone) a PDF into `library/pdf/<sha16>.pdf`. Returns the sha16.
    pub fn store_pdf(&self, pdf: &Path) -> AppResult<String> {
        let (_, sha16) = hash_file(pdf)?;
        let dest = self.pdf_path(&sha16);
        if !dest.is_file() {
            fs::create_dir_all(dest.parent().expect("pdf dir"))?;
            let tmp = dest.with_extension("pdf.part");
            // `std::fs::copy` uses `fclonefileat` on macOS (zero extra disk on APFS).
            fs::copy(pdf, &tmp)?;
            tw_core::fsutil::rename(&tmp, &dest)?;
        }
        Ok(sha16)
    }

    /// Add a paper (cite key generated with the default pattern when empty), copying/cloning
    /// `pdf` into `library/pdf/<sha16>.pdf`. Dedupes by PDF hash, DOI, arXiv id, title.
    pub fn add_paper(&self, paper: PaperFile, pdf: Option<&Path>) -> AppResult<Added> {
        self.add_paper_with(paper, pdf, citekey::DEFAULT_PATTERN)
    }

    /// [`Self::add_paper`] with the user's cite key pattern (Settings › Citations).
    pub fn add_paper_with(&self, mut paper: PaperFile, pdf: Option<&Path>, pattern: &str) -> AppResult<Added> {
        let sha = pdf.map(hash_file).transpose()?.map(|(_, s)| s);
        if let Some(key) = self.find_duplicate(paper.doi.as_deref(), paper.arxiv.as_deref(), sha.as_deref())? {
            return Ok(Added::Duplicate { citekey: key });
        }
        if !paper.title.trim().is_empty()
            && let Some(key) = self.find_by_title(&paper.title)?
        {
            return Ok(Added::Duplicate { citekey: key });
        }
        if paper.citekey.trim().is_empty() {
            paper.citekey = self.generate_key(pattern, &paper);
        } else if !citekey::is_valid(&paper.citekey) {
            return Err(AppError::invalid("Only letters, digits and _ : - .").with_detail(paper.citekey));
        } else if self.key_taken(&paper.citekey) {
            // Imported keys are kept as-is, unless taken: then disambiguated like ours.
            paper.citekey = citekey::disambiguate(&paper.citekey, &|k| self.key_taken(k));
        }
        if let Some(pdf) = pdf {
            let sha16 = self.store_pdf(pdf)?;
            if !paper.attachments.iter().any(|a| a.sha == sha16) {
                let pages = pdf::PdfEngine::global().info(&self.pdf_path(&sha16)).map(|i| i.page_count).unwrap_or(0);
                let primary = paper.attachments.is_empty();
                paper.attachments.push(Attachment {
                    sha: sha16,
                    label: None,
                    pages,
                    primary,
                    file_name: Some(file_name_of(pdf)),
                    ..Default::default()
                });
            }
        }
        paper.schema = crate::model::PAPER_SCHEMA;
        self.save(&paper)?;
        Ok(Added::Added { citekey: paper.citekey })
    }

    /// Add a PDF to an existing paper that has none. A paper that already has a PDF
    /// keeps it (nothing is replaced). `file_name` is shown in the reader only and
    /// defaults to the file's own name; `source_url` records where it came from.
    pub fn add_pdf_to_paper(
        &self,
        citekey: &str,
        pdf: &Path,
        source_url: Option<String>,
        file_name: Option<String>,
    ) -> AppResult<PdfJoin> {
        if !is_pdf_file(pdf) {
            return Err(AppError::invalid("This file is not a PDF."));
        }
        // Hash, copy and inspect the PDF first; the paper is only read and saved inside
        // `update` so edits made while the file is being stored are kept.
        let sha = self.store_pdf(pdf)?;
        let pages = pdf::PdfEngine::global().info(&self.pdf_path(&sha)).map(|i| i.page_count).unwrap_or(0);
        #[cfg(test)]
        AFTER_PDF_STORED.with(|hook| {
            if let Some(hook) = hook.borrow().as_ref() {
                hook();
            }
        });
        let file_name = file_name.filter(|n| !n.trim().is_empty()).or_else(|| Some(file_name_of(pdf)));
        let mut join = PdfJoin::AlreadyHasPdf;
        self.update(citekey, |paper| {
            if paper.primary_pdf().is_some() {
                return Ok(());
            }
            paper.attachments.push(Attachment {
                sha: sha.clone(),
                pages,
                primary: true,
                source_url: source_url.clone(),
                file_name: file_name.clone(),
                ..Default::default()
            });
            join = PdfJoin::Added { sha: sha.clone() };
            Ok(())
        })?;
        Ok(join)
    }

    /// Existing paper with this DOI / arXiv id / PDF sha16, if any (dedupe before resolving).
    pub fn find_duplicate(
        &self,
        doi: Option<&str>,
        arxiv: Option<&str>,
        sha16: Option<&str>,
    ) -> AppResult<Option<String>> {
        let doi = doi.map(normalize_doi).filter(|d| !d.is_empty());
        let arxiv = arxiv.map(normalize_arxiv).filter(|a| !a.is_empty());
        for p in self.papers()? {
            let same_doi = doi.is_some() && p.doi.as_deref().map(normalize_doi) == doi;
            let same_arxiv = arxiv.is_some() && p.arxiv.as_deref().map(normalize_arxiv) == arxiv;
            let same_pdf = sha16.is_some_and(|s| p.attachments.iter().any(|a| a.sha == s));
            if same_doi || same_arxiv || same_pdf {
                return Ok(Some(p.citekey));
            }
        }
        Ok(None)
    }

    /// Existing paper with the same normalized title.
    pub fn find_by_title(&self, title: &str) -> AppResult<Option<String>> {
        let t = normalize_title(title);
        if t.len() < 8 {
            return Ok(None);
        }
        Ok(self.papers()?.into_iter().find(|p| normalize_title(&p.title) == t).map(|p| p.citekey))
    }

    /// Rename a cite key: the paper file moves to the new name and `@old` in highlight
    /// notes becomes `@new`. The manuscript and refs.bib are updated by the caller.
    pub fn rename(&self, old: &str, new: &str) -> AppResult<()> {
        if let Some(msg) = citekey::invalid_reason(new) {
            return Err(AppError::invalid(msg));
        }
        if old == new {
            return Ok(());
        }
        let mut p = self.paper(old)?;
        let case_only = old.eq_ignore_ascii_case(new);
        if !case_only && self.key_taken(new) {
            return Err(AppError::conflict(format!("Already used by {new}")));
        }
        p.citekey = new.to_string();
        for h in &mut p.highlights {
            if let Some(n) = &mut h.note {
                *n = replace_cite_mentions(n, old, new);
            }
        }
        let old_path = self.paper_path(old);
        if case_only {
            fs::remove_file(&old_path)?;
            self.save(&p)?;
        } else {
            self.save(&p)?;
            fs::remove_file(&old_path)?;
        }
        // Other papers' highlight notes that mention the key.
        for mut other in self.papers()? {
            if other.citekey == new {
                continue;
            }
            let mut touched = false;
            for h in &mut other.highlights {
                if let Some(n) = &mut h.note {
                    let r = replace_cite_mentions(n, old, new);
                    if r != *n {
                        *n = r;
                        touched = true;
                    }
                }
            }
            if touched {
                self.save(&other)?;
            }
        }
        Ok(())
    }

    /// Move papers (and PDFs no other paper uses) to the trash; returns the undo token.
    pub fn remove(&self, citekeys: &[String]) -> AppResult<String> {
        let token = ulid::Ulid::new().to_string();
        let dir = self.root.join(TRASH).join(&token);
        fs::create_dir_all(dir.join("papers"))?;
        fs::create_dir_all(dir.join("pdf"))?;
        let mut removed_shas = BTreeSet::new();
        for key in citekeys {
            let p = self.paper(key)?;
            removed_shas.extend(p.attachments.iter().map(|a| a.sha.clone()));
            tw_core::fsutil::rename(
                self.paper_path(key),
                dir.join("papers").join(format!("{}.toml", names::key_to_stem(key))),
            )?;
        }
        let still_used: BTreeSet<String> =
            self.papers()?.into_iter().flat_map(|p| p.attachments.into_iter().map(|a| a.sha)).collect();
        for sha in removed_shas.difference(&still_used) {
            let src = self.pdf_path(sha);
            if src.is_file() {
                tw_core::fsutil::rename(&src, dir.join("pdf").join(format!("{sha}.pdf")))?;
            }
        }
        Ok(token)
    }

    /// Restore a removal. Returns the restored keys.
    pub fn undo_remove(&self, token: &str) -> AppResult<Vec<String>> {
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(AppError::invalid("Invalid undo token"));
        }
        let dir = self.root.join(TRASH).join(token);
        if !dir.is_dir() {
            return Err(AppError::not_found("Nothing to undo"));
        }
        let mut keys = Vec::new();
        for e in fs::read_dir(dir.join("pdf"))?.flatten() {
            let dest = self.root.join("library/pdf").join(e.file_name());
            fs::create_dir_all(dest.parent().expect("pdf dir"))?;
            if !dest.exists() {
                tw_core::fsutil::rename(e.path(), dest)?;
            }
        }
        for e in fs::read_dir(dir.join("papers"))?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let key = names::stem_to_key(name.trim_end_matches(".toml"));
            if self.key_taken(&key) {
                continue; // re-added meanwhile; keep the newer one
            }
            fs::create_dir_all(self.papers_dir())?;
            tw_core::fsutil::rename(e.path(), self.paper_path(&key))?;
            keys.push(key);
        }
        let _ = fs::remove_dir_all(&dir);
        Ok(keys)
    }

    /// Merge `merge` into `keep`: missing fields, collections, attachments, highlights,
    /// questions and reading progress are folded into `keep`; `merge`'s file is removed.
    pub fn merge(&self, keep: &str, merge: &str) -> AppResult<PaperFile> {
        if keep == merge {
            return Err(AppError::invalid("Cannot merge a paper into itself"));
        }
        let other = self.paper(merge)?;
        let (merged, _) = self.update(keep, |p| {
            fold_paper(p, &other);
            Ok(())
        })?;
        fs::remove_file(self.paper_path(merge))?;
        Ok(merged)
    }

    // ── Collections (library/collections.toml) ─────────────────────────────

    fn collections_file(&self) -> AppResult<CollectionsFile> {
        match fs::read_to_string(self.root.join(COLLECTIONS_FILE)) {
            Ok(text) => CollectionsFile::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Pre-migration project: read the legacy `[[collections]]` until
                // `vcs::migrate` moves them (never write them back).
                let m = Manifest::parse(&fs::read_to_string(self.root.join(MANIFEST_FILE))?)?;
                Ok(CollectionsFile { collections: m.collections })
            }
            Err(e) => Err(e.into()),
        }
    }

    fn save_collections(&self, f: &CollectionsFile) -> AppResult<()> {
        let path = self.root.join(COLLECTIONS_FILE);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fsutil::write_atomic(&path, f.to_toml()?.as_bytes())?;
        Ok(())
    }

    pub fn collections(&self) -> AppResult<Vec<CollectionDef>> {
        Ok(self.collections_file()?.collections)
    }

    /// The special "To Read" collection id, if the project has one.
    pub fn queue_collection(&self) -> AppResult<Option<String>> {
        Ok(self.collections()?.into_iter().find(|c| c.special == Some(CollectionSpecial::Queue)).map(|c| c.id))
    }

    pub fn collection_create(&self, name: &str, color: Option<String>) -> AppResult<CollectionDef> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::invalid("Enter a name"));
        }
        let mut f = self.collections_file()?;
        let base = slug(name);
        let mut id = base.clone();
        let mut n = 2;
        while f.collections.iter().any(|c| c.id == id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        let color = match color {
            Some(c) => Some(check_color(&c)?),
            None => {
                let used: BTreeSet<&str> = f.collections.iter().filter_map(|c| c.color.as_deref()).collect();
                let next = COLLECTION_COLORS.iter().find(|c| !used.contains(**c)).unwrap_or(&COLLECTION_COLORS[0]);
                Some((*next).to_string())
            }
        };
        let def = CollectionDef { id, name: name.to_string(), color, special: None };
        f.collections.push(def.clone());
        self.save_collections(&f)?;
        Ok(def)
    }

    pub fn collection_update(&self, id: &str, name: Option<String>, color: Option<String>) -> AppResult<()> {
        let mut f = self.collections_file()?;
        let c = f
            .collections
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| AppError::not_found("Collection not found").with_detail(id.to_string()))?;
        if let Some(n) = name {
            let n = n.trim();
            if n.is_empty() {
                return Err(AppError::invalid("Enter a name"));
            }
            c.name = n.to_string();
        }
        if let Some(col) = color {
            if c.special.is_some() {
                return Err(AppError::invalid("This collection has no color"));
            }
            c.color = Some(check_color(&col)?);
        }
        self.save_collections(&f)
    }

    /// Delete a collection (papers stay in the library). Returns the papers it held.
    pub fn collection_delete(&self, id: &str) -> AppResult<Vec<String>> {
        let mut f = self.collections_file()?;
        let before = f.collections.len();
        f.collections.retain(|c| c.id != id);
        if f.collections.len() == before {
            return Err(AppError::not_found("Collection not found").with_detail(id.to_string()));
        }
        self.save_collections(&f)?;
        let mut touched = Vec::new();
        for mut p in self.papers()? {
            if p.collections.iter().any(|c| c == id) {
                p.collections.retain(|c| c != id);
                self.save(&p)?;
                touched.push(p.citekey);
            }
        }
        Ok(touched)
    }

    /// Add/remove collection ids on papers. Adding to the queue collection puts the paper
    /// at the end of "Up next". Returns the keys that changed.
    pub fn set_collections(&self, citekeys: &[String], add: &[String], remove: &[String]) -> AppResult<Vec<String>> {
        let defs = self.collections()?;
        for id in add {
            if !defs.iter().any(|c| &c.id == id) {
                return Err(AppError::not_found("Collection not found").with_detail(id.clone()));
            }
        }
        let queue = defs.iter().find(|c| c.special == Some(CollectionSpecial::Queue)).map(|c| c.id.clone());
        let mut next_pos = self.next_queue_position(queue.as_deref())?;
        let mut changed = Vec::new();
        for key in citekeys {
            let mut p = self.paper(key)?;
            let before = p.clone();
            for id in add {
                if !p.collections.contains(id) {
                    p.collections.push(id.clone());
                    if queue.as_deref() == Some(id.as_str()) && p.reading.queue_position.is_none() {
                        p.reading.queue_position = Some(next_pos);
                        next_pos += 1;
                    }
                }
            }
            p.collections.retain(|c| !remove.contains(c));
            if let Some(q) = &queue
                && remove.contains(q)
            {
                p.reading.queue_position = None;
            }
            if p != before {
                self.save(&p)?;
                changed.push(p.citekey);
            }
        }
        Ok(changed)
    }

    fn next_queue_position(&self, queue: Option<&str>) -> AppResult<u32> {
        let Some(q) = queue else { return Ok(0) };
        Ok(self
            .papers()?
            .iter()
            .filter(|p| p.collections.iter().any(|c| c == q))
            .filter_map(|p| p.reading.queue_position)
            .max()
            .map_or(0, |m| m + 1))
    }

    /// "Up next" order after a drag: positions 0..n in the given order.
    pub fn reading_reorder(&self, citekeys: &[String]) -> AppResult<Vec<String>> {
        let mut changed = Vec::new();
        for (i, key) in citekeys.iter().enumerate() {
            let (p, touched) = self.update(key, |p| {
                let pos = Some(i as u32);
                let t = p.reading.queue_position != pos;
                p.reading.queue_position = pos;
                Ok(t)
            })?;
            if touched {
                changed.push(p.citekey);
            }
        }
        Ok(changed)
    }

    /// Reader progress: current page, reading time, last opened. Unread papers become
    /// in progress; percent follows the furthest page.
    pub fn reading_progress(&self, citekey: &str, page: u32, seconds: u32, now: DateTime<Utc>) -> AppResult<PaperFile> {
        Ok(self
            .update(citekey, |p| {
                let page_count = p.primary_pdf().map(|a| a.pages).unwrap_or(0);
                let page = if page_count > 0 { page.min(page_count - 1) } else { page };
                p.reading.page = page;
                p.reading.max_page = p.reading.max_page.max(page);
                if let Some(pct) = ((p.reading.max_page + 1) * 100).checked_div(page_count) {
                    p.reading.percent = pct.min(100);
                }
                p.reading.seconds_read += u64::from(seconds);
                p.reading.last_opened = Some(now);
                if p.reading.state == ReadingState::Unread {
                    p.reading.state = ReadingState::InProgress;
                }
                Ok(())
            })?
            .0)
    }

    // ── refs.bib ───────────────────────────────────────────────────────────

    /// Two-way sync: merge manual edits of refs.bib into the paper files, then write the
    /// normalized refs.bib (only if it changed). Leaves refs.bib alone while a library
    /// entry in it does not parse.
    pub fn sync_bib(&self) -> AppResult<BibSync> {
        let path = self.root.join(REFS_BIB);
        let current = match fs::read_to_string(&path) {
            Ok(t) => Some(t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let mut papers = self.papers()?;
        if papers.is_empty() && current.as_deref().is_none_or(|t| !t.contains(bib::MARKER)) {
            // Nothing to manage yet: never touch a hand-written refs.bib of a fresh project.
            let foreign_keys = current
                .as_deref()
                .map(|t| bib::scan_entries(t).into_iter().filter_map(|r| r.key).collect())
                .unwrap_or_default();
            return Ok(BibSync { foreign_keys, ..Default::default() });
        }
        let base = fs::read_to_string(self.root.join(BIB_BASE)).ok();
        let merge = bib::merge_refs_bib(current.as_deref().unwrap_or(""), base.as_deref(), &mut papers);
        let mut out = BibSync {
            changed: merge.changed.clone(),
            foreign_keys: merge.foreign_keys.clone(),
            unparsable: merge.unparsable.clone(),
            wrote: false,
        };
        if !out.unparsable.is_empty() {
            return Ok(out);
        }
        for key in &merge.changed {
            if let Some(p) = papers.iter().find(|p| &p.citekey == key) {
                self.save(p)?;
            }
        }
        let rendered = bib::render_refs_bib(&papers, &merge.foreign);
        if current.as_deref() != Some(rendered.as_str()) {
            fsutil::write_atomic(&path, rendered.as_bytes())?;
            out.wrote = true;
        }
        if base.as_deref() != Some(rendered.as_str()) {
            fsutil::write_atomic(&self.root.join(BIB_BASE), rendered.as_bytes())?;
        }
        Ok(out)
    }

    /// Rewrite `refs.bib` from the paper files, keeping entries that are not in the
    /// library verbatim (restore §7). Unlike [`Self::sync_bib`], manual refs.bib edits
    /// never flow back into the papers: the files just restored win.
    pub fn regenerate_bib(&self) -> AppResult<bool> {
        let path = self.root.join(REFS_BIB);
        let current = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        let papers = self.papers()?;
        let mut scratch = papers.clone();
        let foreign = bib::merge_refs_bib(&current, None, &mut scratch).foreign;
        let rendered = bib::render_refs_bib(&papers, &foreign);
        if current == rendered {
            return Ok(false);
        }
        fsutil::write_atomic(&path, rendered.as_bytes())?;
        fsutil::write_atomic(&self.root.join(BIB_BASE), rendered.as_bytes())?;
        Ok(true)
    }

    /// The refs.bib text as written last by us (or the file), for Citations.
    pub fn refs_bib_text(&self) -> String {
        fs::read_to_string(self.root.join(REFS_BIB)).unwrap_or_default()
    }

    /// Foreign refs.bib entries (key → (entry type, normalized fields, source)).
    pub fn foreign_entries(&self) -> BTreeMap<String, ForeignEntry> {
        let text = self.refs_bib_text();
        let (_, foreign) = bib::split_refs_bib(&text);
        let Some(foreign) = foreign else {
            // Not adopted yet: every entry is foreign.
            return foreign_of(&text);
        };
        foreign_of(foreign)
    }
}

/// A refs.bib entry that is not in the library.
#[derive(Debug, Clone, PartialEq)]
pub struct ForeignEntry {
    pub key: String,
    pub entry_type: String,
    pub fields: BTreeMap<String, String>,
    pub source: String,
}

fn foreign_of(text: &str) -> BTreeMap<String, ForeignEntry> {
    bib::scan_entries(text)
        .into_iter()
        .filter_map(|r| {
            let key = r.key.clone()?;
            let source = text[r.range].to_string();
            let (entry_type, fields) = match bib::parse_entry_fields(&source) {
                Some((t, _, f)) => (t, f),
                None => (r.kind, BTreeMap::new()),
            };
            Some((key.clone(), ForeignEntry { key, entry_type, fields, source }))
        })
        .collect()
}

/// `knuth:1984.toml` from an older version → `knuth%3A1984.toml`, which Windows can check out.
fn make_names_portable(root: &Path) {
    for dir in ["library/papers", "notes/papers"] {
        for entry in fs::read_dir(root.join(dir)).into_iter().flatten().flatten() {
            let old = format!("{dir}/{}", entry.file_name().to_string_lossy());
            let new = names::portable_paper_path(&old);
            if new != old
                && let Err(e) = fsutil::rename(entry.path(), root.join(new))
            {
                tracing::warn!(file = old, error = %e, "could not rename a paper file");
            }
        }
    }
}

fn read_paper(root: &Path, path: &Path) -> AppResult<(PaperFile, String)> {
    let recovered = fsutil::read_toml_recovering::<PaperFile>(path)
        .map_err(|e| AppError::invalid("Invalid paper file").with_detail(e.to_string()))?;
    let (p, repaired) = recovered;
    if let Some(r) = repaired {
        let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let note = tw_core::recovery::RepairNote::new(
            tw_core::recovery::RepairKind::Paper,
            rel(path),
            rel(&r.backup),
            rel(&r.damaged),
        );
        if let Err(e) = tw_core::recovery::record(root, &note) {
            tracing::warn!(error = %e, "could not record the paper repair");
        }
    }
    let text = fs::read_to_string(path)?;
    let hash = content_hash(text.as_bytes());
    Ok((p, hash))
}

/// Short content hash (index change detection).
pub fn content_hash(bytes: &[u8]) -> String {
    hex::encode(&Sha256::digest(bytes)[..8])
}

/// `sha256` of a file → (full hex, sha16).
pub fn hash_file(path: &Path) -> AppResult<(String, String)> {
    let mut f = fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    let full = hex::encode(h.finalize());
    let short = full[..16].to_string();
    Ok((full, short))
}

pub fn normalize_doi(d: &str) -> String {
    let d = d.trim().to_ascii_lowercase();
    let d = d
        .trim_start_matches("https://doi.org/")
        .trim_start_matches("http://doi.org/")
        .trim_start_matches("https://dx.doi.org/")
        .trim_start_matches("doi:");
    d.trim().to_string()
}

pub fn normalize_arxiv(a: &str) -> String {
    let a = a.trim().to_ascii_lowercase();
    let a = a.trim_start_matches("arxiv:").trim();
    // Strip the version suffix (`9912.10000v4`).
    match a.rfind('v') {
        Some(i) if i > 0 && a[i + 1..].chars().all(|c| c.is_ascii_digit()) && !a[i + 1..].is_empty() => {
            a[..i].to_string()
        }
        _ => a.to_string(),
    }
}

/// Lowercase ASCII letters/digits only (dedupe by title).
pub fn normalize_title(t: &str) -> String {
    citekey::fold(t).chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// Collection id from a name ("Retrieval Methods" → `retrieval-methods`).
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in citekey::fold(name).chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "collection".into() } else { out }
}

fn check_color(c: &str) -> AppResult<String> {
    let c = c.trim();
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if ok { Ok(c.to_ascii_uppercase()) } else { Err(AppError::invalid("Colors are #RRGGBB")) }
}

/// `@old` → `@new` in free text (notes), on key boundaries only.
pub fn replace_cite_mentions(text: &str, old: &str, new: &str) -> String {
    let needle = format!("@{old}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(&needle) {
        let after = &rest[i + needle.len()..];
        let boundary = after.chars().next().is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | ':')))
            || after.starts_with(['.', ':']) && after[1..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        out.push_str(&rest[..i]);
        if boundary {
            out.push('@');
            out.push_str(new);
        } else {
            out.push_str(&needle);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Fold `other` into `p` (merge duplicates): `p` wins where both have a value.
pub fn fold_paper(p: &mut PaperFile, other: &PaperFile) {
    macro_rules! fill {
        ($($f:ident),*) => {$(
            if p.$f.as_deref().is_none_or(|v| v.trim().is_empty()) {
                p.$f = other.$f.clone();
            }
        )*};
    }
    fill!(venue, doi, arxiv, url, pages, abstract_text);
    if p.year.is_none() {
        p.year = other.year;
    }
    if p.authors.is_empty() {
        p.authors = other.authors.clone();
    }
    if p.title.trim().is_empty() {
        p.title = other.title.clone();
    }
    for (k, v) in &other.bibtex_extra {
        p.bibtex_extra.entry(k.clone()).or_insert_with(|| v.clone());
    }
    for c in &other.collections {
        if !p.collections.contains(c) {
            p.collections.push(c.clone());
        }
    }
    for a in &other.attachments {
        if !p.attachments.iter().any(|x| x.sha == a.sha) {
            let mut a = a.clone();
            a.primary = false;
            p.attachments.push(a);
        }
    }
    let mut highlights: Vec<Highlight> = other.highlights.clone();
    highlights.retain(|h| !p.highlights.iter().any(|x| x.id == h.id));
    p.highlights.extend(highlights);
    p.highlights.sort_by(|a, b| a.page.cmp(&b.page).then(a.created.cmp(&b.created)));
    let r = &mut p.reading;
    let o = &other.reading;
    r.seconds_read += o.seconds_read;
    r.max_page = r.max_page.max(o.max_page);
    r.percent = r.percent.max(o.percent);
    r.last_opened = r.last_opened.max(o.last_opened);
    if r.state == ReadingState::Unread || (o.state == ReadingState::Done && r.state != ReadingState::Done) {
        r.state = o.state;
    }
    if r.queue_position.is_none() {
        r.queue_position = o.queue_position;
    }
    p.added = p.added.min(other.added);
    p.needs_review = p.needs_review && other.needs_review;
}

#[cfg(test)]
mod tests;
