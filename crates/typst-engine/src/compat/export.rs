//! PDF export via typst-pdf.

use std::num::NonZeroUsize;

use engine_protocol::{PageRange, PdfStandard};
use typst::foundations::{Datetime, Smart};
use typst::layout::PageRanges;
use typst_pdf::{PdfOptions, PdfStandards};

use super::Document;

pub struct PdfBytes {
    pub bytes: Vec<u8>,
    /// Pages in the PDF (after applying page ranges).
    pub pages: u32,
}

pub fn pdf(
    doc: &Document,
    standard: Option<PdfStandard>,
    ranges: Option<&[PageRange]>,
    ident: Option<&str>,
) -> Result<PdfBytes, String> {
    let standards = match standard {
        None => PdfStandards::default(),
        Some(PdfStandard::A2b) => PdfStandards::new(&[typst_pdf::PdfStandard::A_2b]).map_err(|e| format!("{e:?}"))?,
    };
    // Used when the document sets no date; required by PDF/A.
    let now = chrono::Utc::now();
    use chrono::{Datelike, Timelike};
    let timestamp = Datetime::from_ymd_hms(
        now.year(),
        now.month() as u8,
        now.day() as u8,
        now.hour() as u8,
        now.minute() as u8,
        now.second() as u8,
    )
    .map(typst_pdf::Timestamp::new_utc);

    let total = doc.pages().len();
    let page_ranges = ranges.map(|ranges| {
        PageRanges::new(
            ranges
                .iter()
                .map(|r| NonZeroUsize::new(r.start as usize)..=r.end.and_then(|e| NonZeroUsize::new(e as usize)))
                .collect(),
        )
    });
    let pages = match &page_ranges {
        None => total as u32,
        Some(r) => (0..total).filter(|i| r.includes_page_index(*i)).count() as u32,
    };
    if pages == 0 {
        return Err("the page range selects no pages".into());
    }
    // Typst can't tag a partial document.
    let tagged = page_ranges.is_none();
    let options = PdfOptions {
        tagged,
        ident: ident.map_or(Smart::Auto, |s| Smart::Custom(s.to_string())),
        standards,
        timestamp,
        page_ranges,
        ..PdfOptions::default()
    };
    match typst_pdf::pdf(doc, &options) {
        Ok(bytes) => Ok(PdfBytes { bytes, pages }),
        Err(errors) => Err(errors.iter().map(|e| e.message.to_string()).collect::<Vec<_>>().join("; ")),
    }
}
