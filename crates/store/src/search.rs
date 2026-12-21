//! ⌘K research search (Issue 3 §8; owner: slice `search`).
//!
//! - Manuscript index: one `fts_manuscript` (+ `fts_manuscript_tri`) row per non-blank
//!   line of every `.typ` file (migration 0004), kept fresh by the app on open / save /
//!   `fs://changed`. Rows of a file occupy a contiguous rowid range (`manuscript_files`).
//! - Queries for the four research sections (Papers, Highlights, Notes, Manuscript) on a
//!   read connection, each returning its top `limit` hits + the total match count.
//!   Match positions are **char (code point) indices**, like nucleo's title matches.
//! - [`Latest`]: per-section "only the newest query runs" guard (stale queries are
//!   interrupted mid-statement and report `AppError::cancelled()`).

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, InterruptHandle, OptionalExtension, params};
use tw_core::{AppError, AppResult};

use crate::db::{DbResult, Store};
use crate::library::{etal_from_short, fold_char, fts_query, search_tokens};

// ── Query ──────────────────────────────────────────────────────────────────

/// A parsed palette query.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchQuery {
    /// Trimmed query without a leading `@` (cite keys).
    pub text: String,
    /// Lowercased words.
    pub tokens: Vec<String>,
    /// FTS5 MATCH: every token as a prefix phrase, AND-ed.
    pub fts: String,
}

impl SearchQuery {
    /// `None` when the query has no searchable word.
    pub fn parse(q: &str) -> Option<SearchQuery> {
        let text = q.trim().trim_start_matches('@').trim().to_string();
        let tokens = search_tokens(&text);
        if tokens.is_empty() {
            return None;
        }
        let fts = fts_query(&tokens, &[]);
        Some(SearchQuery { text, tokens, fts })
    }

    /// Trigram MATCH for substring search (`None` below 3 characters).
    fn trigram(&self) -> Option<String> {
        (self.text.chars().count() >= 3).then(|| format!("\"{}\"", self.text.replace('"', "\"\"")))
    }
}

/// Top hits of one section + how many matched in total.
#[derive(Debug, Clone, PartialEq)]
pub struct Hits<T> {
    pub items: Vec<T>,
    pub total: u32,
}

impl<T> Default for Hits<T> {
    fn default() -> Self {
        Hits { items: Vec::new(), total: 0 }
    }
}

// ── Text helpers (char indices) ────────────────────────────────────────────

fn folded(s: &str) -> Vec<char> {
    s.chars().map(fold_char).collect()
}

/// Char indices of `hay` covered by a token matching at a word start
/// (case- and diacritics-insensitive), sorted and unique.
pub fn word_matches(hay: &str, tokens: &[String]) -> Vec<u32> {
    let h = folded(hay);
    let toks: Vec<Vec<char>> = tokens.iter().map(|t| folded(t)).filter(|t| !t.is_empty()).collect();
    let mut hit = vec![false; h.len()];
    for i in 0..h.len() {
        if i > 0 && h[i - 1].is_alphanumeric() {
            continue;
        }
        for t in &toks {
            if i + t.len() <= h.len() && h[i..i + t.len()] == t[..] {
                hit[i..i + t.len()].iter_mut().for_each(|b| *b = true);
            }
        }
    }
    hit.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as u32).collect()
}

/// Char indices of every (folded) occurrence of `needle` in `hay`.
pub fn substring_matches(hay: &str, needle: &str) -> Vec<u32> {
    let h = folded(hay);
    let n = folded(needle);
    if n.is_empty() || n.len() > h.len() {
        return Vec::new();
    }
    let mut hit = vec![false; h.len()];
    for i in 0..=h.len() - n.len() {
        if h[i..i + n.len()] == n[..] {
            hit[i..i + n.len()].iter_mut().for_each(|b| *b = true);
        }
    }
    hit.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i as u32).collect()
}

