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
//! Nothing is ever written into the `.app` (that would break its signature; owner decision R1).

use tauri::AppHandle;
use tw_core::settings::AppIcon;

/// Apply `icon` now (any thread).
pub fn apply(app: &AppHandle, icon: AppIcon) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.run_on_main_thread(move || macos::apply(icon));
    }
    #[cfg(not(target_os = "macos"))]
    {
        // LATER(issue-8): window/taskbar icon on Windows. LATER(issue-9): Linux.
        let _ = (app, icon);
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
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(artwork(id)));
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
