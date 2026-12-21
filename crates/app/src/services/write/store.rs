//! `DocumentStore`: authoritative text of every open file (ropey), per-file
//! revisions, change batches, and **the** UTF-16 ⇄ byte conversion (Issue 2
//! §11: CodeMirror speaks UTF-16 code units, Typst speaks bytes; nothing else
//! in the app converts).

use std::collections::HashMap;
use std::ops::Range;

use ropey::Rope;
use tw_core::{AppError, AppResult};

use super::journal::Journal;
use crate::commands::write::{DocChange, DocSnapshot};

/// A byte edit against the text *before* its batch (`doc_tools::Edit`).
pub type ByteEdit = doc_tools::Edit;

// ── Offset conversion (the one place) ───────────────────────────────────────

/// UTF-16 offset → byte offset in a rope. Offsets inside a surrogate pair
/// round down to the start of the character. `None` past the end.
pub fn rope_utf16_to_byte(rope: &Rope, utf16: u32) -> Option<usize> {
    let u = utf16 as usize;
    if u > rope.len_utf16_cu() {
        return None;
    }
    Some(rope.char_to_byte(rope.utf16_cu_to_char(u)))
}

/// Byte offset → UTF-16 offset in a rope (clamped; non-boundaries round down).
pub fn rope_byte_to_utf16(rope: &Rope, byte: usize) -> u32 {
    let b = byte.min(rope.len_bytes());
    rope.char_to_utf16_cu(rope.byte_to_char(b)) as u32
}

/// UTF-16 offset → byte offset in a string (same rules as the rope version).
pub fn str_utf16_to_byte(text: &str, utf16: u32) -> Option<usize> {
    let mut u = 0u32;
    for (i, c) in text.char_indices() {
        let next = u + c.len_utf16() as u32;
        if utf16 < next {
            return Some(i);
        }
        u = next;
    }
    (utf16 == u).then_some(text.len())
}

/// Byte offset → UTF-16 offset in a string (clamped; non-boundaries round down).
pub fn str_byte_to_utf16(text: &str, byte: usize) -> u32 {
    let mut b = byte.min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    text[..b].encode_utf16().count() as u32
}

/// 1-based line and 1-based UTF-16 column of a byte offset.
pub fn str_line_col(text: &str, byte: usize) -> (u32, u32) {
    let mut b = byte.min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    let before = &text[..b];
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line = before.matches('\n').count() as u32 + 1;
    let col = before[line_start..].encode_utf16().count() as u32 + 1;
    (line, col)
}

/// Byte edits (original coordinates) → UTF-16 changes, sorted ascending.
pub fn byte_edits_to_changes(text: &str, edits: &[ByteEdit]) -> Vec<DocChange> {
    let mut changes: Vec<DocChange> = edits
        .iter()
        .map(|e| DocChange {
            from: str_byte_to_utf16(text, e.range.start),
            to: str_byte_to_utf16(text, e.range.end),
            insert: e.text.clone(),
        })
        .collect();
    changes.sort_by_key(|c| (c.from, c.to));
    changes
}

// ── Documents ───────────────────────────────────────────────────────────────

/// FNV-1a 64 of the content (+ length): recognises our own writes and journal bases.
pub fn content_hash(text: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (text.len() as u64).rotate_left(32)
}

pub struct Doc {
    pub rope: Rope,
    pub rev: u64,
    /// Buffer differs from what we last loaded from / wrote to disk.
    pub dirty: bool,
    /// Hash of the disk content as we last saw it (load, save, accepted reload).
    pub disk_hash: u64,
    /// The disk changed under a dirty buffer ("Reload · Keep mine").
    pub conflict: bool,
    /// Crash journal of edits since the last write (only while dirty).
    pub journal: Option<Journal>,
}

impl Doc {
    pub fn new(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            rev: 0,
            dirty: false,
            disk_hash: content_hash(text),
            conflict: false,
            journal: None,
        }
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn snapshot(&self, path: &str) -> DocSnapshot {
        DocSnapshot {
            path: path.to_string(),
            text: self.text(),
            rev: self.rev,
            dirty: self.dirty,
            conflict: self.conflict,
        }
    }

    /// Convert a CodeMirror change batch (UTF-16, positions before the batch,
    /// ascending, non-overlapping) to byte edits in the same coordinates.
    pub fn changes_to_byte_edits(&self, changes: &[DocChange]) -> AppResult<Vec<ByteEdit>> {
        let mut prev_to = 0u32;
        let mut out = Vec::with_capacity(changes.len());
        for (i, c) in changes.iter().enumerate() {
            if c.from > c.to || (i > 0 && c.from < prev_to) {
                return Err(AppError::invalid("Change batch is not sorted or overlaps"));
            }
            prev_to = c.to;
            let start = rope_utf16_to_byte(&self.rope, c.from);
            let end = rope_utf16_to_byte(&self.rope, c.to);
            match (start, end) {
                (Some(start), Some(end)) => out.push(ByteEdit { range: start..end, text: c.insert.clone() }),
                _ => return Err(AppError::conflict("Change is outside the document").with_detail(format!("{c:?}"))),
            }
        }
        Ok(out)
    }

