//! tw-typst-engine: the Typst compiler sidecar (Issue 1 §5.2, Issue 2 §1).
//!
//! The library holds the request handling ([`Engine`]) so tests and benches
//! can drive it in-process; `main.rs` wires it to stdin/stdout.

pub mod compat;
mod engine;

use std::sync::Arc;

pub use engine::{EAGER_RADIUS, Engine, Flow, PAGE_CACHE_SIZE, SVG_LIMIT, TYPST_VERSION};
use engine_protocol::EngineEvent;

/// Receives unsolicited events (package download progress) while a request
/// is being handled; the binary writes them as `Response::Event` frames.
pub type EventSink = Arc<dyn Fn(EngineEvent) + Send + Sync>;

/// An event sink that drops everything.
pub fn no_events() -> EventSink {
    Arc::new(|_| {})
}
