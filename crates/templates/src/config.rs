//! Form ⇄ Typst bridge for `template.typ` (Issue 2 §6.1): read the
//! `#let config = (…)` dictionary and perform **AST-precise** edits with
//! `typst-syntax` (replace only one value expression, keep comments and
//! formatting, insert missing keys in schema order, never rewrite the file).
//!
//! Offsets are byte offsets into `template.typ`.
//!
//! CONTRACT (Issue 2 lead): signatures are fixed; the syntax slice implements them.

use std::ops::Range;

use typst_syntax::ast::AstNode;
use typst_syntax::{LinkedNode, SyntaxKind, ast};

/// A value in the config dictionary, as far as the form understands it.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Str(String),
    Bool(bool),
    Int(i64),
    Float(f64),
    /// `datetime(year: 2027, month: 2, day: 14)`
    Date {
        year: i32,
        month: u8,
        day: u8,
    },
    Auto,
    None,
    /// `include "abstract.typ"`
    Include(String),
    /// `image("figures/logo.svg")` (the logo field)
    Image(String),
    /// `path("styles/mla.csl")` (a CSL style file inside the project)
    Path(String),
    /// `(a, b)`
    Array(Vec<ConfigValue>),
    /// `(key: value, …)` in source order
    Dict(Vec<(String, ConfigValue)>),
    /// Anything else (content blocks, function calls): source text, read-only in the form.
    Raw(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigEntry {
    /// Dotted for nested dictionaries: `front-matter.toc-depth`.
    pub key: String,
    pub value: ConfigValue,
    /// Byte range of the value expression (field focus ⇄ preview, click-to-field).
    pub value_range: Range<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigDoc {
    /// Top-level and nested entries (a nested dict yields its own entry *and* its children).
    pub entries: Vec<ConfigEntry>,
    /// Byte range of the `(…)` dictionary.
    pub dict_range: Range<usize>,
}

impl ConfigDoc {
    pub fn get(&self, key: &str) -> Option<&ConfigEntry> {
        self.entries.iter().find(|e| e.key == key)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub message: String,
    /// Byte range of the syntax error, if any.
    pub range: Option<Range<usize>>,
}

/// One text replacement (same shape as `typst_tools::Edit`, kept local so
/// `templates` doesn't depend on `typst-tools`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigEdit {
    pub range: Range<usize>,
    pub text: String,
}

// ── Syntax-level model ───────────────────────────────────────────────────────

/// One `key: value` pair of a dictionary literal, with the ranges edits need.
#[derive(Debug, Clone)]
struct Pair {
    key: String,
    /// `key: value` (the `Named`/`Keyed` node).
    core: Range<usize>,
    value: Range<usize>,
    /// The comma right after the pair, if any.
    comma: Option<Range<usize>>,
    /// Nested dictionary literal (when the value is one).
    dict: Option<DictLit>,
    /// Array literal (when the value is one).
    array: Option<ArrayLit>,
    parsed: ConfigValue,
}

/// An array literal `(…)`.
#[derive(Debug, Clone)]
struct ArrayLit {
    items: Vec<Item>,
}

/// One item of an array literal.
#[derive(Debug, Clone)]
struct Item {
    core: Range<usize>,
    comma: Option<Range<usize>>,
    /// The item's value when it is a string literal.
    string: Option<String>,
}

/// A dictionary literal `(…)`.
#[derive(Debug, Clone)]
struct DictLit {
    range: Range<usize>,
    pairs: Vec<Pair>,
}

fn err(message: impl Into<String>, range: Option<Range<usize>>) -> ConfigError {
    ConfigError { message: message.into(), range }
}

fn first_error(node: &LinkedNode) -> Option<(String, Range<usize>)> {
    if node.kind() == SyntaxKind::Error {
        let (errors, _) = node.errors_and_warnings();
        let msg = errors.first().map(|e| e.message.to_string()).unwrap_or_else(|| "syntax error".into());
        return Some((msg, node.range()));
    }
    if !node.diagnosis().errors {
        return None;
    }
    node.children().find_map(|c| first_error(&c))
}

fn dict_lit(node: &LinkedNode) -> DictLit {
    let mut pairs: Vec<Pair> = Vec::new();
    for child in node.children() {
        match child.kind() {
            SyntaxKind::Named | SyntaxKind::Keyed => {
                let key = match child.kind() {
                    SyntaxKind::Named => child.cast::<ast::Named>().map(|n| n.name().get().to_string()),
                    _ => child.cast::<ast::Keyed>().and_then(|k| match k.key() {
                        ast::Expr::Str(s) => Some(s.get().to_string()),
                        _ => None,
                    }),
                };
                let Some(key) = key else { continue };
                // The value is the last child expression.
                let Some(value) = child.children().rev().find(|c| c.get().is::<ast::Expr>()) else { continue };
                let dict = (value.kind() == SyntaxKind::Dict).then(|| dict_lit(&value));
                let array = (value.kind() == SyntaxKind::Array).then(|| array_lit(&value));
                let src = value.get().full_text();
                let parsed = match value.cast::<ast::Expr>() {
                    Some(e) => value_of(e, &src),
                    None => ConfigValue::Raw(src.to_string()),
                };
                pairs.push(Pair { key, core: child.range(), value: value.range(), comma: None, dict, array, parsed });
            }
            SyntaxKind::Comma => {
                if let Some(last) = pairs.last_mut()
                    && last.comma.is_none()
                    && last.core.end <= child.offset()
                {
                    last.comma = Some(child.range());
                }
            }
            _ => {}
        }
    }
    DictLit { range: node.range(), pairs }
}

fn array_lit(node: &LinkedNode) -> ArrayLit {
    let mut items: Vec<Item> = Vec::new();
    for child in node.children() {
        if child.kind() == SyntaxKind::Comma {
            if let Some(last) = items.last_mut()
                && last.comma.is_none()
            {
                last.comma = Some(child.range());
            }
        } else if child.get().is::<ast::Expr>() || child.kind() == SyntaxKind::Spread {
            let string = child.cast::<ast::Str>().map(|s| s.get().to_string());
            items.push(Item { core: child.range(), comma: None, string });
        }
    }
    ArrayLit { items }
}

/// Find `#let config = (…)` and return its dictionary literal.
fn find_config(text: &str) -> Result<DictLit, ConfigError> {
    let root = typst_syntax::parse(text);
    let linked = LinkedNode::new(&root);
    let mut found: Option<LinkedNode> = None;
    let mut stack = vec![linked];
    while let Some(node) = stack.pop() {
        if node.kind() == SyntaxKind::LetBinding {
            let is_config =
                node.children().find(|c| c.kind() == SyntaxKind::Ident).is_some_and(|c| c.leaf_text() == "config");
            if is_config {
                found = Some(node);
                break;
            }
            continue;
        }
        let children: Vec<_> = node.children().collect();
        stack.extend(children.into_iter().rev());
    }
    let Some(binding) = found else {
        return Err(match first_error(&LinkedNode::new(&root)) {
            Some((m, r)) => err(m, Some(r)),
            None => err("template.typ has no `#let config = (…)`", None),
        });
    };
    if let Some((m, r)) = first_error(&binding) {
        return Err(err(m, Some(r)));
    }
    let dict = binding.children().find(|c| c.kind() == SyntaxKind::Dict);
    match dict {
        Some(d) => Ok(dict_lit(&d)),
        None => Err(err("`config` is not a dictionary `(key: value, …)`", Some(binding.range()))),
    }
}

// ── Values ───────────────────────────────────────────────────────────────────

fn value_of(expr: ast::Expr, src: &str) -> ConfigValue {
    use ast::Expr;
    let raw = || ConfigValue::Raw(src.to_string());
    match expr {
        Expr::Str(s) => ConfigValue::Str(s.get().to_string()),
        Expr::Bool(b) => ConfigValue::Bool(b.get()),
        Expr::Int(i) => ConfigValue::Int(i.get()),
        Expr::Float(f) => ConfigValue::Float(f.get()),
        Expr::Auto(_) => ConfigValue::Auto,
        Expr::None(_) => ConfigValue::None,
        Expr::Unary(u) if u.op() == ast::UnOp::Neg => match u.expr() {
            Expr::Int(i) => ConfigValue::Int(-i.get()),
            Expr::Float(f) => ConfigValue::Float(-f.get()),
            _ => raw(),
        },
        Expr::ModuleInclude(inc) => match inc.source() {
            Expr::Str(s) => ConfigValue::Include(s.get().to_string()),
            _ => raw(),
        },
        Expr::FuncCall(call) => {
            let Expr::Ident(callee) = call.callee() else { return raw() };
            let args: Vec<ast::Arg> = call.args().items().collect();
            match callee.get().as_str() {
                "datetime" => {
                    let mut ymd = [None::<i64>; 3];
                    for arg in &args {
                        let ast::Arg::Named(n) = arg else { return raw() };
                        let Expr::Int(v) = n.expr() else { return raw() };
                        let slot = match n.name().get().as_str() {
                            "year" => 0,
                            "month" => 1,
                            "day" => 2,
                            _ => return raw(),
                        };
                        ymd[slot] = Some(v.get());
                    }
                    match ymd {
                        [Some(y), Some(m), Some(d)] => match (i32::try_from(y), u8::try_from(m), u8::try_from(d)) {
                            (Ok(year), Ok(month), Ok(day)) => ConfigValue::Date { year, month, day },
                            _ => raw(),
                        },
                        _ => raw(),
                    }
                }
                "image" if args.len() == 1 => match &args[0] {
                    ast::Arg::Pos(Expr::Str(s)) => ConfigValue::Image(s.get().to_string()),
                    _ => raw(),
                },
                "path" if args.len() == 1 => match &args[0] {
                    ast::Arg::Pos(Expr::Str(s)) => ConfigValue::Path(s.get().to_string()),
                    _ => raw(),
                },
                _ => raw(),
            }
        }
        Expr::Array(a) => ConfigValue::Array(
            a.items()
                .map(|item| match item {
                    ast::ArrayItem::Pos(e) => value_of(e, &e.to_untyped().full_text()),
                    ast::ArrayItem::Spread(s) => ConfigValue::Raw(s.to_untyped().full_text().to_string()),
                })
                .collect(),
        ),
        Expr::Dict(d) => ConfigValue::Dict(
            d.items()
                .filter_map(|item| match item {
                    ast::DictItem::Named(n) => {
                        Some((n.name().get().to_string(), value_of(n.expr(), &n.expr().to_untyped().full_text())))
                    }
                    ast::DictItem::Keyed(k) => match k.key() {
                        Expr::Str(s) => {
                            Some((s.get().to_string(), value_of(k.expr(), &k.expr().to_untyped().full_text())))
                        }
                        _ => None,
                    },
                    ast::DictItem::Spread(_) => None,
                })
                .collect(),
        ),
        Expr::Parenthesized(p) => value_of(p.expr(), src),
        _ => raw(),
    }
}

fn collect_entries(dict: &DictLit, prefix: &str, out: &mut Vec<ConfigEntry>) {
    for p in &dict.pairs {
        let key = if prefix.is_empty() { p.key.clone() } else { format!("{prefix}.{}", p.key) };
        out.push(ConfigEntry { key: key.clone(), value: p.parsed.clone(), value_range: p.value.clone() });
        if let Some(d) = &p.dict {
            collect_entries(d, &key, out);
        }
    }
}

/// Parse `template.typ` and find `#let config = (…)`.
pub fn parse_config(text: &str) -> Result<ConfigDoc, ConfigError> {
    let dict = find_config(text)?;
    let mut entries = Vec::new();
    collect_entries(&dict, "", &mut entries);
    Ok(ConfigDoc { entries, dict_range: dict.range })
}

// ── Rendering ────────────────────────────────────────────────────────────────

fn typst_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn is_ident(s: &str) -> bool {
    typst_syntax::is_ident(s) && !matches!(s, "none" | "auto" | "true" | "false")
}

fn render_key(k: &str) -> String {
    if is_ident(k) { k.to_string() } else { typst_string(k) }
}

/// Render a value as Typst source (`"text"`, `datetime(…)`, `true`, …).
pub fn to_typst(value: &ConfigValue) -> String {
    match value {
        ConfigValue::Str(s) => typst_string(s),
        ConfigValue::Bool(b) => b.to_string(),
        ConfigValue::Int(i) => i.to_string(),
        ConfigValue::Float(f) if f.is_nan() => "float.nan".into(),
        ConfigValue::Float(f) if f.is_infinite() => (if *f > 0.0 { "float.inf" } else { "-float.inf" }).into(),
        ConfigValue::Float(f) => {
            let s = format!("{f:?}");
            if s.contains(['.', 'e']) { s } else { format!("{s}.0") }
        }
        ConfigValue::Date { year, month, day } => format!("datetime(year: {year}, month: {month}, day: {day})"),
        ConfigValue::Auto => "auto".into(),
        ConfigValue::None => "none".into(),
        ConfigValue::Include(p) => format!("include {}", typst_string(p)),
        ConfigValue::Image(p) => format!("image({})", typst_string(p)),
        ConfigValue::Path(p) => format!("path({})", typst_string(p)),
        ConfigValue::Array(items) => match items.len() {
            0 => "()".into(),
            1 => format!("({},)", to_typst(&items[0])),
            _ => format!("({})", items.iter().map(to_typst).collect::<Vec<_>>().join(", ")),
        },
        ConfigValue::Dict(pairs) if pairs.is_empty() => "(:)".into(),
        ConfigValue::Dict(pairs) => format!(
            "({})",
            pairs.iter().map(|(k, v)| format!("{}: {}", render_key(k), to_typst(v))).collect::<Vec<_>>().join(", ")
        ),
        ConfigValue::Raw(s) => s.clone(),
    }
}

// ── Layout helpers ───────────────────────────────────────────────────────────

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

fn indent_of(text: &str, at: usize) -> &str {
    let ls = line_start(text, at);
    let line = &text[ls..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Whether the rest of the line after `at` is only whitespace or a `//` comment.
fn rest_is_trivia(text: &str, at: usize) -> bool {
    let rest = text[at..line_end(text, at)].trim();
    rest.is_empty() || rest.starts_with("//")
}

fn is_multiline(text: &str, dict: &DictLit) -> bool {
    text[dict.range.clone()].contains('\n')
}

/// Indentation for entries of `dict` (from its first entry, else parent + 2).
fn entry_indent(text: &str, dict: &DictLit) -> String {
    match dict.pairs.first() {
        Some(p) if text[line_start(text, p.core.start)..p.core.start].trim().is_empty() => {
            indent_of(text, p.core.start).to_string()
        }
        _ => format!("{}  ", indent_of(text, dict.range.start)),
    }
}

/// Start of the comment lines directly above `pair` (or its line start).
fn lead_start(text: &str, dict: &DictLit, pair: &Pair) -> usize {
    lead_start_at(text, dict.range.start, pair.core.start)
}

/// Start of the comment lines directly above `core` inside a literal opening at `open`.
fn lead_start_at(text: &str, open: usize, core: usize) -> usize {
    let mut start = line_start(text, core);
    while start > open + 1 {
        let prev = line_start(text, start - 1);
        if prev <= open || !text[prev..start].trim_start().starts_with("//") {
            break;
        }
        start = prev;
    }
    start
}

// ── Edits ────────────────────────────────────────────────────────────────────

/// Walk a dotted key: the deepest existing dict and the remaining key parts.
fn locate<'a>(root: &'a DictLit, parts: &[&'a str]) -> Result<(&'a DictLit, Vec<String>, usize), ConfigError> {
    let mut dict = root;
    for (i, part) in parts.iter().enumerate() {
        match dict.pairs.iter().find(|p| p.key == *part) {
            Some(_) if i + 1 == parts.len() => return Ok((dict, vec![], i)),
            Some(p) => match &p.dict {
                Some(d) => dict = d,
                None => {
                    return Err(err(format!("`{}` is not a dictionary", parts[..=i].join(".")), Some(p.value.clone())));
                }
            },
            None => return Ok((dict, parts[i..].iter().map(|s| s.to_string()).collect(), i)),
        }
    }
    Err(err("empty key", None))
}

/// Set `key` (dotted for nested: `front-matter.toc-depth`) to `value`.
/// Missing keys are inserted following `schema_order` (keys of the template's
/// `[[fields]]`/`[[front_matter]]`), matching the surrounding indentation.
///
/// `schema_order` may hold bare keys (`title`, `abstract`) or dotted keys
/// (`front-matter.abstract`); for a nested dictionary, entries prefixed with
/// its dotted path and bare keys are considered, for the top level only bare keys.
pub fn set_value(
    text: &str,
    key: &str,
    value: &ConfigValue,
    schema_order: &[&str],
) -> Result<Vec<ConfigEdit>, ConfigError> {
    let root = find_config(text)?;
    let parts: Vec<&str> = key.split('.').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(err(format!("invalid key `{key}`"), None));
    }
    let (dict, missing, depth) = locate(&root, &parts)?;
    if missing.is_empty() {
        let pair = dict.pairs.iter().find(|p| p.key == parts[depth]).expect("located");
        let new = to_typst(value);
        if text[pair.value.clone()] == new {
            return Ok(vec![]);
        }
        return Ok(vec![ConfigEdit { range: pair.value.clone(), text: new }]);
    }
    // Build the inserted value: `a.b.c = v` with only `a` existing → `b: (c: v)`.
    let mut nested = value.clone();
    for k in missing[1..].iter().rev() {
        nested = ConfigValue::Dict(vec![(k.clone(), nested)]);
    }
    let prefix = parts[..depth].join(".");
    Ok(insert_pair(text, dict, &missing[0], &to_typst(&nested), &prefix, schema_order))
}

/// Set `key` to an array of strings (`parts-before: ("abstract", "toc")`),
/// keeping the layout of an existing array literal: an array with one item per
/// line stays that way and every kept item moves together with its comments;
/// an inline array stays inline. A missing key is inserted like `set_value`.
pub fn set_str_array(
    text: &str,
    key: &str,
    items: &[&str],
    schema_order: &[&str],
) -> Result<Vec<ConfigEdit>, ConfigError> {
    let value = ConfigValue::Array(items.iter().map(|s| ConfigValue::Str(s.to_string())).collect());
    let root = find_config(text)?;
    let parts: Vec<&str> = key.split('.').collect();
    let (dict, missing, depth) = locate(&root, &parts)?;
    let pair = match dict.pairs.iter().find(|p| p.key == parts[depth]) {
        Some(p) if missing.is_empty() => p,
        _ => return set_value(text, key, &value, schema_order),
    };
    let Some(array) = pair.array.as_ref().filter(|a| !a.items.is_empty() && !items.is_empty()) else {
        return set_value(text, key, &value, schema_order);
    };
    let old: Vec<Option<&str>> = array.items.iter().map(|i| i.string.as_deref()).collect();
    if old.len() == items.len() && old.iter().zip(items).all(|(o, n)| *o == Some(*n)) {
        return Ok(vec![]);
    }
    let open = pair.value.start;
    let own_lines = text[pair.value.clone()].contains('\n')
        && array.items.iter().all(|i| {
            text[line_start(text, i.core.start)..i.core.start].trim().is_empty()
                && rest_is_trivia(text, i.comma.as_ref().map_or(i.core.end, |c| c.end))
        });
    if !own_lines {
        let new = to_typst(&value);
        return Ok(vec![ConfigEdit { range: pair.value.clone(), text: new }]);
    }
    // Rebuild the item lines: kept items bring their comments along.
    let indent = indent_of(text, array.items[0].core.start).to_string();
    let trailing_comma = array.items.last().is_some_and(|i| i.comma.is_some()) || items.len() == 1;
    let first = lead_start_at(text, open, array.items[0].core.start);
    let last = array.items.last().expect("non-empty");
    let end = line_end(text, last.comma.as_ref().map_or(last.core.end, |c| c.end));
    let mut used = vec![false; array.items.len()];
    let mut lines = Vec::with_capacity(items.len());
    for (n, item) in items.iter().enumerate() {
        let comma = if n + 1 < items.len() || trailing_comma { "," } else { "" };
        let found = array.items.iter().enumerate().find(|(i, it)| !used[*i] && it.string.as_deref() == Some(*item));
        match found {
            Some((i, it)) => {
                used[i] = true;
                let after = it.comma.as_ref().map_or(it.core.end, |c| c.end);
                let lead = &text[lead_start_at(text, open, it.core.start)..it.core.start];
                let tail = text[after..line_end(text, after)].trim_end();
                lines.push(format!("{lead}{}{comma}{tail}", &text[it.core.clone()]));
            }
            None => lines.push(format!("{indent}{}{comma}", typst_string(item))),
        }
    }
    Ok(vec![ConfigEdit { range: first..end, text: lines.join("\n") }])
}

fn schema_rank(schema: &[&str], prefix: &str) -> Vec<String> {
    schema
        .iter()
        .filter_map(|s| {
            if prefix.is_empty() {
                (!s.contains('.')).then(|| s.to_string())
            } else if let Some(rest) = s.strip_prefix(prefix).and_then(|r| r.strip_prefix('.')) {
                Some(rest.to_string())
            } else {
                (!s.contains('.')).then(|| s.to_string())
            }
        })
        .collect()
}

fn insert_pair(text: &str, dict: &DictLit, key: &str, value: &str, prefix: &str, schema: &[&str]) -> Vec<ConfigEdit> {
    let entry = format!("{}: {value}", render_key(key));
    if dict.pairs.is_empty() {
        // `(:)` or `( )`: replace the literal.
        return vec![ConfigEdit { range: dict.range.clone(), text: format!("({entry})") }];
    }
    let ranked = schema_rank(schema, prefix);
    let rank = |k: &str| ranked.iter().position(|s| s == k);
    // Insert after the last existing entry ranked before `key`; else before the
    // first entry ranked after it; else at the end.
    let (after, before) = match rank(key) {
        Some(r) => {
            // Unranked entries stick to the ranked entry before them (`toc-depth` after `toc`).
            let after = dict.pairs.iter().rposition(|p| rank(&p.key).is_some_and(|pr| pr < r)).map(|mut a| {
                while a + 1 < dict.pairs.len() && rank(&dict.pairs[a + 1].key).is_none() {
                    a += 1;
                }
                a
            });
            let before = dict.pairs.iter().position(|p| rank(&p.key).is_some_and(|pr| pr > r));
            (after, before)
        }
        None => (Some(dict.pairs.len() - 1), None),
    };
    let target_after = match (after, before) {
        (Some(a), _) => Some(a),
        (None, Some(_)) => None,
        (None, None) => Some(dict.pairs.len() - 1),
    };
    let multiline = is_multiline(text, dict);
    let last = dict.pairs.len() - 1;
    let trailing_comma = dict.pairs[last].comma.is_some();
    match target_after {
        Some(i) => {
            let p = &dict.pairs[i];
            let anchor = p.comma.as_ref().map_or(p.core.end, |c| c.end);
            if multiline && rest_is_trivia(text, anchor) {
                let indent = entry_indent(text, dict);
                let at = line_end(text, anchor);
                if i == last && !trailing_comma {
                    // The last entry gets the comma it lacked; the new one stays comma-less.
                    let line = format!("\n{indent}{entry}");
                    if at == p.core.end {
                        return vec![ConfigEdit { range: at..at, text: format!(",{line}") }];
                    }
                    return vec![
                        ConfigEdit { range: p.core.end..p.core.end, text: ",".into() },
                        ConfigEdit { range: at..at, text: line },
                    ];
                }
                vec![ConfigEdit { range: at..at, text: format!("\n{indent}{entry},") }]
            } else {
                vec![ConfigEdit { range: p.core.end..p.core.end, text: format!(", {entry}") }]
            }
        }
        None => {
            let p = &dict.pairs[0];
            if multiline && text[line_start(text, p.core.start)..p.core.start].trim().is_empty() {
                let at = lead_start(text, dict, p);
                let indent = entry_indent(text, dict);
                vec![ConfigEdit { range: at..at, text: format!("{indent}{entry},\n") }]
            } else {
                vec![ConfigEdit { range: p.core.start..p.core.start, text: format!("{entry}, ") }]
            }
        }
    }
}

/// Reorder the entries of the nested dictionary `key` (`front-matter`) to
/// `order`, moving each entry together with its comments.
/// Keys not listed keep their relative order at the end. An empty `key`
/// reorders the top-level dictionary.
pub fn reorder_dict(text: &str, key: &str, order: &[&str]) -> Result<Vec<ConfigEdit>, ConfigError> {
    let root = find_config(text)?;
    let dict = if key.is_empty() {
        &root
    } else {
        let parts: Vec<&str> = key.split('.').collect();
        let (parent, missing, depth) = locate(&root, &parts)?;
        if !missing.is_empty() {
            return Err(err(format!("`{key}` is not in config"), None));
        }
        let pair = parent.pairs.iter().find(|p| p.key == parts[depth]).expect("located");
        pair.dict.as_ref().ok_or_else(|| err(format!("`{key}` is not a dictionary"), Some(pair.value.clone())))?
    };
    let n = dict.pairs.len();
    let mut remaining: Vec<usize> = (0..n).collect();
    let mut wanted = Vec::with_capacity(n);
    for k in order {
        if let Some(pos) = remaining.iter().position(|&i| dict.pairs[i].key == *k) {
            wanted.push(remaining.remove(pos));
        }
    }
    wanted.extend(remaining);
    if wanted.iter().enumerate().all(|(i, &w)| i == w) {
        return Ok(vec![]);
    }

    // One entry per line (optionally with comments above / a trailing comment)?
    let own_lines = is_multiline(text, dict)
        && dict.pairs.iter().all(|p| {
            text[line_start(text, p.core.start)..p.core.start].trim().is_empty()
                && rest_is_trivia(text, p.comma.as_ref().map_or(p.core.end, |c| c.end))
        });
    let trailing_comma = dict.pairs[n - 1].comma.is_some();

    if !own_lines {
        // Swap only the `key: value` cores; separators stay in place.
        return Ok(dict
            .pairs
            .iter()
            .zip(&wanted)
            .filter(|(slot, src)| slot.core != dict.pairs[**src].core)
            .map(|(slot, src)| ConfigEdit {
                range: slot.core.clone(),
                text: text[dict.pairs[*src].core.clone()].to_string(),
            })
            .collect());
    }

    struct Item {
        span: Range<usize>,
        /// Comment lines + indentation before the core.
        lead: String,
        core: String,
        /// After the comma (or the core) to the line end: spacing + comment.
        tail: String,
    }
    let items: Vec<Item> = dict
        .pairs
        .iter()
        .map(|p| {
            let start = lead_start(text, dict, p);
            let after = p.comma.as_ref().map_or(p.core.end, |c| c.end);
            let end = line_end(text, after);
            Item {
                span: start..end,
                lead: text[start..p.core.start].to_string(),
                core: text[p.core.clone()].to_string(),
                tail: text[after..end].trim_end().to_string(),
            }
        })
        .collect();
    let mut edits = Vec::new();
    for (slot, &src) in wanted.iter().enumerate() {
        let it = &items[src];
        let comma = if slot + 1 < n || trailing_comma { "," } else { "" };
        let new = format!("{}{}{comma}{}", it.lead, it.core, it.tail);
        if text[items[slot].span.clone()] != new {
            edits.push(ConfigEdit { range: items[slot].span.clone(), text: new });
        }
    }
    Ok(edits)
}

#[cfg(test)]
mod tests;
