//! Engine IPC (overview §4, Issue 1 §5.2, Issue 2 §1.1).
//!
//! The host talks to `tw-typst-engine` over stdin/stdout. Every message is one
//! **frame**: a `u32` little-endian payload length followed by a `postcard`
//! payload. The host sends [`RequestFrame`]s, the engine answers each with a
//! [`ResponseFrame`] carrying the same `id`. Right after start-up, before
//! reading anything, the engine sends an unsolicited frame with id
//! [`HELLO_ID`] and [`Response::Hello`] (the handshake).
//!
//! Postcard encodes enum variants by index: **only append** variants/fields at
//! the end, never reorder. Bump [`PROTOCOL_VERSION`] for incompatible changes.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Version of this protocol. Host and engine must agree exactly.
/// v2 (Issue 2): full editor protocol (edits, revisions, rendering, jumps, IDE).
/// v3 (Issue 2b): `PageText` (selectable preview text), `DocumentInfo::markers`
/// (`<tw-field:*>` / `<tw-part:*>` boxes) and `DocumentInfo::back_matter_page`.
/// v4 (Issue 4): `MarkerKind::Change` (positions of `<tw-change-N>` diff marks).
pub const PROTOCOL_VERSION: u32 = 4;

/// Request id of the unsolicited handshake frame sent by the engine. Later
/// unsolicited frames ([`Response::Event`]) use the same id.
pub const HELLO_ID: u64 = 0;

/// Upper bound for a single frame (PDF exports are written to disk, not sent).
pub const MAX_FRAME_LEN: u32 = 256 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestFrame {
    pub id: u64,
    pub request: Request,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseFrame {
    pub id: u64,
    pub response: Response,
}

/// All paths are project-relative (`chapters/03-retrieval.typ`, no leading
/// slash). All offsets are **byte** offsets into the file's current text
/// (the app's `DocumentStore` converts from/to the editor's UTF-16 offsets).
/// Page indices are **0-based**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Request {
    /// Open (or re-open) a project. Resets overlays and caches of a previous project.
    Open(OpenProject),
    /// Replace a file's contents in the in-memory overlay (`content: None` drops the
    /// overlay so the file is read from disk again; also used for removed files).
    SetFile {
        path: String,
        content: Option<String>,
    },
    /// Compile the open project. `rev` is echoed in [`CompileResult::rev`].
    Compile {
        rev: u64,
    },
    /// Render one page of the last successful compile to PNG, `width_px` wide.
    RenderThumbnail {
        page: u32,
        width_px: u32,
    },
    /// Export to PDF. Compiles with `inputs` first when given (then restores the
    /// editor inputs), otherwise exports the last successful compile.
    ExportPdf(ExportPdf),
    /// Exit the engine process after answering.
    Shutdown,
    /// Incremental edit of an overlay file (`Source::edit`, keeps comemo warm).
    /// Edits are applied in order; each is relative to the text after the previous one.
    Update {
        path: String,
        edits: Vec<TextEdit>,
    },
    /// Replace `sys.inputs` for subsequent compiles.
    SetInputs {
        inputs: BTreeMap<String, String>,
    },
    /// Pages near the viewport: rendered eagerly (± 2) right after each compile.
    Viewport {
        pages: Vec<u32>,
    },
    /// Render pages of the last successful compile (served from the page LRU).
    RenderPages {
        pages: Vec<u32>,
        format: RenderFormat,
    },
    /// Preview click → source location / link / in-document position.
    JumpFromClick {
        page: u32,
        x_pt: f64,
        y_pt: f64,
    },
    /// Editor cursor → boxes in the preview (cursor-sync bar).
    JumpFromCursor {
        path: String,
        offset: u32,
    },
    Autocomplete {
        path: String,
        offset: u32,
        explicit: bool,
    },
    Tooltip {
        path: String,
        offset: u32,
    },
    Definition {
        path: String,
        offset: u32,
    },
    /// Outline, labels, figures, cited keys, word count of the last successful compile.
    DocumentInfo,
    /// Format bibliography entries (used by Issue 3's citations views).
    FormatReferences(FormatReferences),
    /// Font families available to the document (Front Matter "Body font").
    ListFonts,
    /// Text runs of one page of the last successful compile (preview text layer,
    /// Issue 2b §B1). Cached by page hash next to the rendered page.
    PageText {
        page: u32,
    },
}

