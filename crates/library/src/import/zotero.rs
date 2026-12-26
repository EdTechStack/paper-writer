//! Zotero import (§2.4): `zotero.sqlite` (+ Better BibTeX's `better-bibtex.sqlite`) are
//! copied to a temp dir (Zotero keeps them locked) and read read-only. Items map to
//! papers (fields, ordered creators, collections, PDF attachments in `storage/<key>/`
//! or linked paths), cite keys come from Better BibTeX / `Citation Key:` in `extra`,
//! Zotero 7 annotations become highlights.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use tw_core::{AppError, AppResult};

use super::meta::clean_text;
use super::types::ScannedCollection;
use super::{ImportedPaper, SourceAnnotation, nearest_color};
use crate::citekey;
use crate::model::{Author, HighlightKind, PaperFile};
use crate::service::{normalize_arxiv, normalize_doi};

pub const DB_FILE: &str = "zotero.sqlite";
pub const BBT_FILE: &str = "better-bibtex.sqlite";

/// Zotero's data folder: `~/Zotero`, else the one chosen in Zotero's own settings.
/// On Linux the Flatpak (`~/.var/app/org.zotero.Zotero`) and Snap
/// (`~/snap/zotero-snap/...`) data folders are checked too.
pub fn default_dir() -> Option<PathBuf> {
    default_dir_in(&dirs::home_dir()?)
}

fn default_dir_in(home: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![home.join("Zotero")];
    let mut profiles: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        profiles.push(home.join("Library/Application Support/Zotero/Profiles"));
    } else if cfg!(windows) {
        if let Some(config) = dirs::config_dir() {
            profiles.push(config.join("Zotero\\Zotero\\Profiles"));
        }
    } else {
        profiles.push(home.join(".zotero/zotero"));
        // Flatpak app id `org.zotero.Zotero`.
        let flatpak = home.join(".var/app/org.zotero.Zotero");
        candidates.push(flatpak.join("Zotero"));
        candidates.push(flatpak.join("data/Zotero"));
        profiles.push(flatpak.join(".zotero/zotero"));
        // Snap package `zotero-snap` (and older `zotero`).
        for snap in ["zotero-snap", "zotero"] {
            let root = home.join("snap").join(snap);
            for sub in ["current", "common"] {
                candidates.push(root.join(sub).join("Zotero"));
                profiles.push(root.join(sub).join(".zotero/zotero"));
            }
        }
    }
    for dir in &profiles {
        candidates.extend(moved_dirs(dir));
    }
    candidates.into_iter().find(|d| d.join(DB_FILE).is_file())
}

/// The data folders named in the `prefs.js` of every Zotero profile.
fn moved_dirs(profiles: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(profiles) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("prefs.js")).ok())
        .filter_map(|prefs| {
            let line = prefs.lines().find_map(|l| l.trim().strip_prefix("user_pref(\"extensions.zotero.dataDir\","))?;
            // The value is a JavaScript string; for paths that is the same as JSON.
            serde_json::from_str::<String>(line.trim().strip_suffix(");")?.trim()).ok().map(PathBuf::from)
        })
        .collect()
}