    /// Apply byte edits (original coordinates, non-overlapping, any order).
    /// Returns the edits as the engine expects them: sequential, i.e. sorted
    /// descending so every edit's original coordinates stay valid.
    pub fn apply_byte_edits(&mut self, edits: &[ByteEdit]) -> AppResult<Vec<engine_host::TextEdit>> {
        let mut sorted: Vec<&ByteEdit> = edits.iter().collect();
        sorted.sort_by_key(|e| (e.range.start, e.range.end));
        let len = self.rope.len_bytes();
        let mut prev_end = 0;
        for e in &sorted {
            let Range { start, end } = e.range;
            if start > end || end > len || start < prev_end {
                return Err(AppError::invalid("Edit is outside the document or overlaps"));
            }
            if !self.is_boundary(start) || !self.is_boundary(end) {
                return Err(AppError::invalid("Edit splits a character"));
            }
            prev_end = end;
        }
        let mut engine_edits = Vec::with_capacity(sorted.len());
        for e in sorted.into_iter().rev() {
            let cs = self.rope.byte_to_char(e.range.start);
            let ce = self.rope.byte_to_char(e.range.end);
            if ce > cs {
                self.rope.remove(cs..ce);
            }
            if !e.text.is_empty() {
                self.rope.insert(cs, &e.text);
            }
            engine_edits.push(engine_host::TextEdit {
                start: e.range.start as u32,
                end: e.range.end as u32,
                text: e.text.clone(),
            });
        }
        self.rev += 1;
        self.dirty = true;
        Ok(engine_edits)
    }

    fn is_boundary(&self, byte: usize) -> bool {
        byte == self.rope.len_bytes() || self.rope.char_to_byte(self.rope.byte_to_char(byte)) == byte
    }

    /// Replace the whole buffer (reload from disk, conflict resolution).
    pub fn replace_all(&mut self, text: &str) {
        self.rope = Rope::from_str(text);
        self.rev += 1;
    }
}

/// The open documents of one project, keyed by project-relative path.
#[derive(Default)]
pub struct DocumentStore {
    pub docs: HashMap<String, Doc>,
}

impl DocumentStore {
    pub fn get(&self, path: &str) -> Option<&Doc> {
        self.docs.get(path)
    }
    pub fn get_mut(&mut self, path: &str) -> Option<&mut Doc> {
        self.docs.get_mut(path)
    }
    pub fn dirty_paths(&self) -> Vec<String> {
        let mut v: Vec<String> = self.docs.iter().filter(|(_, d)| d.dirty).map(|(p, _)| p.clone()).collect();
        v.sort();
        v
    }
}

