//! Papers from the browser (Issue 14). The extension's panel talks to a helper (this app's own
//! program, started by the browser); the helper hands papers to the running app through a folder.
//!
//! No Tauri and no database in here: the helper must start fast and touch nothing else.

pub mod browsers;
pub mod connect;
pub mod host;
pub mod ids;
pub mod inbox;
pub mod protocol;

/// Name of the helper in every browser's registration.
pub const HOST_NAME: &str = "io.github.edtechstack.paperwriter";

/// Types of `extension/src/protocol.ts` (written by `cargo bindings`).
pub fn extension_types() -> specta::Types {
    specta::Types::default().register::<protocol::Request>().register::<protocol::Reply>()
}