/// The data dir for a user pick: the dir itself or the `zotero.sqlite` inside it.
pub fn resolve_dir(path: Option<&Path>) -> Option<PathBuf> {
    match path {
        None => default_dir(),
        Some(p) if p.is_file() && p.file_name().is_some_and(|n| n == DB_FILE) => p.parent().map(Path::to_path_buf),
        Some(p) if p.join(DB_FILE).is_file() => Some(p.to_path_buf()),
        Some(_) => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZCollection {
    pub id: i64,
    pub name: String,
    pub parent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZAnnotation {
    pub kind: i64,
    pub text: Option<String>,
    pub comment: Option<String>,
    pub color: Option<String>,
    pub position: String,
    pub sort_index: String,
    pub added: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZAttachment {
    pub key: String,
    pub link_mode: i64,
    pub path: Option<String>,
    pub annotations: Vec<ZAnnotation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZItem {
    pub id: i64,
    pub key: String,
    pub type_name: String,
    pub added: String,
    pub fields: BTreeMap<String, String>,
    /// (creator type, author), in order.
    pub creators: Vec<(String, Author)>,
    pub collections: Vec<i64>,
    pub attachments: Vec<ZAttachment>,
    /// Better BibTeX key (DB, `citationKey` field or `Citation Key:` in `extra`).
    pub citekey: Option<String>,
}

/// A read Zotero library.
#[derive(Debug, Clone)]
pub struct ZoteroLibrary {
    pub dir: PathBuf,
    pub items: Vec<ZItem>,
    pub collections: Vec<ZCollection>,
    pub better_bibtex: bool,
}

/// Item types that are not papers.
const SKIP_TYPES: &[&str] = &["attachment", "note", "annotation"];

/// Copy the DBs to a temp dir and read them.
pub fn open(dir: &Path) -> AppResult<ZoteroLibrary> {
    let src = dir.join(DB_FILE);
    if !src.is_file() {
        return Err(AppError::not_found("Zotero library not found").with_detail(dir.display().to_string()));
    }
    let tmp = tempfile::Builder::new().prefix("tw-zotero-").tempdir()?;
    let copy = |name: &str| -> AppResult<Option<PathBuf>> {
        let from = dir.join(name);
        if !from.is_file() {
            return Ok(None);
        }
        let to = tmp.path().join(name);
        std::fs::copy(&from, &to)?;
        for ext in ["-wal", "-shm"] {
            let side = dir.join(format!("{name}{ext}"));
            if side.is_file() {
                std::fs::copy(&side, tmp.path().join(format!("{name}{ext}")))?;
            }
        }
        Ok(Some(to))
    };
    let db = copy(DB_FILE)?.expect("checked above");
    let bbt = copy(BBT_FILE)?;
    let conn = open_ro(&db)?;
    let mut lib = read(&conn, dir).map_err(sql_err)?;
    let mut keys = HashMap::new();
    if let Some(bbt) = bbt {
        match open_ro(&bbt).and_then(|c| bbt_keys(&c).map_err(sql_err)) {
            Ok(k) => keys = k,
            Err(e) => tracing::warn!(error = %e, "reading Better BibTeX keys failed"),
        }
    }
    lib.better_bibtex = !keys.is_empty();
    for item in &mut lib.items {
        if let Some(k) = keys.get(&item.id) {
            item.citekey = Some(k.clone());
        }
    }
    Ok(lib)
}

fn open_ro(path: &Path) -> AppResult<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(sql_err)
}

fn sql_err(e: rusqlite::Error) -> AppError {
    AppError::invalid("Couldn't read the Zotero database").with_detail(e.to_string())
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row("SELECT 1 FROM sqlite_master WHERE name = ?1", [name], |_| Ok(()))
        .optional()
        .ok()
        .flatten()
        .is_some()
}

fn read(conn: &Connection, dir: &Path) -> rusqlite::Result<ZoteroLibrary> {
    // Zotero ≥ 5 exposes base + custom types/fields through the `…Combined` views.
    let types = if table_exists(conn, "itemTypesCombined") { "itemTypesCombined" } else { "itemTypes" };
    let fields = if table_exists(conn, "fieldsCombined") { "fieldsCombined" } else { "fields" };
    let deleted = table_exists(conn, "deletedItems");

    let mut items: Vec<ZItem> = Vec::new();
    let mut index: HashMap<i64, usize> = HashMap::new();
    {
        let sql = format!(
            "SELECT i.itemID, i.key, t.typeName, i.dateAdded FROM items i JOIN {types} t ON t.itemTypeID = i.itemTypeID {} ORDER BY i.itemID",
            if deleted { "WHERE i.itemID NOT IN (SELECT itemID FROM deletedItems)" } else { "" }
        );
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3).unwrap_or_default(),
            ))
        })?;
        for row in rows {
            let (id, key, type_name, added) = row?;
            if SKIP_TYPES.contains(&type_name.as_str()) {
                continue;
            }
            index.insert(id, items.len());
            items.push(ZItem {
                id,
                key,
                type_name,
                added,
                fields: BTreeMap::new(),
                creators: Vec::new(),
                collections: Vec::new(),
                attachments: Vec::new(),
                citekey: None,
            });
        }
    }
    {
        let sql = format!(
            "SELECT d.itemID, f.fieldName, v.value FROM itemData d JOIN {fields} f ON f.fieldID = d.fieldID JOIN itemDataValues v ON v.valueID = d.valueID"
        );
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            let v: rusqlite::types::Value = r.get(2)?;
            let v = match v {
                rusqlite::types::Value::Text(s) => s,
                rusqlite::types::Value::Integer(i) => i.to_string(),
                rusqlite::types::Value::Real(f) => f.to_string(),
                _ => String::new(),
            };
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, v))
        })?;
        for row in rows {
            let (id, name, value) = row?;
            if let Some(&i) = index.get(&id) {
                items[i].fields.insert(name, value);
            }
        }
    }
    {
        let mut st = conn.prepare(
            "SELECT ic.itemID, ct.creatorType, c.firstName, c.lastName, c.fieldMode FROM itemCreators ic
             JOIN creators c ON c.creatorID = ic.creatorID JOIN creatorTypes ct ON ct.creatorTypeID = ic.creatorTypeID
             ORDER BY ic.itemID, ic.orderIndex",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(4)?.unwrap_or(0),
            ))
        })?;
        for row in rows {
            let (id, kind, first, last, mode) = row?;
            let Some(&i) = index.get(&id) else { continue };
            let first = first.trim();
            let author = if mode == 1 || first.is_empty() {
                Author { family: last.trim().to_string(), given: None }
            } else {
                Author { family: last.trim().to_string(), given: Some(first.to_string()) }
            };
            if !author.family.is_empty() {
                items[i].creators.push((kind, author));
            }
        }
    }
    let collections: Vec<ZCollection> = {
        let mut st = conn.prepare(
            "SELECT collectionID, collectionName, parentCollectionID FROM collections ORDER BY collectionName",
        )?;
        st.query_map([], |r| Ok(ZCollection { id: r.get(0)?, name: r.get(1)?, parent: r.get(2)? }))?
            .collect::<Result<_, _>>()?
    };
    {
        let mut st = conn.prepare("SELECT collectionID, itemID FROM collectionItems ORDER BY orderIndex")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (c, id) = row?;
            if let Some(&i) = index.get(&id) {
                items[i].collections.push(c);
            }
        }
    }
    // PDF attachments with their annotations.
    let mut att_index: HashMap<i64, (usize, usize)> = HashMap::new();
    {
        let sql = format!(
            "SELECT a.itemID, a.parentItemID, a.linkMode, a.path, i.key FROM itemAttachments a JOIN items i ON i.itemID = a.itemID
             WHERE a.contentType = 'application/pdf' AND a.parentItemID IS NOT NULL {} ORDER BY a.itemID",
            if deleted { "AND a.itemID NOT IN (SELECT itemID FROM deletedItems)" } else { "" }
        );
        let mut st = conn.prepare(&sql)?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        for row in rows {
            let (att, parent, link_mode, path, key) = row?;
            let Some(&i) = index.get(&parent) else { continue };
            att_index.insert(att, (i, items[i].attachments.len()));
            items[i].attachments.push(ZAttachment { key, link_mode, path, annotations: Vec::new() });
        }
    }
    if table_exists(conn, "itemAnnotations") {
        let mut st = conn.prepare(
            "SELECT a.parentItemID, a.type, a.text, a.comment, a.color, a.position, a.sortIndex, i.dateAdded
             FROM itemAnnotations a JOIN items i ON i.itemID = a.itemID ORDER BY a.sortIndex",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                ZAnnotation {
                    kind: r.get(1)?,
                    text: r.get(2)?,
                    comment: r.get(3)?,
                    color: r.get(4)?,
                    position: r.get(5)?,
                    sort_index: r.get(6)?,
                    added: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                },
            ))
        })?;
        for row in rows {
            let (att, ann) = row?;
            if let Some(&(i, j)) = att_index.get(&att) {
                items[i].attachments[j].annotations.push(ann);
            }
        }
    }
    // Native `citationKey` field (Zotero 7) or `Citation Key:` in extra.
    for item in &mut items {
        item.citekey = item.fields.get("citationKey").cloned().filter(|k| citekey::is_valid(k)).or_else(|| {
            item.fields.get("extra").and_then(|e| extra_value(e, "Citation Key")).filter(|k| citekey::is_valid(k))
        });
    }
    Ok(ZoteroLibrary { dir: dir.to_path_buf(), items, collections, better_bibtex: false })
}