/// Validate a project-relative path from the UI (no `..`, no absolute paths).
pub fn check_rel_path(path: &str) -> AppResult<()> {
    let bad = path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains(':')
        || path.split('/').any(|s| s.is_empty() || s == "." || s == "..");
    if bad {
        return Err(AppError::invalid("Invalid project path").with_detail(path.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ch(from: u32, to: u32, insert: &str) -> DocChange {
        DocChange { from, to, insert: insert.into() }
    }

    #[test]
    fn utf16_byte_conversion_handles_surrogates_and_multibyte() {
        let s = "aé😀b"; // a(1B,1u) é(2B,1u) 😀(4B,2u) b
        let r = Rope::from_str(s);
        assert_eq!(rope_utf16_to_byte(&r, 0), Some(0));
        assert_eq!(rope_utf16_to_byte(&r, 2), Some(3));
        assert_eq!(rope_utf16_to_byte(&r, 3), Some(3), "inside the surrogate pair rounds down");
        assert_eq!(rope_utf16_to_byte(&r, 4), Some(7));
        assert_eq!(rope_utf16_to_byte(&r, 5), Some(8));
        assert_eq!(rope_utf16_to_byte(&r, 6), None);
        assert_eq!(rope_byte_to_utf16(&r, 7), 4);
        assert_eq!(str_utf16_to_byte(s, 3), Some(3));
        assert_eq!(str_utf16_to_byte(s, 4), Some(7));
        assert_eq!(str_byte_to_utf16(s, 5), 2, "byte inside 😀 rounds down");
        assert_eq!(str_line_col("ab\ncé😀d", 10), (2, 5));
    }

    #[test]
    fn applies_a_codemirror_batch() {
        let mut d = Doc::new("Hello wörld\nline two");
        let edits = d.changes_to_byte_edits(&[ch(0, 5, "Hi"), ch(6, 11, "there"), ch(20, 20, "!")]).unwrap();
        d.apply_byte_edits(&edits).unwrap();
        assert_eq!(d.text(), "Hi there\nline two!");
        assert_eq!(d.rev, 1);
        assert!(d.dirty);
    }

    #[test]
    fn rejects_bad_batches() {
        let d = Doc::new("abc");
        assert!(d.changes_to_byte_edits(&[ch(2, 3, ""), ch(0, 1, "")]).is_err(), "unsorted");
        assert!(d.changes_to_byte_edits(&[ch(0, 9, "")]).is_err(), "out of range");
        let mut d = Doc::new("é");
        assert!(d.apply_byte_edits(&[ByteEdit { range: 1..2, text: String::new() }]).is_err(), "splits a char");
    }

    #[test]
    fn engine_edits_are_sequentially_valid() {
        let mut d = Doc::new("one two three");
        let edits = d.changes_to_byte_edits(&[ch(0, 3, "1"), ch(8, 13, "3")]).unwrap();
        let seq = d.apply_byte_edits(&edits).unwrap();
        let mut t = "one two three".to_string();
        for e in seq {
            t.replace_range(e.start as usize..e.end as usize, &e.text);
        }
        assert_eq!(t, d.text());
    }

    #[test]
    fn rel_paths() {
        assert!(check_rel_path("chapters/03-retrieval.typ").is_ok());
        for bad in ["", "/etc/passwd", "../x", "a/../b", "a//b", "C:/x", "a\\b"] {
            assert!(check_rel_path(bad).is_err(), "{bad}");
        }
    }

    /// Reference model: apply UTF-16 changes on a `Vec<u16>`.
    fn apply_utf16(text: &str, changes: &[DocChange]) -> String {
        let mut units: Vec<u16> = text.encode_utf16().collect();
        for c in changes.iter().rev() {
            let ins: Vec<u16> = c.insert.encode_utf16().collect();
            units.splice(c.from as usize..c.to as usize, ins);
        }
        String::from_utf16(&units).unwrap()
    }

    fn arb_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            prop_oneof![Just("a"), Just("é"), Just("😀"), Just("\n"), Just(" "), Just("中")],
            0..40,
        )
        .prop_map(|v| v.concat())
    }

    proptest! {
        #[test]
        fn store_matches_utf16_model(text in arb_text(), cuts in proptest::collection::vec((0usize..100, 0usize..4, arb_text()), 0..6)) {
            // Build a valid batch on char boundaries of `text`.
            let bounds: Vec<u32> = {
                let mut v = vec![0u32];
                let mut u = 0;
                for c in text.chars() { u += c.len_utf16() as u32; v.push(u); }
                v
            };
            let mut points: Vec<(usize, usize, String)> = cuts.into_iter().map(|(p, l, s)| {
                let a = p % bounds.len();
                (a, (a + l).min(bounds.len() - 1), s)
            }).collect();
            points.sort_by_key(|p| (p.0, p.1));
            let mut changes = Vec::new();
            let mut last = 0;
            for (a, b, s) in points {
                if a < last { continue; }
                changes.push(DocChange { from: bounds[a], to: bounds[b], insert: s });
                last = b.max(a + 1);
            }
            let mut d = Doc::new(&text);
            let edits = d.changes_to_byte_edits(&changes).unwrap();
            let seq = d.apply_byte_edits(&edits).unwrap();
            prop_assert_eq!(d.text(), apply_utf16(&text, &changes));
            // The engine's sequential edits give the same text.
            let mut t = text.clone();
            for e in seq { t.replace_range(e.start as usize..e.end as usize, &e.text); }
            prop_assert_eq!(t, d.text());
            // And converting back yields the original UTF-16 changes.
            prop_assert_eq!(byte_edits_to_changes(&text, &edits), changes);
        }

        #[test]
        fn conversions_round_trip(text in arb_text(), u in 0u32..120) {
            let rope = Rope::from_str(&text);
            let a = rope_utf16_to_byte(&rope, u);
            prop_assert_eq!(a, str_utf16_to_byte(&text, u));
            if let Some(b) = a {
                prop_assert!(text.is_char_boundary(b));
                let back = rope_byte_to_utf16(&rope, b);
                prop_assert_eq!(back, str_byte_to_utf16(&text, b));
                prop_assert!(back <= u && u - back <= 1);
            }
        }
    }
}
