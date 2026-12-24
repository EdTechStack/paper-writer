//! Spawns and supervises `tw-typst-engine` (Issue 1 §5.2): picks the binary for
//! a pinned Typst version, performs the `Hello` handshake, applies per-request
//! timeouts and restarts a crashed engine (max 3 restarts per minute, then a
//! sticky error until [`EngineHost::restart`] — the UI's "Restart compiler").
//!
//! Requests are pipelined (several in flight, responses routed by id),
//! compiles are coalesced ([`EngineHost::compile`]), and a crashed engine is
//! restarted with the project, inputs and overlay texts replayed.
//! One host per open project; how many stay alive is the app's decision
//! (overview: max 2, LRU).

mod host;
mod project;

/// The full wire protocol (for the less common types).
pub use engine_protocol as protocol;
pub use engine_protocol::{
    CompileResult, CursorBox, Diagnostic, DocumentInfo, EngineEvent, ExportPdf, JumpTarget, OpenProject,
    PROTOCOL_VERSION, PageMeta, PageRange, PdfStandard, RenderFormat, Request, Response, Severity, SourcePos,
    SourceRange, TextEdit,
};
pub use host::{EngineConfig, EngineHost, HostError, HostEvent, bundled_engine_path, engine_binary_path};
pub use project::{
    THUMBNAIL_WIDTH_PX, default_inputs, open_for_project, render_project_thumbnail, render_thumbnail, tw_package_spec,
};