/// Better BibTeX keys by itemID: `citationkey` table (BBT ≥ 6) or the LokiJS JSON blob
/// of older versions (`better-bibtex` table, `better-bibtex.citekey`).
fn bbt_keys(conn: &Connection) -> rusqlite::Result<HashMap<i64, String>> {
    let mut out = HashMap::new();
    if table_exists(conn, "citationkey") {
        let mut st = conn.prepare("SELECT itemID, citationKey FROM citationkey")?;
        for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, key) = row?;
            if citekey::is_valid(&key) {
                out.insert(id, key);
            }
        }
    } else if table_exists(conn, "better-bibtex") {
        let data: Option<String> = conn
            .query_row("SELECT data FROM \"better-bibtex\" WHERE name = 'better-bibtex.citekey'", [], |r| r.get(0))
            .optional()?;
        if let Some(json) = data.and_then(|d| serde_json::from_str::<serde_json::Value>(&d).ok())
            && let Some(rows) = json.get("data").and_then(|d| d.as_array())
        {
            for r in rows {
                if let (Some(id), Some(key)) =
                    (r.get("itemID").and_then(|v| v.as_i64()), r.get("citekey").and_then(|v| v.as_str()))
                    && citekey::is_valid(key)
                {
                    out.insert(id, key.to_string());
                }
            }
        }
    }
    Ok(out)
}

