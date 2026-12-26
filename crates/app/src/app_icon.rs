//! The app icon in the Dock and ⌘-Tab (Issue 6c, Settings › General › App icon).
//!
//! - A fixed choice → `NSApp.applicationIconImage` (512 px artwork from `cargo xtask icons`).
//! - `Automatic` → White in Light Mode, Dark in Dark Mode, switched by us on
//!   `AppleInterfaceThemeChangedNotification`. The system can't do it: from macOS 26 it picks the Dark
//!   icon from the *icon style* (System Settings › Appearance), not from Dark Mode. Finder keeps the
//!   bundle icon (`Assets.car`), which follows the icon style.
//! - The choice is mirrored into the app's user defaults (`AppIcon`) and announced with a distributed
//!   notification, so the Dock tile plug-in (`dock-tile/`) shows it while the app is closed.
//!
//! Windows: the icon of every window, so also of its taskbar button. `Automatic` follows the taskbar's
//! light or dark mode when the app starts. The Start menu keeps the icon of the `.exe`.
//!
//! Nothing is ever written into the `.app` (that would break its signature; owner decision R1).

use tauri::AppHandle;
use tw_core::settings::AppIcon;

/// Apply `icon` now (any thread).
pub fn apply(app: &AppHandle, icon: AppIcon) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || macos::apply(icon));
    }
    #[cfg(windows)]
    {
        use tauri::Manager;
        for window in app.webview_windows().values() {
            apply_to(window, icon);
        }
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        for window in app.webview_windows().values() {
            apply_to(window, icon);
        }
    }
    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    {
        let _ = (app, icon);
    }
}

/// A new window starts with the icon of the `.exe` on Windows; Linux sets it on every
/// window too (the `.desktop` file covers the launcher and taskbar). The Mac has one
/// icon for the whole app.
#[cfg(any(windows, target_os = "linux"))]
pub fn apply_to<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>, icon: AppIcon) {
    #[cfg(windows)]
    let id = match icon {
        AppIcon::Automatic if taskbar_is_dark() => "dark",
        AppIcon::Automatic => "white",
        fixed => fixed.id(),
    };
    // No desktop theme query here: Automatic uses the light-mode artwork.
    #[cfg(target_os = "linux")]
    let id = match icon {
        AppIcon::Automatic => "white",
        fixed => fixed.id(),
    };
    #[cfg(windows)]
    let result = tauri::image::Image::from_bytes(artwork(id)).and_then(|image| window.set_icon(image));
    #[cfg(target_os = "linux")]
    let result = linux_icon(id).and_then(|image| window.set_icon(image).map_err(|e| e.to_string()));
    if let Err(e) = result {
        tracing::warn!("setting the window icon failed: {e}");
    }
}

/// Decode a bundled RGBA PNG icon variant for `tauri::image::Image`.
#[cfg(target_os = "linux")]
fn linux_icon(id: &str) -> Result<tauri::image::Image<'static>, String> {
    let decoder = png::Decoder::new(std::io::Cursor::new(artwork(id)));
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let rgba = buf[..info.buffer_size()].to_vec();
    Ok(tauri::image::Image::new_owned(rgba, info.width, info.height))
}

#[cfg(windows)]
fn taskbar_is_dark() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let (mut light, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: `light` holds the 4 bytes that `size` promises.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&mut size),
        )
    };
    result.is_ok() && light == 0
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
fn artwork(id: &str) -> &'static [u8] {
    match id {
        "dark" => include_bytes!("../icons/variants/dark.png"),
        "ink" => include_bytes!("../icons/variants/ink.png"),
        "hyperlink" => include_bytes!("../icons/variants/hyperlink.png"),
        "graphite" => include_bytes!("../icons/variants/graphite.png"),
        "vellum" => include_bytes!("../icons/variants/vellum.png"),
        _ => include_bytes!("../icons/variants/white.png"),
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{
        NSData, NSDistributedNotificationCenter, NSNotification, NSObjectProtocol, NSOperationQueue, NSString,
        NSUserDefaults, ns_string,
    };
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use tw_core::settings::AppIcon;

    /// Read by the Dock tile plug-in (keep in sync with `crates/app/dock-tile/DockTile.m`).
    const DEFAULTS_KEY: &str = "AppIcon";

    thread_local! {
        static CHOICE: Cell<AppIcon> = const { Cell::new(AppIcon::Automatic) };
        static THEME_OBSERVER: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> =
            const { RefCell::new(None) };
    }

    pub fn apply(icon: AppIcon) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        CHOICE.set(icon);
        observe_system_theme();
        refresh(mtm);
        let defaults = NSUserDefaults::standardUserDefaults();
        // SAFETY: an NSString is a valid property-list value.
        unsafe { defaults.setObject_forKey(Some(&NSString::from_str(icon.id())), &NSString::from_str(DEFAULTS_KEY)) };
        // SAFETY: plain notification without object or user info.
        unsafe {
            let changed = format!("{}.AppIconChanged", tw_core::product::BUNDLE_ID);
            NSDistributedNotificationCenter::defaultCenter().postNotificationName_object_userInfo_deliverImmediately(
                &NSString::from_str(&changed),
                None,
                None,
                true,
            )
        };
    }

    fn refresh(mtm: MainThreadMarker) {
        let id = match CHOICE.get() {
            AppIcon::Automatic if system_dark() => "dark",
            AppIcon::Automatic => "white",
            fixed => fixed.id(),
        };
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(super::artwork(id)));
        // SAFETY: main thread (marker).
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
    }

    /// The system appearance (the app's own windows are always Light, so not `effectiveAppearance`).
    fn system_dark() -> bool {
        NSUserDefaults::standardUserDefaults()
            .stringForKey(ns_string!("AppleInterfaceStyle"))
            .is_some_and(|s| s.to_string() == "Dark")
    }

    fn observe_system_theme() {
        THEME_OBSERVER.with_borrow_mut(|slot| {
            if slot.is_some() {
                return;
            }
            let block = RcBlock::new(|_: NonNull<NSNotification>| {
                if let Some(mtm) = MainThreadMarker::new() {
                    refresh(mtm);
                }
            });
            // SAFETY: the block only touches main-thread state and runs on the main queue.
            let observer = unsafe {
                NSDistributedNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                    Some(ns_string!("AppleInterfaceThemeChangedNotification")),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
            };
            *slot = Some(observer);
        });
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn decodes_every_icon_variant() {
        for id in ["white", "dark", "ink", "hyperlink", "graphite", "vellum"] {
            let img = super::linux_icon(id).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(img.width() == 512 && img.height() == 512);
        }
    }
}
