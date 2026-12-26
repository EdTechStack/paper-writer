//! What the system calls its own parts, for messages people read.

pub const FILE_MANAGER: &str = if cfg!(target_os = "macos") {
    "Finder"
} else if cfg!(windows) {
    "File Explorer"
} else {
    "the file manager"
};
pub const TRASH: &str = if cfg!(windows) { "Recycle Bin" } else { "Trash" };
/// "on this …".
pub const COMPUTER: &str = if cfg!(target_os = "macos") {
    "Mac"
} else if cfg!(windows) {
    "PC"
} else {
    "computer"
};
/// Where sign-ins are kept.
pub const KEY_STORE: &str = if cfg!(target_os = "macos") {
    "Keychain"
} else if cfg!(windows) {
    "Credential Manager"
} else {
    "Keyring"
};