/// `Key: value` line in Zotero's `extra`.
fn extra_value(extra: &str, key: &str) -> Option<String> {
    extra.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim().to_string()).filter(|v| !v.is_empty())
    })
}

impl ZItem {
    pub fn title(&self) -> &str {
        self.fields.get("title").map(String::as_str).unwrap_or("")
    }

    /// Existing PDF files of the item (stored, then linked).
    pub fn pdf_paths(&self, dir: &Path) -> Vec<PathBuf> {
        self.attachments.iter().filter_map(|a| attachment_path(dir, a)).filter(|p| p.is_file()).collect()
    }
}

fn attachment_path(dir: &Path, a: &ZAttachment) -> Option<PathBuf> {
    let path = a.path.as_deref()?;
    if let Some(name) = path.strip_prefix("storage:") {
        return Some(dir.join("storage").join(&a.key).join(name));
    }
    // `attachments:` paths are relative to a base dir set in Zotero's prefs: not resolvable here.
    if path.starts_with("attachments:") {
        return None;
    }
    let p = PathBuf::from(path);
    p.is_absolute().then_some(p)
}

/// Zotero item type → BibTeX entry type.
pub fn entry_type(item: &ZItem) -> &'static str {
    match item.type_name.as_str() {
        "journalArticle" | "magazineArticle" | "newspaperArticle" => "article",
        "conferencePaper" => "inproceedings",
        "book" => "book",
        "bookSection" | "encyclopediaArticle" | "dictionaryEntry" => "incollection",
        "thesis" => {
            let kind = item.fields.get("thesisType").map(|s| s.to_lowercase()).unwrap_or_default();
            if kind.contains("master") || kind.contains("diplom") || kind.contains("bachelor") {
                "mastersthesis"
            } else {
                "phdthesis"
            }
        }
        "report" => "techreport",
        "webpage" | "blogPost" | "forumPost" => "online",
        _ => "misc",
    }
}

fn first_field(item: &ZItem, names: &[&str]) -> Option<String> {
    names.iter().find_map(|n| item.fields.get(*n)).map(|s| clean_text(s)).filter(|s| !s.is_empty())
}

/// "2020-11-00 November 2020" / "2023-02-09" / "2009" → 2020 / 2023 / 2009.
fn year_of(date: &str) -> Option<i32> {
    let d: String = date.trim().chars().take(4).collect();
    (d.len() == 4 && d.chars().all(|c| c.is_ascii_digit())).then(|| d.parse().ok()).flatten()
}

fn parse_added(s: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%d %H:%M:%S").ok().map(|n| n.and_utc())
}

impl ZoteroLibrary {
    /// Papers (not attachments, notes, annotations, deleted items).
    pub fn papers(&self) -> impl Iterator<Item = &ZItem> {
        self.items.iter().filter(|i| !i.title().trim().is_empty())
    }

    /// Collection ids with all descendants.
    fn with_descendants(&self, roots: &[i64]) -> HashSet<i64> {
        let mut out: HashSet<i64> = roots.iter().copied().collect();
        loop {
            let before = out.len();
            for c in &self.collections {
                if let Some(p) = c.parent
                    && out.contains(&p)
                {
                    out.insert(c.id);
                }
            }
            if out.len() == before {
                return out;
            }
        }
    }

    /// Items to import for the selected collection ids (`[]` = everything).
    pub fn selected(&self, collections: &[String]) -> Vec<&ZItem> {
        if collections.is_empty() {
            return self.papers().collect();
        }
        let roots: Vec<i64> = collections.iter().filter_map(|c| c.parse().ok()).collect();
        let set = self.with_descendants(&roots);
        self.papers().filter(|i| i.collections.iter().any(|c| set.contains(c))).collect()
    }

