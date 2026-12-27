//! Which browsers are on this computer and how they are connected. Slice `connect`.

use serde::{Deserialize, Serialize};
use specta::Type;

pub use crate::protocol::BrowserId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BrowserConnections {
    /// The app runs from the disk image: "Move Paper Writer to Applications first".
    pub move_app_first: bool,
    /// Installed browsers we support, in a fixed order.
    pub browsers: Vec<BrowserConnection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct BrowserConnection {
    pub id: BrowserId,
    /// "Chrome", "Edge", "Search".
    pub name: String,
    pub state: BrowserState,
    /// RFC 3339 time of the extension's last sign of life.
    pub last_seen: Option<String>,
    /// `chrome://extensions`; `None` where the page has no address (Search).
    pub extensions_address: Option<String>,
    /// Name of the folder to drag ("Paper Writer for Chrome").
    pub folder_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserState {
    NotConnected,
    /// Set up in the app; the extension has not said hello yet.
    Waiting,
    Connected,
    /// It said hello before, but not for a long time.
    Silent,
}
