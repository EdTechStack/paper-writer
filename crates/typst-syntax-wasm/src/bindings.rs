//! wasm-bindgen exports (wasm32 only). Byte offsets throughout.

use wasm_bindgen::prelude::*;

use crate::Tree;

/// Handle to an incrementally parsed document (`parse(text)`).
#[wasm_bindgen(js_name = SyntaxTree)]
pub struct SyntaxTree(Tree);

/// Parse `text` into a new tree.
#[wasm_bindgen]
pub fn parse(text: &str) -> SyntaxTree {
    SyntaxTree(Tree::new(text))
}

#[wasm_bindgen(js_class = SyntaxTree)]
impl SyntaxTree {
    /// Replace `from..to` with `insert`; returns `[reparsedStart, reparsedEnd]`.
    pub fn edit(&mut self, from: usize, to: usize, insert: &str) -> Vec<u32> {
        let r = self.0.edit(from, to, insert);
        vec![r.start as u32, r.end as u32]
    }

    /// Replace the whole text (cheap when most of it is unchanged).
    pub fn replace(&mut self, text: &str) {
        self.0.replace(text);
    }

    /// `[start, end, tag]*` for the nodes intersecting `from..to`.
    pub fn highlight(&self, from: usize, to: usize) -> Vec<u32> {
        self.0.highlight(from, to)
    }

    /// True when the byte offset sits in prose (not code, raw, math, comment, heading, ref or a named-arg block).
    #[wasm_bindgen(js_name = proseAt)]
    pub fn prose_at(&self, byte: usize) -> bool {
        self.0.prose_at(byte)
    }

    /// `[from, to]*` foldable ranges (heading sections and multi-line blocks).
    #[wasm_bindgen(js_name = foldRanges)]
    pub fn fold_ranges(&self) -> Vec<u32> {
        self.0.fold_ranges()
    }

    /// Headings as JSON (see `Tree::outline_json`).
    pub fn outline(&self) -> String {
        self.0.outline_json()
    }

    #[wasm_bindgen(js_name = utf16ToByte)]
    pub fn utf16_to_byte(&self, utf16: usize) -> usize {
        self.0.utf16_to_byte(utf16)
    }

    #[wasm_bindgen(js_name = byteToUtf16)]
    pub fn byte_to_utf16(&self, byte: usize) -> usize {
        self.0.byte_to_utf16(byte)
    }

    #[wasm_bindgen(getter)]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn text(&self) -> String {
        self.0.text().to_string()
    }
}

/// One-shot outline of `text` (no tree kept).
#[wasm_bindgen]
pub fn outline(text: &str) -> String {
    Tree::new(text).outline_json()
}