/// A window of `text` (whitespace collapsed) around its first match: it starts at most
/// `before` chars ahead of the match, on a word boundary ("…which granularity works…"),
/// and is at most `max` chars long. Returns the window and its match indices.
pub fn excerpt(text: &str, matcher: impl Fn(&str) -> Vec<u32>, before: usize, max: usize) -> (String, Vec<u32>) {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = text.chars().collect();
    let all = matcher(&text);
    let first = all.first().map(|&i| i as usize).unwrap_or(0);
    let mut from = first.saturating_sub(before);
    if from > 0 {
        while from < first && chars[from - 1] != ' ' {
            from += 1;
        }
    }
    let to = (from + max).min(chars.len());
    let prefix = usize::from(from > 0);
    let mut s: String = chars[from..to].iter().collect();
    if from > 0 {
        s.insert(0, '…');
    }
    if to < chars.len() {
        s.push('…');
    }
    let m = all
        .into_iter()
        .map(|i| i as usize)
        .filter(|&i| i >= from && i < to)
        .map(|i| (i - from + prefix) as u32)
        .collect();
    (s, m)
}

/// The whole word of `text` at its first token match ("gran" → "granularity").
pub fn matched_word(text: &str, tokens: &[String]) -> Option<String> {
    let m = word_matches(text, tokens);
    let start = *m.first()? as usize;
    let word: String = text.chars().skip(start).take_while(|c| c.is_alphanumeric() || *c == '-').collect();
    (!word.is_empty()).then_some(word)
}

// ── Cancellation ───────────────────────────────────────────────────────────

/// "Only the newest query per slot matters": each [`Store::read_latest`] call takes a
/// generation; starting a newer one interrupts the running statement of the older
/// one, and an older one that has not started yet gives up before touching SQLite.
#[derive(Default)]
pub struct Latest {
    next: AtomicU64,
    newest: Mutex<HashMap<u8, u64>>,
    running: Mutex<HashMap<u8, (u64, InterruptHandle)>>,
}

/// Handed to query code: `stale()` is true once a newer query for the same slot started.
pub struct Ticket<'a> {
    latest: &'a Latest,
    slot: u8,
    generation: u64,
}

impl Ticket<'_> {
    pub fn stale(&self) -> bool {
        self.latest.newest.lock().expect("latest lock").get(&self.slot).is_some_and(|&g| g != self.generation)
    }

    /// `Err(cancelled)` when stale (use between statements).
    pub fn check(&self) -> AppResult<()> {
        if self.stale() { Err(AppError::cancelled()) } else { Ok(()) }
    }
}

impl Store {
    /// Run `f` on a read connection as the newest query of `slot` (see [`Latest`]).
    pub fn read_latest<T>(
        &self,
        latest: &Latest,
        slot: u8,
        f: impl FnOnce(&Connection, &Ticket) -> AppResult<T>,
    ) -> AppResult<T> {
        let generation = latest.next.fetch_add(1, Ordering::SeqCst) + 1;
        latest.newest.lock().expect("latest lock").insert(slot, generation);
        {
            // Interrupt the older query of this slot while it still holds its connection.
            let running = latest.running.lock().expect("latest lock");
            if let Some((g, h)) = running.get(&slot)
                && *g < generation
            {
                h.interrupt();
            }
        }
        let ticket = Ticket { latest, slot, generation };
        ticket.check()?;
        self.read(|c| {
            ticket.check()?;
            latest.running.lock().expect("latest lock").insert(slot, (generation, c.get_interrupt_handle()));
            let r = f(c, &ticket);
            {
                let mut running = latest.running.lock().expect("latest lock");
                if running.get(&slot).is_some_and(|(g, _)| *g == generation) {
                    running.remove(&slot);
                }
            }
            match r {
                Err(_) if ticket.stale() => Err(AppError::cancelled()),
                r => r,
            }
        })
    }
}

// ── Manuscript index ───────────────────────────────────────────────────────

