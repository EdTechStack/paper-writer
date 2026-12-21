//! Document parts before and after the main text (Issue 2b §B9).
//!
//! `config.parts-before` / `config.parts-after` hold part keys in reading
//! order; the on/off state stays in `config.front-matter.<key>`. Every part of
//! the template appears in exactly one of them (fixed parts first on their
//! side, as the templates render them). Issue 2 projects have neither array:
//! their movable parts follow the key order of `config.front-matter`, and a
//! part whose default side is "after" (the declaration) is after the main text
//! while it is the last of them. [`migration`] writes that order as arrays.

use crate::config::{self, ConfigDoc, ConfigEdit, ConfigError, ConfigValue};
use crate::package::{FrontMatterItem, Side, TemplateManifest};

pub const BEFORE_KEY: &str = "parts-before";
pub const AFTER_KEY: &str = "parts-after";

/// Part keys on each side of the main text, in reading order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub before: Vec<String>,
    pub after: Vec<String>,
}

impl Layout {
    pub fn side_of(&self, key: &str) -> Option<Side> {
        if self.before.iter().any(|k| k == key) {
            Some(Side::Before)
        } else if self.after.iter().any(|k| k == key) {
            Some(Side::After)
        } else {
            None
        }
    }

    /// Before parts, then after parts.
    pub fn reading_order(&self) -> impl Iterator<Item = (&str, Side)> {
        self.before
            .iter()
            .map(|k| (k.as_str(), Side::Before))
            .chain(self.after.iter().map(|k| (k.as_str(), Side::After)))
    }
}

fn str_items(doc: &ConfigDoc, key: &str) -> Option<Vec<String>> {
    match &doc.get(key)?.value {
        ConfigValue::Array(items) => Some(
            items.iter().filter_map(|v| if let ConfigValue::Str(s) = v { Some(s.clone()) } else { None }).collect(),
        ),
        ConfigValue::Str(s) => Some(vec![s.clone()]),
        ConfigValue::None | ConfigValue::Auto => Some(vec![]),
        _ => None,
    }
}

/// Whether the config already has `parts-before` or `parts-after`.
pub fn has_arrays(doc: &ConfigDoc) -> bool {
    doc.get(BEFORE_KEY).is_some() || doc.get(AFTER_KEY).is_some()
}

/// Normalize a requested order: unknown keys and keys on a side the template
/// forbids are dropped, duplicates removed, fixed parts first on their side,
/// missing parts appended on their default side (template order).
pub fn normalize(t: &TemplateManifest, before: &[String], after: &[String]) -> Layout {
    let item = |k: &str| t.front_matter.iter().find(|i| i.key == k);
    let mut out = Layout::default();
    let fixed = |side: Side| -> Vec<String> {
        t.front_matter.iter().filter(|i| !i.movable && i.default_side() == side).map(|i| i.key.clone()).collect()
    };
    out.before = fixed(Side::Before);
    out.after = fixed(Side::After);
    for (keys, side) in [(before, Side::Before), (after, Side::After)] {
        for k in keys {
            let Some(i) = item(k) else { continue };
            if !i.movable || !i.allows(side) || out.side_of(k).is_some() {
                continue;
            }
            match side {
                Side::Before => out.before.push(k.clone()),
                Side::After => out.after.push(k.clone()),
            }
        }
    }
    for i in &t.front_matter {
        if out.side_of(&i.key).is_some() {
            continue;
        }
        match i.default_side() {
            Side::Before => out.before.push(i.key.clone()),
            Side::After => out.after.push(i.key.clone()),
        }
    }
    out
}

/// Issue 2 order: movable parts in the key order of `front-matter`, then the
/// rest in template order; a trailing part that defaults to "after" is after.
fn legacy(t: &TemplateManifest, doc: Option<&ConfigDoc>) -> Layout {
    let fm_keys: Vec<String> = doc
        .map(|d| d.entries.iter().filter_map(|e| e.key.strip_prefix("front-matter.")).map(str::to_string).collect())
        .unwrap_or_default();
    let either = |i: &&FrontMatterItem| i.movable && i.allows(Side::Before) && i.allows(Side::After);
    let mut order: Vec<&FrontMatterItem> =
        fm_keys.iter().filter_map(|k| t.front_matter.iter().filter(either).find(|i| &i.key == k)).collect();
    for i in t.front_matter.iter().filter(either) {
        if !order.iter().any(|o| o.key == i.key) {
            order.push(i);
        }
    }
    let mut before: Vec<String> = order.iter().map(|i| i.key.clone()).collect();
    let mut after = Vec::new();
    if order.last().is_some_and(|i| i.default_side() == Side::After) {
        after.extend(before.pop());
    }
    // Parts only allowed after the main text keep their template order, before the moved one.
    let only_after: Vec<String> =
        t.front_matter.iter().filter(|i| i.movable && !i.allows(Side::Before)).map(|i| i.key.clone()).collect();
    after.splice(0..0, only_after);
    normalize(t, &before, &after)
}

/// The project's parts: from the arrays, else the Issue 2 order.
pub fn layout(t: &TemplateManifest, doc: Option<&ConfigDoc>) -> Layout {
    match doc {
        Some(d) if has_arrays(d) => {
            normalize(t, &str_items(d, BEFORE_KEY).unwrap_or_default(), &str_items(d, AFTER_KEY).unwrap_or_default())
        }
        _ => legacy(t, doc),
    }
}

/// Edits writing `layout` as `parts-before` / `parts-after` (keeping the
/// layout and comments of existing arrays; missing keys go after
/// `front-matter`, following `schema_order`).
pub fn write(text: &str, layout: &Layout, schema_order: &[&str]) -> Result<String, ConfigError> {
    let mut out = text.to_string();
    for (key, keys) in [(BEFORE_KEY, &layout.before), (AFTER_KEY, &layout.after)] {
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let edits = config::set_str_array(&out, key, &keys, schema_order)?;
        out = apply(&out, edits);
    }
    Ok(out)
}

/// The Issue 2 → 2b migration of `template.typ`: the current order written as
/// arrays. `None` when nothing is to do (arrays present, or a template without
/// sides).
pub fn migration(t: &TemplateManifest, text: &str, schema_order: &[&str]) -> Result<Option<String>, ConfigError> {
    if !t.has_part_sides() {
        return Ok(None);
    }
    let doc = config::parse_config(text)?;
    if has_arrays(&doc) {
        return Ok(None);
    }
    write(text, &legacy(t, Some(&doc)), schema_order).map(Some)
}

fn apply(text: &str, mut edits: Vec<ConfigEdit>) -> String {
    edits.sort_by_key(|e| std::cmp::Reverse(e.range.start));
    let mut out = text.to_string();
    for e in edits {
        out.replace_range(e.range, &e.text);
    }
    out
}

#[cfg(test)]
mod tests;