    /// 01F preview: collections with item counts (incl. sub-collections) and the
    /// scan-local item indices, so the UI counts the union of a selection.
    pub fn scanned_collections(&self) -> Vec<ScannedCollection> {
        let papers: Vec<&ZItem> = self.papers().collect();
        let pos: HashMap<i64, u32> = papers.iter().enumerate().map(|(i, p)| (p.id, i as u32)).collect();
        let mut out = Vec::new();
        for c in self.ordered_collections() {
            let set = self.with_descendants(&[c.id]);
            let ids: Vec<u32> =
                papers.iter().filter(|p| p.collections.iter().any(|x| set.contains(x))).map(|p| pos[&p.id]).collect();
            let name = match self.depth(c) {
                0 => c.name.clone(),
                d => format!("{}{}", "  ".repeat(d), c.name),
            };
            out.push(ScannedCollection { id: c.id.to_string(), name, count: ids.len() as u32, items: ids });
        }
        out
    }

    fn depth(&self, c: &ZCollection) -> usize {
        let mut d = 0;
        let mut cur = c.parent;
        while let Some(p) = cur {
            d += 1;
            cur = self.collections.iter().find(|x| x.id == p).and_then(|x| x.parent);
            if d > 32 {
                break;
            }
        }
        d
    }

    /// Tree order: parents followed by their children (alphabetical per level).
    fn ordered_collections(&self) -> Vec<&ZCollection> {
        fn walk<'a>(lib: &'a ZoteroLibrary, parent: Option<i64>, out: &mut Vec<&'a ZCollection>) {
            for c in lib.collections.iter().filter(|c| c.parent == parent) {
                if out.iter().any(|x| x.id == c.id) {
                    continue;
                }
                out.push(c);
                walk(lib, Some(c.id), out);
            }
        }
        let mut out = Vec::new();
        walk(self, None, &mut out);
        out
    }

    pub fn pdf_count(&self) -> u32 {
        self.papers().filter(|i| !i.pdf_paths(&self.dir).is_empty()).count() as u32
    }

    pub fn annotation_count(&self) -> u32 {
        self.papers()
            .flat_map(|i| &i.attachments)
            .map(|a| a.annotations.iter().filter(|x| annotation_kind(x.kind).is_some()).count() as u32)
            .sum()
    }

    pub fn collection_name(&self, id: &str) -> Option<&str> {
        let id: i64 = id.parse().ok()?;
        self.collections.iter().find(|c| c.id == id).map(|c| c.name.as_str())
    }

    /// Map one item to a paper (Better BibTeX key kept; empty key = generate).
    pub fn to_imported(&self, item: &ZItem, annotations: bool) -> ImportedPaper {
        let added = parse_added(&item.added).unwrap_or_else(Utc::now);
        let mut p = PaperFile::new(item.citekey.as_deref().unwrap_or(""), added);
        p.title = clean_text(item.title());
        let authors: Vec<Author> =
            item.creators.iter().filter(|(k, _)| k == "author").map(|(_, a)| a.clone()).collect();
        p.authors = if authors.is_empty() { item.creators.iter().map(|(_, a)| a.clone()).collect() } else { authors };
        p.year = item.fields.get("date").and_then(|d| year_of(d));
        p.entry_type = entry_type(item).to_string();
        p.venue = first_field(
            item,
            &[
                "publicationTitle",
                "proceedingsTitle",
                "conferenceName",
                "bookTitle",
                "university",
                "institution",
                "websiteTitle",
                "repository",
                "publisher",
            ],
        );
        if p.entry_type == "book" {
            p.venue = first_field(item, &["publisher"]);
        }
        p.doi = first_field(item, &["DOI"]).map(|d| normalize_doi(&d));
        p.url = first_field(item, &["url"]);
        p.pages = first_field(item, &["pages"]).map(|x| super::crossref::bib_pages(&x));
        p.abstract_text = first_field(item, &["abstractNote"]);
        let arxiv = first_field(item, &["archiveID"])
            .and_then(|a| pdf::detect_arxiv(&a))
            .or_else(|| item.fields.get("extra").and_then(|e| pdf::detect_arxiv(e)))
            .or_else(|| p.url.as_deref().filter(|u| u.contains("arxiv.org")).and_then(pdf::detect_arxiv))
            .or_else(|| p.doi.as_deref().and_then(|d| d.strip_prefix("10.48550/arxiv.")).map(str::to_string));
        p.arxiv = arxiv.map(|a| normalize_arxiv(&a));
        if p.doi.as_deref().is_some_and(|d| d.starts_with("10.48550/")) {
            p.doi = None;
        }
        for (field, bib) in [("volume", "volume"), ("issue", "number"), ("place", "address"), ("edition", "edition")] {
            if let Some(v) = first_field(item, &[field]) {
                p.bibtex_extra.insert(bib.into(), v);
            }
        }
        if matches!(p.entry_type.as_str(), "inproceedings" | "incollection" | "techreport" | "article")
            && let Some(v) = first_field(item, &["publisher"])
        {
            p.bibtex_extra.insert("publisher".into(), v);
        }
        if p.entry_type == "mastersthesis" || p.entry_type == "phdthesis" {
            p.bibtex_extra.remove("publisher");
        }
        let pdfs = item.pdf_paths(&self.dir);
        let mut notes = Vec::new();
        if annotations {
            // Annotations of the attachments that exist, re-indexed to `pdfs`.
            let existing: Vec<&ZAttachment> = item
                .attachments
                .iter()
                .filter(|a| attachment_path(&self.dir, a).is_some_and(|p| p.is_file()))
                .collect();
            for (i, att) in existing.iter().enumerate() {
                for a in &att.annotations {
                    if let Some(n) = to_source_annotation(i, a) {
                        notes.push(n);
                    }
                }
            }
        }
        ImportedPaper {
            label: item.citekey.clone().unwrap_or_else(|| p.title.clone()),
            paper: p,
            pdfs,
            collections: item.collections.iter().map(|c| c.to_string()).collect(),
            annotations: notes,
        }
    }
}

