//! Minimal XMP reading (PDFium has no XMP API): find the `<x:xmpmeta>` packet in the
//! raw file and pull `dc:title`, `dc:creator` and a DOI. Packets are uncompressed in
//! practice (the XMP spec recommends it so non-PDF tools can find them).

use std::sync::LazyLock;

use regex::Regex;
use regex::bytes::Regex as BytesRegex;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Xmp {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub doi: Option<String>,
}

static PACKET_START: LazyLock<BytesRegex> = LazyLock::new(|| BytesRegex::new(r"<x:xmpmeta\b").unwrap());
const PACKET_END: &[u8] = b"</x:xmpmeta>";
/// Larger "packets" are not metadata we want to parse.
const MAX_PACKET: usize = 256 * 1024;
static TITLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<dc:title\b[^>]*>.*?<rdf:li\b[^>]*>(.*?)</rdf:li>").unwrap());
static CREATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<dc:creator\b[^>]*>(.*?)</dc:creator>").unwrap());
static LI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<rdf:li\b[^>]*>(.*?)</rdf:li>").unwrap());
static DOI_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?s)(?:<(?:prism:doi|pdfx:doi|crossmark:DOI)>([^<]+)<|(?:prism:doi|pdfx:doi|crossmark:DOI)="([^"]+)")"#,
    )
    .unwrap()
});
static DC_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<dc:identifier\b[^>]*>(.*?)</dc:identifier>").unwrap());

/// XMP metadata of a PDF file's bytes (the last packet wins: incremental updates append).
pub fn parse(bytes: &[u8]) -> Xmp {
    let packet = PACKET_START.find_iter(bytes).filter_map(|m| {
        let window = &bytes[m.start()..bytes.len().min(m.start() + MAX_PACKET)];
        let end = window.windows(PACKET_END.len()).position(|w| w == PACKET_END)?;
        Some(&window[..end + PACKET_END.len()])
    });
    let Some(packet) = packet.last() else { return Xmp::default() };
    parse_packet(&String::from_utf8_lossy(packet))
}

pub fn parse_packet(xml: &str) -> Xmp {
    let clean = |s: &str| {
        let s = crate::text::collapse_ws(&unescape(s));
        (!s.is_empty()).then_some(s)
    };
    let title = TITLE.captures(xml).and_then(|c| clean(&c[1]));
    let authors = CREATOR
        .captures(xml)
        .map(|c| LI.captures_iter(&c[1]).filter_map(|li| clean(&li[1])).collect())
        .unwrap_or_default();
    let doi = DOI_TAG
        .captures(xml)
        .and_then(|c| c.get(1).or_else(|| c.get(2)).map(|m| unescape(m.as_str())))
        .and_then(|s| crate::detect_doi(&s))
        .or_else(|| DC_ID.captures(xml).and_then(|c| crate::detect_doi(&unescape(&c[1]))));
    Xmp { title, authors, doi }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let rep = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match rep {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_title_creators_doi() {
        let pdf = br#"%PDF-1.7 junk <x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF>
            <rdf:Description prism:doi="10.5555/2020.1211">
            <dc:title><rdf:Alt><rdf:li xml:lang="x-default">Dense &amp; Sparse:  Retrieval</rdf:li></rdf:Alt></dc:title>
            <dc:creator><rdf:Seq><rdf:li>Rosa Ballard</rdf:li><rdf:li>Caspar Rothwell</rdf:li></rdf:Seq></dc:creator>
            </rdf:Description></rdf:RDF></x:xmpmeta> more"#;
        let x = parse(pdf);
        assert_eq!(x.title.as_deref(), Some("Dense & Sparse: Retrieval"));
        assert_eq!(x.authors, ["Rosa Ballard", "Caspar Rothwell"]);
        assert_eq!(x.doi.as_deref(), Some("10.5555/2020.1211"));
    }

    #[test]
    fn identifier_doi_and_missing_packet() {
        let x = parse_packet("<x:xmpmeta><dc:identifier>doi:10.5555/2019.1211</dc:identifier></x:xmpmeta>");
        assert_eq!(x.doi.as_deref(), Some("10.5555/2019.1211"));
        assert_eq!(parse(b"%PDF-1.4 no metadata"), Xmp::default());
        assert_eq!(unescape("a &bogus; &#x41;"), "a &bogus; A");
    }
}