/// One `.typ` file to (re)index.
#[derive(Debug, Clone)]
pub struct ManuscriptSource {
    /// Project-relative, `/`-separated.
    pub file: String,
    pub hash: String,
    pub text: String,
}

fn delete_file_rows(c: &Connection, project_id: &str, file: &str) -> rusqlite::Result<()> {
    let range: Option<(i64, i64)> = c
        .query_row(
            "SELECT first_row, last_row FROM manuscript_files WHERE project_id = ?1 AND file = ?2",
            params![project_id, file],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((a, b)) = range
        && b >= a
    {
        c.execute("DELETE FROM fts_manuscript WHERE rowid BETWEEN ?1 AND ?2", params![a, b])?;
        c.execute("DELETE FROM fts_manuscript_tri WHERE rowid BETWEEN ?1 AND ?2", params![a, b])?;
    }
    c.execute("DELETE FROM manuscript_files WHERE project_id = ?1 AND file = ?2", params![project_id, file])?;
    Ok(())
}

fn insert_file_rows(c: &Connection, project_id: &str, src: &ManuscriptSource) -> rusqlite::Result<()> {
    let next: i64 = c
        .query_row("SELECT rowid FROM fts_manuscript ORDER BY rowid DESC LIMIT 1", [], |r| r.get(0))
        .optional()?
        .unwrap_or(0)
        + 1;
    let mut row = next;
    {
        let mut word = c.prepare_cached(
            "INSERT INTO fts_manuscript (rowid, project_id, file, line, text) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut tri = c.prepare_cached(
            "INSERT INTO fts_manuscript_tri (rowid, project_id, file, line, text) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (i, line) in src.text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let n = (i + 1) as i64;
            word.execute(params![row, project_id, src.file, n, line])?;
            tri.execute(params![row, project_id, src.file, n, line])?;
            row += 1;
        }
    }
    c.execute(
        "INSERT INTO manuscript_files (project_id, file, hash, first_row, last_row) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![project_id, src.file, src.hash, next, row - 1],
    )?;
    Ok(())
}

impl Store {
    /// `file → content hash` of the indexed `.typ` files of a project.
    pub fn manuscript_hashes(&self, project_id: &str) -> AppResult<HashMap<String, String>> {
        let p = project_id.to_string();
        self.read(move |c| {
            let mut st = c.prepare_cached("SELECT file, hash FROM manuscript_files WHERE project_id = ?1").db()?;
            st.query_map([p], |r| Ok((r.get(0)?, r.get(1)?))).db()?.collect::<rusqlite::Result<_>>().db()
        })
    }

    /// Replace the lines of `files` and drop `removed` files, in one transaction.
    pub fn manuscript_apply(
        &self,
        project_id: &str,
        files: Vec<ManuscriptSource>,
        removed: Vec<String>,
    ) -> AppResult<()> {
        if files.is_empty() && removed.is_empty() {
            return Ok(());
        }
        let p = project_id.to_string();
        self.write(move |c| {
            let tx = c.transaction().db()?;
            for f in &removed {
                delete_file_rows(&tx, &p, f).db()?;
            }
            for f in &files {
                delete_file_rows(&tx, &p, &f.file).db()?;
                insert_file_rows(&tx, &p, f).db()?;
            }
            tx.commit().db()
        })
    }

    /// Drop the manuscript index of a project (forgotten / rebuild).
    pub fn manuscript_clear(&self, project_id: &str) -> AppResult<()> {
        let files: Vec<String> = self.manuscript_hashes(project_id)?.into_keys().collect();
        self.manuscript_apply(project_id, Vec::new(), files)
    }
}

// ── Papers ─────────────────────────────────────────────────────────────────

/// Why a paper matched (best reason; drives rank and the 00F secondary line).
#[derive(Debug, Clone, PartialEq)]
pub enum PaperReason {
    /// The query is the cite key.
    Key,
    Title,
    /// The cite key starts with the query.
    KeyPrefix,
    Authors,
    /// "granularity in 4 highlights".
    Highlights {
        count: u32,
        word: String,
    },
    /// "granularity in abstract".
    Abstract {
        word: String,
    },
    /// "granularity in full text".
    FullText {
        word: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaperHit {
    pub project_id: String,
    pub citekey: String,
    pub title: String,
    pub title_matches: Vec<u32>,
    /// "Abernathy et al."
    pub authors: String,
    pub year: Option<i32>,
    pub reason: PaperReason,
}

#[derive(Default)]
struct PaperCand {
    class: u8,
    score: f64,
    highlights: u32,
    highlight_text: Option<String>,
}

const MISSING_FILTER: &str = "JOIN projects pr ON pr.id = p.project_id AND pr.missing = 0";

fn upd(c: &mut HashMap<i64, PaperCand>, rowid: i64, class: u8, score: f64) {
    let e = c.entry(rowid).or_insert(PaperCand { class: u8::MAX, score: f64::MAX, ..Default::default() });
    if (class, score) < (e.class, e.score) {
        e.class = class;
        e.score = score;
    }
}

/// Papers: cite key (exact / prefix), title, authors, highlights, abstract, full text.
pub fn search_papers(
    c: &Connection,
    project_id: Option<&str>,
    q: &SearchQuery,
    limit: usize,
    t: &Ticket,
) -> AppResult<Hits<PaperHit>> {
    let mut cand: HashMap<i64, PaperCand> = HashMap::new();
    // Cite keys (no spaces in keys).
    if !q.text.contains(char::is_whitespace) {
        let like = format!("{}%", q.text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let mut st = c
            .prepare_cached(&format!(
                "SELECT p.rowid, p.citekey FROM papers p {MISSING_FILTER}
                 WHERE (?1 IS NULL OR p.project_id = ?1) AND p.citekey LIKE ?2 ESCAPE '\\' LIMIT 500"
            ))
            .db()?;
        let rows =
            st.query_map(params![project_id, like], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).db()?;
        for row in rows {
            let (id, key) = row.db()?;
            let class = if key.eq_ignore_ascii_case(&q.text) { 0 } else { 2 };
            upd(&mut cand, id, class, 0.0);
        }
    }
    t.check()?;
    // Fields, best column first: title 1, authors 3, abstract 5, full text 6.
    for (class, cols) in [(1u8, "{title}"), (3, "{authors}"), (5, "{abstract}"), (6, "")] {
        let m = if cols.is_empty() { q.fts.clone() } else { format!("{cols} : ({})", q.fts) };
        let mut st = c
            .prepare_cached(&format!(
                "SELECT f.rowid, bm25(fts_papers, 0, 0, 10.0, 4.0, 2.0, 1.0) FROM fts_papers f
                 JOIN papers p ON p.rowid = f.rowid {MISSING_FILTER}
                 WHERE fts_papers MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)"
            ))
            .db()?;
        let rows = st.query_map(params![m, project_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))).db()?;
        for row in rows {
            let (id, score) = row.db()?;
            upd(&mut cand, id, class, score);
        }
        t.check()?;
    }
    // Highlights per paper (class 4, more highlights first).
    {
        let mut st = c
            .prepare_cached(&format!(
                "SELECT p.rowid, COUNT(*), MIN(h.text) FROM fts_highlights f
                 JOIN highlights h ON h.rowid = f.rowid
                 JOIN papers p ON p.project_id = h.project_id AND p.citekey = h.citekey {MISSING_FILTER}
                 WHERE fts_highlights MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)
                 GROUP BY p.rowid"
            ))
            .db()?;
        let rows = st
            .query_map(params![fts_query(&q.tokens, &["text"]), project_id], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, u32>(1)?, r.get::<_, String>(2)?))
            })
            .db()?;
        for row in rows {
            let (id, n, text) = row.db()?;
            upd(&mut cand, id, 4, -(n as f64));
            let e = cand.get_mut(&id).expect("just inserted");
            e.highlights = n;
            e.highlight_text = Some(text);
        }
    }
    t.check()?;

    let mut ranked: Vec<(i64, PaperCand)> = cand.into_iter().collect();
    ranked.sort_by(|a, b| (a.1.class, a.1.score).partial_cmp(&(b.1.class, b.1.score)).unwrap().then(a.0.cmp(&b.0)));

    let mut detail =
        c.prepare_cached("SELECT project_id, citekey, title, authors_text, year FROM papers WHERE rowid = ?1").db()?;
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut items = Vec::new();
    let mut total = 0u32;
    for (rowid, cand) in ranked {
        let Some((pid, key, title, authors, year)) = detail
            .query_row([rowid], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<i32>>(4)?,
                ))
            })
            .optional()
            .db()?
        else {
            continue;
        };
        // All projects: one row per paper (the same key in several projects).
        if project_id.is_none() && !seen_keys.insert(key.clone()) {
            continue;
        }
        total += 1;
        if items.len() >= limit {
            continue;
        }
        let word = |col: usize| -> AppResult<String> {
            let s: Option<String> = c
                .query_row(
                    &format!(
                        "SELECT snippet(fts_papers, {col}, char(2), char(3), '', 4) FROM fts_papers
                         WHERE fts_papers MATCH ?1 AND rowid = ?2"
                    ),
                    params![q.fts, rowid],
                    |r| r.get(0),
                )
                .optional()
                .db()?;
            Ok(s.and_then(|s| {
                let a = s.find('\u{2}')? + 1;
                let b = s[a..].find('\u{3}')? + a;
                Some(s[a..b].to_string())
            })
            .unwrap_or_else(|| q.text.clone()))
        };
        let reason = match cand.class {
            0 => PaperReason::Key,
            1 => PaperReason::Title,
            2 => PaperReason::KeyPrefix,
            3 => PaperReason::Authors,
            4 => PaperReason::Highlights {
                count: cand.highlights,
                word: cand
                    .highlight_text
                    .as_deref()
                    .and_then(|h| matched_word(h, &q.tokens))
                    .unwrap_or_else(|| q.text.clone()),
            },
            5 => PaperReason::Abstract { word: word(4)? },
            _ => PaperReason::FullText { word: word(5)? },
        };
        items.push(PaperHit {
            project_id: pid,
            citekey: key,
            title_matches: word_matches(&title, &q.tokens),
            title,
            authors: etal_from_short(&authors),
            year,
            reason,
        });
    }
    Ok(Hits { items, total })
}