/// Zotero annotation types: 1 highlight, 2 note, 3 image, 4 ink, 5 underline, 6 text.
fn annotation_kind(t: i64) -> Option<HighlightKind> {
    match t {
        1 | 5 => Some(HighlightKind::Text),
        3 => Some(HighlightKind::Area),
        _ => None,
    }
}

fn to_source_annotation(pdf: usize, a: &ZAnnotation) -> Option<SourceAnnotation> {
    let kind = annotation_kind(a.kind)?;
    let pos: serde_json::Value = serde_json::from_str(&a.position).ok()?;
    let page = pos.get("pageIndex")?.as_u64()? as u32;
    let rects: Vec<[f32; 4]> = pos
        .get("rects")?
        .as_array()?
        .iter()
        .filter_map(|r| {
            let r = r.as_array()?;
            let v: Vec<f32> = r.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]])
        })
        .collect();
    if rects.is_empty() {
        return None;
    }
    Some(SourceAnnotation {
        pdf,
        kind,
        color: nearest_color(a.color.as_deref().unwrap_or("#ffd400")),
        page,
        text: a.text.clone().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "),
        note: a.comment.clone().map(|c| clean_text(&c)).filter(|c| !c.is_empty()),
        rects,
        created: parse_added(&a.added).unwrap_or_else(Utc::now),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::HighlightColor;

    #[test]
    fn finds_a_data_folder_that_was_moved() {
        let profiles = tempfile::tempdir().unwrap();
        let profile = profiles.path().join("abc.default");
        std::fs::create_dir(&profile).unwrap();
        let moved = Path::new(r"D:\Bibliothek\Zotero");
        let prefs = [
            r#"user_pref("extensions.zotero.automaticSnapshots", false);"#,
            r#"user_pref("extensions.zotero.dataDir", "D:\\Bibliothek\\Zotero");"#,
            r#"user_pref("extensions.zotero.useDataDir", true);"#,
        ];
        std::fs::write(profile.join("prefs.js"), prefs.join("\r\n")).unwrap();
        assert_eq!(moved_dirs(profiles.path()), [moved]);
        assert!(moved_dirs(&profile).is_empty());
    }

    /// Build the fixture library (`fixtures/zotero/*.sql` + `storage/`) in a temp dir.
    pub fn fixture_dir(bbt: bool) -> tempfile::TempDir {
        let src = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/zotero"));
        let dir = tempfile::tempdir().unwrap();
        let conn = Connection::open(dir.path().join(DB_FILE)).unwrap();
        conn.execute_batch(&std::fs::read_to_string(src.join("zotero.sql")).unwrap()).unwrap();
        if bbt {
            let c = Connection::open(dir.path().join(BBT_FILE)).unwrap();
            c.execute_batch(&std::fs::read_to_string(src.join("better-bibtex.sql")).unwrap()).unwrap();
        }
        for entry in walk(&src.join("storage")) {
            let rel = entry.strip_prefix(&src).unwrap();
            let to = dir.path().join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(&entry, &to).unwrap();
        }
        dir
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
        }
        out
    }

    #[test]
    fn reads_items_collections_and_keys() {
        let dir = fixture_dir(true);
        assert_eq!(resolve_dir(Some(dir.path())).as_deref(), Some(dir.path()));
        assert_eq!(resolve_dir(Some(&dir.path().join(DB_FILE))).as_deref(), Some(dir.path()));
        assert_eq!(resolve_dir(Some(&dir.path().join("nope"))), None);
        let lib = open(dir.path()).unwrap();
        // Deleted, note and attachments are not papers.
        let titles: Vec<&str> = lib.papers().map(|i| i.title()).collect();
        assert_eq!(titles.len(), 6, "{titles:?}");
        assert!(!titles.contains(&"A Deleted Article"));
        assert!(lib.better_bibtex);
        assert_eq!(lib.pdf_count(), 2);
        assert_eq!(lib.annotation_count(), 3);

        let cols = lib.scanned_collections();
        let names: Vec<(&str, u32)> = cols.iter().map(|c| (c.name.as_str(), c.count)).collect();
        assert_eq!(names, vec![("Background", 3), ("  Web", 1), ("Retrieval", 2), ("Tools", 1)]);
        // Union of Retrieval + Tools = 2 items (Gadget is in both).
        let union: HashSet<u32> = cols[2].items.iter().chain(&cols[3].items).copied().collect();
        assert_eq!(union.len(), 2);
        assert_eq!(lib.selected(&["1".into(), "2".into()]).len(), 2);
        assert_eq!(lib.selected(&["3".into()]).len(), 3, "Background includes Web");
        assert_eq!(lib.selected(&[]).len(), 6);

        let by_title = |t: &str| lib.papers().find(|i| i.title().starts_with(t)).unwrap();
        let tool = lib.to_imported(by_title("External"), true);
        assert_eq!(tool.paper.citekey, "dunsmore2023external");
        assert_eq!(tool.paper.arxiv.as_deref(), Some("9912.11370"));
        assert_eq!(tool.paper.year, Some(2023));
        assert_eq!(tool.paper.entry_type, "misc");
        assert_eq!(tool.paper.venue.as_deref(), Some("arXiv"));
        let fams: Vec<&str> = tool.paper.authors.iter().map(|a| a.family.as_str()).collect();
        assert_eq!(fams, ["Dunsmore", "Selwyn", "Ulverston"]);
        assert_eq!(tool.pdfs.len(), 1);
        assert!(tool.pdfs[0].ends_with("storage/ATT00001/Dunsmore et al. - 2023 - Gadget.pdf"));
        assert_eq!(tool.annotations.len(), 3);
        let h = &tool.annotations[0];
        assert_eq!((h.page, h.color, h.kind), (0, HighlightColor::Yellow, HighlightKind::Text));
        assert_eq!(h.note.as_deref(), Some("Key claim"));
        // Sorted by Zotero's sortIndex (page, then position): the underline on page 2 is last.
        assert_eq!((tool.annotations[2].page, tool.annotations[2].color), (1, HighlightColor::Green));
        assert_eq!(tool.annotations[2].rects.len(), 2);
        assert!(tool.annotations.iter().any(|a| a.kind == HighlightKind::Area && a.color == HighlightColor::Blue));
        assert_eq!(tool.collections, vec!["1", "2"]);

        let dpr = lib.to_imported(by_title("Two-Tower"), false);
        assert_eq!(dpr.paper.citekey, "ballard2020dense");
        assert_eq!(dpr.paper.authors[0].family, "Ballard", "creators ordered by orderIndex");
        assert_eq!(dpr.paper.entry_type, "inproceedings");
        assert_eq!(dpr.paper.pages.as_deref(), Some("6372--6384"));
        assert_eq!(dpr.paper.doi.as_deref(), Some("10.5555/2020.1857"));
        assert!(dpr.paper.venue.as_deref().unwrap().starts_with("Proceedings of the 2020 Conference"));
        assert!(dpr.annotations.is_empty());

        let book = lib.to_imported(by_title("Foundations"), false);
        assert_eq!(book.paper.citekey, "harrow2009foundations", "Citation Key: in extra");
        assert_eq!(book.paper.authors.len(), 2, "editors are not authors");
        assert_eq!(book.paper.venue.as_deref(), Some("Pearson"));

        let thesis = lib.to_imported(by_title("Retrieval-Grounded Writing for Thesis"), false);
        assert_eq!(thesis.paper.entry_type, "mastersthesis");
        assert_eq!(thesis.paper.venue.as_deref(), Some("University of Münster"));
        assert_eq!(thesis.paper.citekey, "", "no key → generated on import");

        let web = lib.to_imported(by_title("Typst"), false);
        assert_eq!(web.paper.authors[0].family, "Typst GmbH");
        assert_eq!(web.paper.entry_type, "online");

        let linked = lib.to_imported(by_title("Linked"), false);
        assert!(linked.pdfs.is_empty(), "missing linked file");
        assert_eq!(linked.paper.bibtex_extra.get("volume").map(String::as_str), Some("29"));
        assert_eq!(linked.paper.bibtex_extra.get("number").map(String::as_str), Some("9"));
    }

    #[test]
    fn without_better_bibtex_and_legacy_store() {
        let dir = fixture_dir(false);
        let lib = open(dir.path()).unwrap();
        assert!(!lib.better_bibtex);
        assert!(
            lib.papers()
                .all(|i| i.title() != "External Interfaces Learned from Self-Labelled Text" || i.citekey.is_none())
        );

        // BBT 5 (LokiJS JSON in `better-bibtex.sqlite`).
        let c = Connection::open(dir.path().join(BBT_FILE)).unwrap();
        c.execute_batch(
            r#"CREATE TABLE "better-bibtex" (name TEXT PRIMARY KEY NOT NULL, data TEXT NOT NULL);
               INSERT INTO "better-bibtex" VALUES ('better-bibtex.citekey', '{"name":"citekey","data":[{"itemID":2,"itemKey":"DPRX0002","libraryID":1,"citekey":"dpr2020","pinned":false,"$loki":1}]}');"#,
        )
        .unwrap();
        drop(c);
        let lib = open(dir.path()).unwrap();
        assert!(lib.better_bibtex);
        assert_eq!(lib.items.iter().find(|i| i.id == 2).unwrap().citekey.as_deref(), Some("dpr2020"));
    }

    #[test]
    fn extra_and_years() {
        assert_eq!(extra_value("tex.x: 1\nCitation Key: abc2020\n", "citation key").as_deref(), Some("abc2020"));
        assert_eq!(year_of("2020-11-00 November 2020"), Some(2020));
        assert_eq!(year_of("n.d."), None);
    }
}

