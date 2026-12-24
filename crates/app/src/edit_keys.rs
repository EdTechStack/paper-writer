//! Edit commands of the app menu off the Mac (16C). A page may not paste or undo by itself,
//! so the menu presses the real keys and the focused field does what it always does.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum EditKey {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// Presses Ctrl + the key of `edit`. macOS has the native Edit menu for this.
pub fn press(edit: EditKey) {
    #[cfg(windows)]
    {
        let key = match edit {
            EditKey::Undo => b'Z',
            EditKey::Redo => b'Y',
            EditKey::Cut => b'X',
            EditKey::Copy => b'C',
            EditKey::Paste => b'V',
            EditKey::SelectAll => b'A',
        };
        send_with_ctrl(key);
    }
    #[cfg(not(windows))]
    let _ = edit;
}

#[cfg(windows)]
fn send_with_ctrl(key: u8) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
        VK_CONTROL,
    };
    let event = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
    };
    let (key, down) = (VIRTUAL_KEY(key.into()), KEYBD_EVENT_FLAGS(0));
    let events =
        [event(VK_CONTROL, down), event(key, down), event(key, KEYEVENTF_KEYUP), event(VK_CONTROL, KEYEVENTF_KEYUP)];
    // SAFETY: `events` is a valid array of the given element size.
    let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
    if sent as usize != events.len() {
        tracing::warn!("sending an edit key failed: {}", std::io::Error::last_os_error());
    }
}
