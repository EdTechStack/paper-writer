//! Windows starts a second copy when the app is opened again; two copies would write the same
//! database and projects. The second one brings the first to the front and ends. macOS does
//! this by itself.

/// `false` when another copy is running (it is in front now). Demo runs are not limited.
pub fn claim() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
        };
        use windows::core::{HSTRING, w};

        let name = HSTRING::from(format!("Local\\{}", tw_core::product::BUNDLE_ID));
        // SAFETY: plain Win32 calls with valid strings. The handle stays open on purpose: the
        // system releases the name when this process ends, however it ends.
        unsafe {
            let Ok(_running) = CreateMutexW(None, true, &name) else { return true };
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            if let Ok(window) = FindWindowW(w!("Tauri Window"), &HSTRING::from(tw_core::product::NAME)) {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindow(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
            }
        }
        false
    }
    #[cfg(not(windows))]
    true
}
