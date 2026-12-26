//! Windows and Linux start a second copy when the app is opened again; two copies would write the same
//! database and projects. The second one brings the first to the front and ends. macOS does
//! this by itself.
//!
//! A copy that is closing has no window any more but still saves and backs up for some seconds.
//! The new one waits for its end and then starts.
//!
//! [`claim`] runs before anything else: a second copy must not touch the crash marker, the
//! graphics marker or the database of the running one.

/// `false` when another copy is running (it is in front now). Demo runs are not limited.
pub fn claim() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
        };
        use windows::core::{HSTRING, w};

        let name = HSTRING::from(format!("Local\\{}", tw_core::product::BUNDLE_ID));
        // SAFETY: plain Win32 calls with valid strings. The handle stays open on purpose: the
        // system releases the name when this process ends, however it ends.
        unsafe {
            let Ok(running) = CreateMutexW(None, true, &name) else { return true };
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            for _ in 0..60 {
                if let Ok(window) = FindWindowW(w!("Tauri Window"), &HSTRING::from(tw_core::product::NAME)) {
                    if IsIconic(window).as_bool() {
                        let _ = ShowWindow(window, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(window);
                    return false;
                }
                if WaitForSingleObject(running, 250) != WAIT_TIMEOUT {
                    return true;
                }
            }
        }
        false
    }
    #[cfg(target_os = "linux")]
    {
        linux::claim(&format!("{}.SingleInstance", tw_core::product::BUNDLE_ID))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    true
}

/// Linux: the running copy owns a name on the session bus and answers `Show` there. The bus
/// releases the name when the process ends, however it ends.
#[cfg(target_os = "linux")]
pub mod linux {
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use tauri::{AppHandle, Manager};
    use zbus::blocking::{Connection, connection::Builder};

    const PATH: &str = "/SingleInstance";
    const INTERFACE: &str = "io.github.edtechstack.paperwriter.SingleInstance";
    const TRIES: u32 = 60;
    const PAUSE: Duration = Duration::from_millis(250);

    enum Running {
        Starting,
        Open(AppHandle),
        Closing,
    }

    static RUNNING: Mutex<Running> = Mutex::new(Running::Starting);
    /// Holds the bus name until the process ends.
    static NAME: OnceLock<Connection> = OnceLock::new();

    struct Instance;

    #[zbus::interface(name = "io.github.edtechstack.paperwriter.SingleInstance")]
    impl Instance {
        /// Brings the window to the front. `false`: this copy is closing, wait for its end.
        fn show(&self) -> bool {
            let app = match &*RUNNING.lock().expect("running copy") {
                Running::Starting => return true,
                Running::Closing => return false,
                Running::Open(app) => app.clone(),
            };
            let Some(window) = app.get_webview_window("main") else { return false };
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            true
        }
    }

    pub fn opened(app: &AppHandle) {
        *RUNNING.lock().expect("running copy") = Running::Open(app.clone());
    }

    pub fn closing() {
        *RUNNING.lock().expect("running copy") = Running::Closing;
    }

    fn bus() -> zbus::Result<Builder<'static>> {
        Ok(Builder::session()?.method_timeout(Duration::from_secs(2)))
    }

    fn own(name: &str) -> zbus::Result<Connection> {
        bus()?
            .name(name.to_string())?
            .replace_existing_names(false)
            .allow_name_replacements(false)
            .serve_at(PATH, Instance)?
            .build()
    }

    fn show_running(name: &str) -> zbus::Result<bool> {
        bus()?.build()?.call_method(Some(name), PATH, Some(INTERFACE), "Show", &())?.body().deserialize()
    }

    pub(super) fn claim(name: &str) -> bool {
        for _ in 0..TRIES {
            match own(name) {
                Ok(connection) => {
                    let _ = NAME.set(connection);
                    return true;
                }
                Err(zbus::Error::NameTaken) => {}
                // Without a session bus there is no way to find another copy.
                Err(_) => return true,
            }
            if show_running(name).unwrap_or(false) {
                return false;
            }
            std::thread::sleep(PAUSE);
        }
        false
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Needs a session bus (`dbus-run-session`); without one there is nothing to claim.
        #[test]
        fn a_second_copy_hands_over_and_waits_for_a_closing_one() {
            let name = format!("io.github.edtechstack.paperwriter.Test{}", std::process::id());
            let Ok(first) = own(&name) else { return };
            assert!(matches!(own(&name), Err(zbus::Error::NameTaken)));
            assert!(show_running(&name).unwrap(), "a copy that starts will show its window");
            assert!(!claim(&name));

            closing();
            assert!(!show_running(&name).unwrap());
            let end = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                drop(first);
            });
            assert!(claim(&name), "the closing copy ended, so this one starts");
            end.join().unwrap();
        }
    }
}