// ── Highlights ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct HighlightHit {
    pub project_id: String,
    pub citekey: String,
    pub id: String,
    /// 0-based.
    pub page: u32,
    /// `yellow` | `green` | `blue` | `pink` …
    pub color: String,
    /// Excerpt of the highlighted text and its matches.
    pub text: String,
    pub matches: Vec<u32>,
    /// "Abernathy et al."
    pub authors: String,
    pub year: Option<i32>,
}

/// Highlights (text + note). Ranked by paper (most matching highlights first), then in
/// reading order (page) inside a paper.
pub fn search_highlights(
    c: &Connection,
    project_id: Option<&str>,
    q: &SearchQuery,
    limit: usize,
    t: &Ticket,
) -> AppResult<Hits<HighlightHit>> {
    let mut st = c
        .prepare_cached(&format!(
            "SELECT h.project_id, h.citekey, h.id, h.page, h.color, h.text, p.authors_text, p.year,
                    bm25(fts_highlights, 0, 0, 0, 2.0, 1.0)
             FROM fts_highlights f
             JOIN highlights h ON h.rowid = f.rowid
             JOIN papers p ON p.project_id = h.project_id AND p.citekey = h.citekey {MISSING_FILTER}
             WHERE fts_highlights MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)"
        ))
        .db()?;
    type Row = (String, String, String, u32, String, String, String, Option<i32>, f64);
    let rows: Vec<Row> = st
        .query_map(params![fts_query(&q.tokens, &["text", "note"]), project_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
        })
        .db()?
        .collect::<rusqlite::Result<_>>()
        .db()?;
    t.check()?;
    let total = rows.len() as u32;
    // Per paper: number of hits and best bm25.
    let mut per_paper: HashMap<(&str, &str), (u32, f64)> = HashMap::new();
    for r in &rows {
        let e = per_paper.entry((&r.0, &r.1)).or_insert((0, f64::MAX));
        e.0 += 1;
        e.1 = e.1.min(r.8);
    }
    let mut order: Vec<&Row> = rows.iter().collect();
    order.sort_by(|a, b| {
        let pa = per_paper[&(a.0.as_str(), a.1.as_str())];
        let pb = per_paper[&(b.0.as_str(), b.1.as_str())];
        pb.0.cmp(&pa.0).then(pa.1.total_cmp(&pb.1)).then(a.1.cmp(&b.1)).then(a.3.cmp(&b.3)).then(a.8.total_cmp(&b.8))
    });
    let items = order
        .into_iter()
        .take(limit)
        .map(|r| {
            let (text, matches) = excerpt(&r.5, |s| word_matches(s, &q.tokens), 60, 220);
            HighlightHit {
                project_id: r.0.clone(),
                citekey: r.1.clone(),
                id: r.2.clone(),
                page: r.3,
                color: r.4.clone(),
                text,
                matches,
                authors: etal_from_short(&r.6),
                year: r.7,
            }
        })
        .collect();
    Ok(Hits { items, total })
}