#[cfg(test)]
mod sandbox_tests {
    use super::*;

    fn fake_db(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(DB_FILE), b"sqlite").unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn finds_flatpak_and_snap_data_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        assert_eq!(default_dir_in(home), None);

        let flatpak = home.join(".var/app/org.zotero.Zotero/Zotero");
        fake_db(&flatpak);
        assert_eq!(default_dir_in(home).as_deref(), Some(flatpak.as_path()));

        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let snap = home.join("snap/zotero-snap/current/Zotero");
        fake_db(&snap);
        assert_eq!(default_dir_in(home).as_deref(), Some(snap.as_path()));

        // A plain `~/Zotero` wins over the sandboxed locations.
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        fake_db(&home.join("Zotero"));
        fake_db(&home.join(".var/app/org.zotero.Zotero/Zotero"));
        assert_eq!(default_dir_in(home).as_deref(), Some(home.join("Zotero").as_path()));
    }

    // On Windows Zotero's settings are not under `home`; `finds_a_data_folder_that_was_moved`
    // covers their path form.
    #[cfg(not(windows))]
    #[test]
    fn follows_a_data_dir_chosen_in_zotero_prefs() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let chosen = tmp.path().join("uni-ablage");
        fake_db(&chosen);
        let profile = if cfg!(target_os = "macos") {
            home.join("Library/Application Support/Zotero/Profiles/abc.default")
        } else {
            home.join(".zotero/zotero/abc.default")
        };
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(
            profile.join("prefs.js"),
            format!("user_pref(\"extensions.zotero.dataDir\", \"{}\");\n", chosen.display()),
        )
        .unwrap();
        assert_eq!(default_dir_in(home).as_deref(), Some(chosen.as_path()));
    }
}