/// Everything the engine needs to build its `World`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenProject {
    /// Project root (absolute). Files outside it are not accessible.
    pub root: PathBuf,
    /// Entry file, relative to `root` (e.g. `main.typ`).
    pub main: String,
    /// `sys.inputs` (e.g. `tw-mode = "final"`, `tw-link-color = "black"`).
    pub inputs: BTreeMap<String, String>,
    /// Font directories (searched recursively): the installed `fonts-thesis` component.
    pub font_dirs: Vec<PathBuf>,
    /// Also load system fonts (Settings › Editor › "Use system fonts", off by default).
    pub system_fonts: bool,
    /// Package cache `<components>/packages` (layout `<namespace>/<name>/<version>/`).
    pub package_cache: Option<PathBuf>,
    /// Allow downloading missing `@preview/*` packages from `packages.typst.org`.
    pub allow_package_downloads: bool,
    /// Exact package mappings, e.g. `@tw/uni-ms-thesis:0.1.0` →
    /// `<components>/templates/uni-ms-thesis/0.1.0+tw.1/`. Checked first.
    pub local_packages: Vec<LocalPackage>,
    /// Namespace directories, e.g. `tw` → `<components>/templates`
    /// (layout `<name>/<version>[+build]/`). Used when no exact mapping exists.
    pub package_namespaces: Vec<PackageNamespace>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalPackage {
    /// `@namespace/name:x.y.z`
    pub spec: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageNamespace {
    pub namespace: String,
    pub dir: PathBuf,
}

/// Replace bytes `start..end` with `text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEdit {
    pub start: u32,
    pub end: u32,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RenderFormat {
    /// SVG (default). The engine falls back to PNG at `fallback_scale` when the
    /// SVG of a page exceeds 4 MB.
    Svg { fallback_scale: f32 },
    /// PNG at `scale` pixels per pt.
    Png { scale: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPdf {
    pub out: PathBuf,
    pub standard: Option<PdfStandard>,
    /// 1-based inclusive page ranges; `None` = all pages.
    pub pages: Option<Vec<PageRange>>,
    /// `sys.inputs` for this export (e.g. `tw-mode = "final"`); `None` = editor inputs.
    pub inputs: Option<BTreeMap<String, String>>,
    /// Stable PDF identifier (project id), so re-exports keep the same document id.
    pub ident: Option<String>,
}

/// 1-based inclusive; `end: None` = to the last page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRange {
    pub start: u32,
    pub end: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PdfStandard {
    /// PDF/A-2b (archival; required by many examination offices).
    A2b,
}

impl PdfStandard {
    /// Parse the user-facing name (`"pdf/a-2b"`).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "pdf/a-2b" | "a-2b" | "a2b" => Some(Self::A2b),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A2b => "pdf/a-2b",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormatReferences {
    /// Project-relative `.bib` / hayagriva `.yml` files.
    pub bib_paths: Vec<String>,
    pub keys: Vec<String>,
    /// CSL style name known to Typst (`"ieee"`, `"apa"`, …) or a project-relative `.csl` path.
    pub style: String,
    /// BCP 47 (`"en"`, `"de"`).
    pub locale: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Response {
    /// Handshake (id [`HELLO_ID`]), sent once at start-up.
    Hello {
        protocol: u32,
        typst_version: String,
    },
    /// Generic success (Open, SetFile, Update, SetInputs, Viewport, Shutdown).
    Ok,
    Compiled(CompileResult),
    Thumbnail {
        png: Vec<u8>,
        width: u32,
        height: u32,
    },
    Exported {
        out: PathBuf,
        bytes: u64,
        pages: u32,
    },
    /// The request failed (bad state, I/O). Compile errors are *not* this: they
    /// are diagnostics inside [`Response::Compiled`].
    Error {
        message: String,
    },
    Rendered(Vec<RenderedPage>),
    Jump(Option<JumpTarget>),
    CursorBoxes(Vec<CursorBox>),
    Completions(Option<Completions>),
    Tooltip(Option<Tooltip>),
    Definition(Option<SourcePos>),
    DocumentInfo(DocumentInfo),
    References(Vec<FormattedReference>),
    Fonts(Vec<FontFamily>),
    /// Unsolicited (id [`HELLO_ID`]): progress the host forwards to the UI.
    Event(EngineEvent),
    PageText(PageText),
}

/// Text of one page in reading order (Issue 2b §B1).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PageText {
    pub page: u32,
    /// Hash of the page these runs belong to (same as [`PageMeta::hash`]).
    pub hash: u128,
    pub runs: Vec<TextRun>,
}

/// A run of glyphs on one line with one font and size (a `FrameItem::Text`,
/// merged with its neighbours on the same line when they touch). All values in
/// pt, page-relative, origin top-left.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TextRun {
    /// The run's text (Unicode; a space is inserted between merged items that
    /// have a visible gap; spaces between words are real glyph advances, also
    /// in justified text; a hyphen at a line break is `-`; end-of-line spaces
    /// are trimmed).
    pub text: String,
    /// Left edge of the first glyph.
    pub x_pt: f64,
    /// Top of the line box (baseline − ascender).
    pub y_pt: f64,
    pub width_pt: f64,
    /// Ascender + descender of the font at `size_pt`.
    pub height_pt: f64,
    /// Baseline, page-relative.
    pub baseline_pt: f64,
    pub size_pt: f64,
    /// Start x of every `char` of `text` relative to `x_pt` (len = `text.chars().count()`).
    pub char_x: Vec<f32>,
    /// Index of the visual line in reading order (runs on the same line share it;
    /// ⌘C puts a line break between different lines).
    pub line: u32,
    /// Source of the first glyph, if it maps to a project file.
    pub source: Option<SourcePos>,
}

/// Where a labeled template element ended up on the page (Issue 2b §B7/§B8).
///
/// Template conventions (`KEY` = the field's key in `config` /
/// `template.toml [[fields]]`, or the part's key in `[[front_matter]]`):
/// - Field, labelled element: `#box[…] <tw-field:KEY>`, from code
///   `[#box(value)#label("tw-field:" + key)]`. Box = union of everything laid
///   out between the element's start and end tags (one box per page it spans).
/// - Field, metadata pair (equivalent): `metadata("tw-field-start:KEY")`, the
///   value, `metadata("tw-field-end:KEY")`. Box = everything in between.
/// - Part: `<tw-part:KEY>` on any element on the first page of the part
///   (e.g. `[#metadata(none) <tw-part:abstract>]`). Box = the whole page; also
///   listed in `DocumentInfo::labels` (name `tw-part:KEY`, kind `part`).
///
/// A field rendered twice yields two boxes; empty values yield none.
/// `tw-field:*` labels are not listed in `DocumentInfo::labels`. With field
/// markers, `JumpFromCursor` in a `KEY: …` dictionary pair returns the
/// field's boxes and `JumpFromClick` on a box returns the pair's value;
/// without them, both fall back to matching the string's text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkerBox {
    pub kind: MarkerKind,
    /// The `KEY` of the label (`supervisor`, `list-of-figures`).
    pub key: String,
    pub page: u32,
    /// Bounding box of everything between the label's start and end tags (pt,
    /// page-relative). For parts: the whole page.
    pub x_pt: f64,
    pub y_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkerKind {
    Field,
    Part,
    /// A diff mark `<tw-change-N>` (v4, Issue 4 rendered diff): `key` = `N`; the box is
    /// the start position of the marked element (`width_pt`/`height_pt` = 0).
    Change,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompileResult {
    /// The `rev` of the `Compile` request.
    pub rev: u64,
    /// No errors (warnings allowed).
    pub ok: bool,
    pub duration_ms: u32,
    pub diagnostics: Vec<Diagnostic>,
    /// Pages of this compile, or of the last successful one when `ok == false`.
    pub page_count: u32,
    /// One entry per page; `hash` is the content hash of what the page *looks like*
    /// (unchanged pages keep their hash, so preview caches stay warm).
    pub pages: Vec<PageMeta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageMeta {
    pub hash: u128,
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub hints: Vec<String>,
    pub span: Option<SourceRange>,
    /// "error occurred in this call of function `x`" etc., outermost last.
    pub trace: Vec<TracePoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TracePoint {
    pub message: String,
    pub span: Option<SourceRange>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceRange {
    /// Path within the project (or within `package`), without leading slash.
    pub path: String,
    /// `@ns/name:version` if the file belongs to a package.
    pub package: Option<String>,
    /// Byte offsets.
    pub start: u32,
    pub end: u32,
    /// 1-based line and column (in chars) of `start`.
    pub line: u32,
    pub col: u32,
}

/// A point in a source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcePos {
    pub path: String,
    pub package: Option<String>,
    /// Byte offset.
    pub offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PagePosition {
    /// 0-based page index.
    pub page: u32,
    pub x_pt: f64,
    pub y_pt: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum JumpTarget {
    Source(SourcePos),
    Url(String),
    Position(PagePosition),
}

/// Vertical extent of the block (paragraph, heading, figure…) that contains
/// the cursor, on one page. A paragraph split across pages yields two boxes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CursorBox {
    pub page: u32,
    /// Left edge of the block (the sync bar is drawn left of it).
    pub x_pt: f64,
    pub top_pt: f64,
    pub bottom_pt: f64,
    /// Exact cursor point (from `typst_ide::jump_from_cursor`).
    pub cursor_x_pt: f64,
    pub cursor_y_pt: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Completions {
    /// Byte offset where the completed token starts (replace `from..offset`).
    pub from: u32,
    pub items: Vec<CompletionItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompletionItem {
    pub kind: CompletionKind,
    pub label: String,
    /// Text to insert (typst-ide snippet syntax `${name}` / `${}` placeholders); `None` = `label`.
    pub apply: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompletionKind {
    Syntax,
    Func,
    Type,
    Param,
    Constant,
    Path,
    Package,
    Label,
    Font,
    Symbol(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tooltip {
    Text(String),
    Code(String),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DocumentInfo {
    pub page_count: u32,
    pub headings: Vec<HeadingInfo>,
    pub labels: Vec<LabelInfo>,
    pub figures: Vec<FigureInfo>,
    /// Keys cited anywhere in the document (deduplicated, first-use order).
    pub cited_keys: Vec<String>,
    /// Pages before the `<tw-front-matter-end>` label (0 if the label is absent).
    pub front_matter_pages: u32,
    /// Words in the body (text after the front matter, before the back matter).
    pub body_words: u32,
    /// `<tw-field:*>` and `<tw-part:*>` boxes (v3), then `<tw-change-N>` positions (v4,
    /// document order). A field rendered twice yields two boxes.
    pub markers: Vec<MarkerBox>,
    /// First page of the parts after the main text (`<tw-back-matter-start>`, put on
    /// the first page after the main text), if any (v3).
    pub back_matter_page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeadingInfo {
    pub level: u32,
    pub text: String,
    /// "3.1" if numbered.
    pub number: Option<String>,
    pub page: u32,
    pub span: Option<SourcePos>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabelInfo {
    pub name: String,
    /// Element kind the label is attached to (`heading`, `figure`, `equation`, …).
    pub kind: String,
    pub page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureInfo {
    /// `image`, `table`, `raw`, … (Typst figure kind).
    pub kind: String,
    pub number: Option<String>,
    pub caption: String,
    pub label: Option<String>,
    pub page: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormattedReference {
    pub key: String,
    /// Plain text (e.g. `[1] P. Abernathy et al., "Retrieval-Augmented…", NeurIPS 2020.`).
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontFamily {
    pub name: String,
    pub variants: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RenderedFormat {
    Svg,
    Png,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderedPage {
    pub page: u32,
    pub hash: u128,
    pub format: RenderedFormat,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EngineEvent {
    /// `@preview/*` download (status bar "Downloading package cetz 0.3…").
    PackageProgress { spec: String, downloaded: u64, total: Option<u64>, done: bool },
}

#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("i/o: {0}")]
    Io(#[from] io::Error),
    #[error("frame too large ({0} bytes)")]
    TooLarge(u32),
    #[error("decode: {0}")]
    Decode(#[from] postcard::Error),
}

/// Encode a message as one frame (length prefix + payload).
pub fn encode<T: Serialize>(msg: &T) -> Result<Vec<u8>, FrameError> {
    let mut out = vec![0u8; 4];
    let payload = postcard::to_extend(msg, Vec::new())?;
    let len = u32::try_from(payload.len()).map_err(|_| FrameError::TooLarge(u32::MAX))?;
    if len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(len));
    }
    out[..4].copy_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decode a payload (without the length prefix).
pub fn decode_payload<T: DeserializeOwned>(payload: &[u8]) -> Result<T, FrameError> {
    Ok(postcard::from_bytes(payload)?)
}

/// Validate a length prefix.
pub fn frame_len(prefix: [u8; 4]) -> Result<usize, FrameError> {
    let len = u32::from_le_bytes(prefix);
    if len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(len));
    }
    Ok(len as usize)
}

/// Write one frame and flush.
pub fn write_frame<W: Write, T: Serialize>(w: &mut W, msg: &T) -> Result<(), FrameError> {
    w.write_all(&encode(msg)?)?;
    w.flush()?;
    Ok(())
}

/// Read one frame. `Ok(None)` on a clean EOF before the length prefix.
pub fn read_frame<R: Read, T: DeserializeOwned>(r: &mut R) -> Result<Option<T>, FrameError> {
    let mut prefix = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match r.read(&mut prefix[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(FrameError::Io(io::ErrorKind::UnexpectedEof.into())),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    let len = frame_len(prefix)?;
    let mut payload = vec![0u8; len];
    r.read_exact(&mut payload)?;
    decode_payload(&payload).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let req = RequestFrame {
            id: 7,
            request: Request::Open(OpenProject {
                root: "/tmp/p".into(),
                main: "main.typ".into(),
                inputs: BTreeMap::from([("tw-mode".into(), "review".into())]),
                font_dirs: vec!["/f".into()],
                local_packages: vec![LocalPackage { spec: "@tw/x:0.1.0".into(), path: "/t".into() }],
                ..Default::default()
            }),
        };
        let res = ResponseFrame {
            id: 7,
            response: Response::Compiled(CompileResult {
                rev: 3,
                ok: false,
                duration_ms: 12,
                diagnostics: vec![Diagnostic {
                    severity: Severity::Error,
                    message: "unknown variable".into(),
                    hints: vec!["did you mean".into()],
                    span: Some(SourceRange {
                        path: "main.typ".into(),
                        package: None,
                        start: 1,
                        end: 4,
                        line: 1,
                        col: 2,
                    }),
                    trace: vec![],
                }],
                page_count: 2,
                pages: vec![
                    PageMeta { hash: u128::MAX, width_pt: 595.0, height_pt: 842.0 },
                    PageMeta { hash: 1, width_pt: 595.0, height_pt: 842.0 },
                ],
            }),
        };
        let mut buf = Vec::new();
        write_frame(&mut buf, &req).unwrap();
        write_frame(&mut buf, &res).unwrap();
        let len = u32::from_le_bytes(buf[..4].try_into().unwrap()) as usize;
        assert!(len > 0 && buf.len() > len + 4);
        let mut r = &buf[..];
        assert_eq!(read_frame::<_, RequestFrame>(&mut r).unwrap(), Some(req));
        assert_eq!(read_frame::<_, ResponseFrame>(&mut r).unwrap(), Some(res));
        assert_eq!(read_frame::<_, ResponseFrame>(&mut r).unwrap(), None);
    }

    #[test]
    fn truncated_frame_is_an_error() {
        let buf = encode(&ResponseFrame { id: 1, response: Response::Ok }).unwrap();
        let mut r = &buf[..buf.len() - 1];
        assert!(read_frame::<_, ResponseFrame>(&mut r).is_err());
    }

    #[test]
    fn oversized_prefix_rejected() {
        assert!(matches!(frame_len((MAX_FRAME_LEN + 1).to_le_bytes()), Err(FrameError::TooLarge(_))));
    }

    #[test]
    fn pdf_standard_names() {
        assert_eq!(PdfStandard::parse("PDF/A-2b"), Some(PdfStandard::A2b));
        assert_eq!(PdfStandard::A2b.as_str(), "pdf/a-2b");
        assert_eq!(PdfStandard::parse("pdf/x"), None);
    }

    fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(msg: T) {
        let mut buf = Vec::new();
        write_frame(&mut buf, &msg).unwrap();
        assert_eq!(read_frame::<_, T>(&mut &buf[..]).unwrap(), Some(msg));
    }

    #[test]
    fn v2_requests_round_trip() {
        let requests = vec![
            Request::Update {
                path: "chapters/03.typ".into(),
                edits: vec![
                    TextEdit { start: 3, end: 5, text: "ö".into() },
                    TextEdit { start: 0, end: 0, text: String::new() },
                ],
            },
            Request::SetInputs { inputs: BTreeMap::from([("tw-mode".into(), "final".into())]) },
            Request::Viewport { pages: vec![0, 41] },
            Request::RenderPages { pages: vec![1, 2], format: RenderFormat::Svg { fallback_scale: 2.0 } },
            Request::RenderPages { pages: vec![], format: RenderFormat::Png { scale: 1.5 } },
            Request::JumpFromClick { page: 3, x_pt: 72.5, y_pt: 100.25 },
            Request::JumpFromCursor { path: "main.typ".into(), offset: 12 },
            Request::Autocomplete { path: "main.typ".into(), offset: 1, explicit: true },
            Request::Tooltip { path: "main.typ".into(), offset: 2 },
            Request::Definition { path: "main.typ".into(), offset: 3 },
            Request::DocumentInfo,
            Request::FormatReferences(FormatReferences {
                bib_paths: vec!["refs.bib".into()],
                keys: vec!["k".into()],
                style: "ieee".into(),
                locale: "en".into(),
            }),
            Request::ListFonts,
            Request::ExportPdf(ExportPdf {
                out: "/tmp/x.pdf".into(),
                standard: Some(PdfStandard::A2b),
                pages: Some(vec![PageRange { start: 1, end: None }, PageRange { start: 3, end: Some(4) }]),
                inputs: Some(BTreeMap::from([("tw-link-color".into(), "black".into())])),
                ident: Some("01ABC".into()),
            }),
            Request::SetFile { path: "a.typ".into(), content: None },
            Request::PageText { page: 2 },
        ];
        for (id, request) in requests.into_iter().enumerate() {
            round_trip(RequestFrame { id: id as u64, request });
        }
    }

    #[test]
    fn v2_responses_round_trip() {
        let pos = SourcePos { path: "a.typ".into(), package: Some("@tw/x:0.1.0".into()), offset: 9 };
        let responses = vec![
            Response::Rendered(vec![RenderedPage {
                page: 1,
                hash: 7,
                format: RenderedFormat::Svg,
                bytes: b"<svg/>".to_vec(),
            }]),
            Response::Jump(Some(JumpTarget::Source(pos.clone()))),
            Response::Jump(Some(JumpTarget::Url("https://typst.app".into()))),
            Response::Jump(Some(JumpTarget::Position(PagePosition { page: 2, x_pt: 1.0, y_pt: 2.0 }))),
            Response::Jump(None),
            Response::CursorBoxes(vec![CursorBox {
                page: 1,
                x_pt: 70.0,
                top_pt: 100.0,
                bottom_pt: 140.0,
                cursor_x_pt: 90.0,
                cursor_y_pt: 110.0,
            }]),
            Response::Completions(Some(Completions {
                from: 4,
                items: vec![CompletionItem {
                    kind: CompletionKind::Symbol("α".into()),
                    label: "alpha".into(),
                    apply: Some("${x}".into()),
                    detail: None,
                }],
            })),
            Response::Tooltip(Some(Tooltip::Code("1pt".into()))),
            Response::Definition(Some(pos.clone())),
            Response::DocumentInfo(DocumentInfo {
                page_count: 42,
                headings: vec![HeadingInfo {
                    level: 2,
                    text: "Granularity".into(),
                    number: Some("3.1".into()),
                    page: 20,
                    span: Some(pos),
                }],
                labels: vec![LabelInfo { name: "fig:a".into(), kind: "figure".into(), page: None }],
                figures: vec![FigureInfo {
                    kind: "table".into(),
                    number: Some("3.1".into()),
                    caption: "c".into(),
                    label: None,
                    page: 21,
                }],
                cited_keys: vec!["abernathy2020selecting".into()],
                front_matter_pages: 6,
                body_words: 12480,
                markers: vec![MarkerBox {
                    kind: MarkerKind::Field,
                    key: "supervisor".into(),
                    page: 0,
                    x_pt: 1.0,
                    y_pt: 2.0,
                    width_pt: 3.0,
                    height_pt: 4.0,
                }],
                back_matter_page: Some(40),
            }),
            Response::PageText(PageText {
                page: 3,
                hash: 9,
                runs: vec![TextRun {
                    text: "Hi".into(),
                    x_pt: 72.0,
                    y_pt: 100.0,
                    width_pt: 10.0,
                    height_pt: 12.0,
                    baseline_pt: 109.0,
                    size_pt: 11.0,
                    char_x: vec![0.0, 5.5],
                    line: 0,
                    source: None,
                }],
            }),
            Response::References(vec![FormattedReference { key: "k".into(), text: "[1] X.".into() }]),
            Response::Fonts(vec![FontFamily { name: "Libertinus Serif".into(), variants: 4 }]),
            Response::Event(EngineEvent::PackageProgress {
                spec: "@preview/cetz:0.3.0".into(),
                downloaded: 10,
                total: Some(100),
                done: false,
            }),
        ];
        for response in responses {
            round_trip(ResponseFrame { id: HELLO_ID, response });
        }
    }
}