// ── Notes ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct NoteSearchHit {
    pub project_id: String,
    pub id: String,
    pub title: String,
    pub title_matches: Vec<u32>,
    /// Body excerpt around the first match ("…which granularity works better…").
    pub excerpt: String,
    pub excerpt_matches: Vec<u32>,
    pub updated: DateTime<Utc>,
}

/// Notes (title + body), bm25 with titles weighted 3×.
pub fn search_notes(
    c: &Connection,
    project_id: Option<&str>,
    q: &SearchQuery,
    limit: usize,
    t: &Ticket,
) -> AppResult<Hits<NoteSearchHit>> {
    let total: u32 = c
        .prepare_cached(
            "SELECT COUNT(*) FROM fts_notes f JOIN projects pr ON pr.id = f.project_id AND pr.missing = 0
             WHERE fts_notes MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)",
        )
        .db()?
        .query_row(params![q.fts, project_id], |r| r.get(0))
        .db()?;
    t.check()?;
    let mut st = c
        .prepare_cached(
            "SELECT n.project_id, n.id, n.title, n.plain, n.updated, bm25(fts_notes, 0, 0, 3.0, 1.0) AS rank
             FROM fts_notes f
             JOIN notes n ON n.project_id = f.project_id AND n.id = f.note_id
             JOIN projects pr ON pr.id = n.project_id AND pr.missing = 0
             WHERE fts_notes MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)
             ORDER BY rank, n.updated DESC LIMIT ?3",
        )
        .db()?;
    let items = st
        .query_map(params![q.fts, project_id, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })
        .db()?
        .map(|row| {
            let (pid, id, title, plain, updated) = row.db()?;
            let (excerpt, excerpt_matches) = excerpt(&plain, |s| word_matches(s, &q.tokens), 12, 160);
            Ok(NoteSearchHit {
                project_id: pid,
                id,
                title_matches: word_matches(&title, &q.tokens),
                title,
                excerpt,
                excerpt_matches,
                updated: DateTime::parse_from_rfc3339(&updated).map(|d| d.with_timezone(&Utc)).unwrap_or_default(),
            })
        })
        .collect::<AppResult<Vec<_>>>()?;
    Ok(Hits { items, total })
}

