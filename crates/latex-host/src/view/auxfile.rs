//! Reading `.aux` / `.bcf` for the document info: zref positions, label pages,
//! citation order. Pure functions, unit-tested without TeX.

/// One `\zref@newlabel` entry. Positions are raw scaled points (sp).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZLabel {
    pub name: String,
    /// 1-based page when the label carries a page property.
    pub page: Option<u32>,
    pub x_sp: Option<f64>,
    pub y_sp: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aux {
    pub zref: Vec<ZLabel>,
    /// `\newlabel{name}` → 1-based page.
    pub labels: Vec<(String, u32)>,
    /// Keys in first-use order (`\abx@aux@cite` / `\citation`).
    pub cited: Vec<String>,
}

pub fn parse(text: &str) -> Aux {
    let mut aux = Aux::default();
    for line in text.lines() {
        if let Some(at) = line.find("\\zref@newlabel{") {
            if let Some(label) = parse_zlabel(&line[at..]) {
                aux.zref.push(label);
            }
        } else if let Some(at) = line.find("\\newlabel{")
            && let Some((name, page)) = parse_newlabel(&line[at..])
        {
            aux.labels.push((name, page));
        }
        if let Some(at) = line.find("\\abx@aux@cite") {
            let rest = &line[at + "\\abx@aux@cite".len()..];
            // `{backend}{key}`
            if let Some((_, after)) = take_group(rest)
                && let Some((key, _)) = take_group(after)
                && !key.is_empty()
            {
                aux.cited.push(key.to_string());
            }
        } else if let Some(at) = line.find("\\citation") {
            let rest = &line[at + "\\citation".len()..];
            if let Some((keys, _)) = take_group(rest) {
                for key in keys.split(',') {
                    let key = key.trim();
                    if !key.is_empty() {
                        aux.cited.push(key.to_string());
                    }
                }
            }
        }
    }
    dedupe(&mut aux.cited);
    aux
}

fn parse_zlabel(s: &str) -> Option<ZLabel> {
    let rest = s.strip_prefix("\\zref@newlabel")?;
    let (name, after) = take_group(rest)?;
    let (payload, _) = take_group(after)?;
    Some(ZLabel {
        name: name.to_string(),
        page: property(payload, "page").or_else(|| property(payload, "abspage")).and_then(|n| n.parse().ok()),
        x_sp: property(payload, "posx").and_then(|n| n.parse().ok()),
        y_sp: property(payload, "posy").and_then(|n| n.parse().ok()),
    })
}

fn parse_newlabel(s: &str) -> Option<(String, u32)> {
    let rest = s.strip_prefix("\\newlabel")?;
    let (name, after) = take_group(rest)?;
    let (payload, _) = take_group(after)?;
    // `{{number}{page}{title}…}`
    let (_, after_number) = take_group(payload)?;
    let (page, _) = take_group(after_number)?;
    Some((name.to_string(), page.trim().parse().ok()?))
}

/// Read a zref property written as `\posx{…}`, `\page{…}` or
/// `\@acronym{page}{…}`.
fn property<'a>(payload: &'a str, key: &str) -> Option<&'a str> {
    let direct = format!("\\{key}");
    if let Some(at) = payload.find(&direct) {
        let rest = &payload[at + direct.len()..];
        if rest.starts_with('{') {
            return take_group(rest).map(|(v, _)| v);
        }
    }
    let acronym = format!("\\@acronym{{{key}}}");
    let at = payload.find(&acronym)?;
    take_group(&payload[at + acronym.len()..]).map(|(v, _)| v)
}

/// `s` must start with `{`; returns the group's content and the rest after `}`.
fn take_group(s: &str) -> Option<(&str, &str)> {
    let s = s.strip_prefix('{')?;
    let bytes = s.as_bytes();
    let mut depth = 1usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1, // skip the escaped character (`\{`, `\}`)
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[..i], &s[i + 1..]));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn dedupe(keys: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    keys.retain(|k| seen.insert(k.clone()));
}

/// Cited keys of a `.bcf`, in the order biblatex wrote them (`order` attribute).
pub fn bcf_cite_keys(text: &str) -> Vec<String> {
    let mut found: Vec<(u64, String)> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<bcf:citekey") {
        let tag_end = match rest[at..].find('>') {
            Some(end) => at + end,
            None => break,
        };
        let tag = &rest[at..tag_end];
        let key_start = tag_end + 1;
        let key_end = match rest[key_start..].find("</bcf:citekey>") {
            Some(end) => key_start + end,
            None => break,
        };
        let key = rest[key_start..key_end].trim();
        let order = attribute(tag, "order").and_then(|v| v.parse().ok()).unwrap_or(found.len() as u64);
        if !key.is_empty() {
            found.push((order, key.to_string()));
        }
        rest = &rest[key_end + "</bcf:citekey>".len()..];
    }
    found.sort_by_key(|(order, _)| *order);
    let mut keys: Vec<String> = found.into_iter().map(|(_, k)| k).collect();
    dedupe(&mut keys);
    keys
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!("{name}=\"");
    let at = tag.find(&pat)? + pat.len();
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zref_positions_and_pages() {
        let aux = parse(
            "\\zref@newlabel{tw-field:title}{\\posx{8275230}\\posy{34498140}}\n\
             \\zref@newlabel{tw-part:appendix}{\\page{3}\\posx{10}\\posy{20}}\n\
             \\newlabel{sec:intro}{{1}{2}{Introduction}{section.1}{}}\n",
        );
        assert_eq!(aux.zref.len(), 2);
        assert_eq!(aux.zref[0].name, "tw-field:title");
        assert_eq!(aux.zref[0].page, None);
        assert_eq!(aux.zref[0].x_sp, Some(8275230.0));
        assert_eq!(aux.zref[1].page, Some(3));
        assert_eq!(aux.labels, vec![("sec:intro".to_string(), 2)]);
    }

    #[test]
    fn reads_cited_keys_in_order() {
        let aux = parse("\\abx@aux@cite{0}{abernathy2020selecting}\n\\abx@aux@cite{0}{fenwick2009weighted}\n");
        assert_eq!(aux.cited, ["abernathy2020selecting", "fenwick2009weighted"]);
    }

    #[test]
    fn reads_bcf_cite_order() {
        let bcf = "<bcf:citekey order=\"2\" intorder=\"1\">b</bcf:citekey><bcf:citekey order=\"1\" intorder=\"1\">a</bcf:citekey>";
        assert_eq!(bcf_cite_keys(bcf), ["a", "b"]);
    }
}