// ── Manuscript ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct ManuscriptHit {
    pub project_id: String,
    pub file: String,
    /// 1-based.
    pub line: u32,
    /// The line (indentation removed; long lines cut around the match).
    pub text: String,
    pub matches: Vec<u32>,
}

/// Every match of the line sits in markup (`<tab:x>` label, `@ref`, `#func`, a `//`
/// comment): such lines rank after prose and table text.
fn markup_only(text: &str, matches: &[u32]) -> bool {
    if matches.is_empty() {
        return false;
    }
    let chars: Vec<char> = text.chars().collect();
    let comment = text.find("//").map(|b| text[..b].chars().count());
    let mut starts = Vec::new();
    for (k, &m) in matches.iter().enumerate() {
        if k == 0 || matches[k - 1] + 1 != m {
            starts.push(m as usize);
        }
    }
    starts.iter().all(|&s| {
        comment.is_some_and(|c| s >= c) || (s > 0 && matches!(chars[s - 1], '<' | '@' | ':' | '#' | '.' | '-' | '_'))
    })
}

/// Lines of the `.typ` files: word-prefix hits (bm25; markup-only lines last), then
/// substring hits from the trigram table ("ularity").
pub fn search_manuscript(
    c: &Connection,
    project_id: Option<&str>,
    q: &SearchQuery,
    limit: usize,
    t: &Ticket,
) -> AppResult<Hits<ManuscriptHit>> {
    type Row = (i64, String, String, u32, String, f64);
    let map = |r: &rusqlite::Row| -> rusqlite::Result<Row> {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
    };
    let mut word: Vec<Row> = c
        .prepare_cached(
            "SELECT f.rowid, f.project_id, f.file, f.line, f.text, bm25(fts_manuscript) FROM fts_manuscript f
             JOIN projects pr ON pr.id = f.project_id AND pr.missing = 0
             WHERE fts_manuscript MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)",
        )
        .db()?
        .query_map(params![q.fts, project_id], map)
        .db()?
        .collect::<rusqlite::Result<_>>()
        .db()?;
    t.check()?;
    let mut ranked: Vec<(u8, f64, Row, Vec<u32>)> = word
        .drain(..)
        .map(|r| {
            let m = word_matches(&r.4, &q.tokens);
            let class = u8::from(markup_only(&r.4, &m));
            (class, r.5, r, m)
        })
        .collect();
    if let Some(tri) = q.trigram() {
        let seen: HashSet<i64> = ranked.iter().map(|r| r.2.0).collect();
        let rows: Vec<Row> = c
            .prepare_cached(
                "SELECT f.rowid, f.project_id, f.file, f.line, f.text, 0.0 FROM fts_manuscript_tri f
                 JOIN projects pr ON pr.id = f.project_id AND pr.missing = 0
                 WHERE fts_manuscript_tri MATCH ?1 AND (?2 IS NULL OR f.project_id = ?2)",
            )
            .db()?
            .query_map(params![tri, project_id], map)
            .db()?
            .collect::<rusqlite::Result<_>>()
            .db()?;
        for r in rows.into_iter().filter(|r| !seen.contains(&r.0)) {
            let m = substring_matches(&r.4, &q.text);
            ranked.push((2, 0.0, r, m));
        }
        t.check()?;
    }
    let total = ranked.len() as u32;
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.2.cmp(&b.2.2)).then(a.2.3.cmp(&b.2.3)));
    let items = ranked
        .into_iter()
        .take(limit)
        .map(|(class, _, r, _)| {
            let line = r.4.trim_start();
            let (text, matches) = if class == 2 {
                excerpt(line, |s| substring_matches(s, &q.text), 40, 140)
            } else {
                excerpt(line, |s| word_matches(s, &q.tokens), 40, 140)
            };
            ManuscriptHit { project_id: r.1, file: r.2, line: r.3, text, matches }
        })
        .collect();
    Ok(Hits { items, total })
}

#[cfg(test)]
mod tests;
