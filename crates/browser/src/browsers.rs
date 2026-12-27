//! One table of supported browsers: names, how to find them installed, where their
//! native-messaging registration lives on each system, and their extensions page.
//!
//! Every root and the platform are parameters, so the macOS, Windows and Linux
//! layouts can be tested on any computer. `cfg` sits only at the OS seam.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::protocol::BrowserId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Macos,
    Windows,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

pub struct Spec {
    pub id: BrowserId,
    pub name: &'static str,
    /// Folder to drag into the browser ("Paper Writer for Chrome").
    pub folder_name: &'static str,
    pub extensions_address: Option<&'static str>,
    /// LaunchServices bundle id (macOS).
    pub mac_bundle_id: Option<&'static str>,
    /// Bundle name in Applications (macOS fallback when Spotlight has no answer).
    pub mac_app: Option<&'static str>,
    /// Folder segments under `~/Library/Application Support/` for the registration.
    pub mac_folder: &'static [&'static str],
    /// Folder under `$XDG_CONFIG_HOME` for the registration.
    pub linux_folder: Option<&'static str>,
    /// Programs on `PATH`, most common first.
    pub linux_programs: &'static [&'static str],
    /// App Paths executable names in the Windows registry.
    pub windows_app_paths: &'static [&'static str],
    /// Registry prefix under `HKCU\` for the registration key.
    pub windows_registry: Option<&'static str>,
}

const CHROME: Spec = Spec {
    id: BrowserId::Chrome,
    name: "Chrome",
    folder_name: "Paper Writer for Chrome",
    extensions_address: Some("chrome://extensions"),
    mac_bundle_id: Some("com.google.Chrome"),
    mac_app: Some("Google Chrome.app"),
    mac_folder: &["Google", "Chrome"],
    linux_folder: Some("google-chrome"),
    linux_programs: &["google-chrome", "google-chrome-stable"],
    windows_app_paths: &["chrome.exe"],
    windows_registry: Some(r"Software\Google\Chrome"),
};

const EDGE: Spec = Spec {
    id: BrowserId::Edge,
    name: "Edge",
    folder_name: "Paper Writer for Edge",
    extensions_address: Some("edge://extensions"),
    mac_bundle_id: Some("com.microsoft.edgemac"),
    mac_app: Some("Microsoft Edge.app"),
    mac_folder: &["Microsoft Edge"],
    linux_folder: Some("microsoft-edge"),
    linux_programs: &["microsoft-edge", "microsoft-edge-stable"],
    windows_app_paths: &["msedge.exe"],
    windows_registry: Some(r"Software\Microsoft\Edge"),
};

const SEARCH: Spec = Spec {
    id: BrowserId::Search,
    name: "Search",
    folder_name: "Paper Writer for Search",
    extensions_address: None,
    mac_bundle_id: Some("com.officecommun.search"),
    mac_app: Some("Search.app"),
    // Search reads Chromium's folder as well as Chrome's and Edge's.
    mac_folder: &["Chromium"],
    linux_folder: None,
    linux_programs: &[],
    windows_app_paths: &[],
    windows_registry: None,
};

/// Fixed order in every list the app shows.
pub const ORDER: [BrowserId; 3] = [BrowserId::Chrome, BrowserId::Edge, BrowserId::Search];

pub fn spec(id: BrowserId) -> &'static Spec {
    match id {
        BrowserId::Chrome => &CHROME,
        BrowserId::Edge => &EDGE,
        BrowserId::Search => &SEARCH,
    }
}

/// Search is macOS only; Chrome and Edge work everywhere.
pub fn supported(platform: Platform, id: BrowserId) -> bool {
    match id {
        BrowserId::Search => platform == Platform::Macos,
        BrowserId::Chrome | BrowserId::Edge => true,
    }
}

/// `$XDG_CONFIG_HOME` when it is an absolute path, else `~/.config` (only Linux uses it).
pub fn config_home(platform: Platform, home: &Path, xdg: Option<&OsStr>) -> PathBuf {
    if platform != Platform::Linux {
        return home.join(".config");
    }
    xdg.filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"))
}

/// Roots and platform a layout needs. Tests build this for all three systems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub platform: Platform,
    pub home: PathBuf,
    /// The app's data folder (`<data>/browser/...`).
    pub data: PathBuf,
    /// `$XDG_CONFIG_HOME` on Linux, else `home/.config` (unused elsewhere).
    pub config_home: PathBuf,
    pub path_var: OsString,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationPlace {
    /// macOS and Linux: one file in the browser's own native-messaging folder.
    File(PathBuf),
    /// Windows: the file under `<data>/browser/` and the registry key pointing at it.
    Registry { file: PathBuf, key: String },
}

impl RegistrationPlace {
    pub fn file(&self) -> &Path {
        match self {
            RegistrationPlace::File(path) => path,
            RegistrationPlace::Registry { file, .. } => file,
        }
    }

    pub fn key(&self) -> Option<&str> {
        match self {
            RegistrationPlace::File(_) => None,
            RegistrationPlace::Registry { key, .. } => Some(key),
        }
    }
}

/// Windows registration key: `HKCU\Software\<vendor>\<Browser>\NativeMessagingHosts\<name>`.
pub fn windows_registry_key(id: BrowserId) -> Option<String> {
    let prefix = spec(id).windows_registry?;
    Some(format!(r"HKCU\{prefix}\NativeMessagingHosts\{}", crate::HOST_NAME))
}

/// Where the registration goes on `layout.platform`; `None` when the browser is not
/// supported there (Search outside macOS).
pub fn registration_place(layout: &Layout, id: BrowserId) -> Option<RegistrationPlace> {
    if !supported(layout.platform, id) {
        return None;
    }
    let s = spec(id);
    let file_name = format!("{}.json", crate::HOST_NAME);
    match layout.platform {
        Platform::Macos => {
            let mut dir = layout.home.join("Library").join("Application Support");
            for seg in s.mac_folder {
                dir.push(seg);
            }
            Some(RegistrationPlace::File(dir.join("NativeMessagingHosts").join(file_name)))
        }
        Platform::Linux => {
            let folder = s.linux_folder?;
            Some(RegistrationPlace::File(layout.config_home.join(folder).join("NativeMessagingHosts").join(file_name)))
        }
        Platform::Windows => {
            let file = layout.data.join("browser").join(file_name);
            let key = windows_registry_key(id)?;
            Some(RegistrationPlace::Registry { file, key })
        }
    }
}

/// Folder holding the copied extensions, one folder per browser.
pub fn extension_root(data: &Path) -> PathBuf {
    data.join("browser").join("extension")
}

pub fn extension_folder(layout: &Layout, id: BrowserId) -> PathBuf {
    extension_root(&layout.data).join(spec(id).folder_name)
}

/// System lookups the connection work needs. Implemented on the real OS by
/// [`LocalSystem`]; tests use a fake so nothing touches real browsers or the registry.
pub trait System: Send + Sync {
    fn installed(&self, id: BrowserId, layout: &Layout) -> Option<PathBuf>;
    fn registry_get(&self, key: &str) -> Option<String>;
    fn registry_set(&self, key: &str, value: &str) -> io::Result<()>;
    fn registry_delete(&self, key: &str) -> io::Result<()>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LocalSystem;

impl System for LocalSystem {
    fn installed(&self, id: BrowserId, layout: &Layout) -> Option<PathBuf> {
        match layout.platform {
            Platform::Macos => mac_installed(id, layout),
            Platform::Windows => windows_installed(id),
            Platform::Linux => linux_installed(id, layout),
        }
    }

    fn registry_get(&self, key: &str) -> Option<String> {
        query_registry(key)
    }

    fn registry_set(&self, key: &str, value: &str) -> io::Result<()> {
        set_registry(key, value)
    }

    fn registry_delete(&self, key: &str) -> io::Result<()> {
        delete_registry(key)
    }
}

/// macOS: LaunchServices gives the app bundle for a bundle id, without starting it.
/// Falls back to the Applications folders when LaunchServices has no entry.
pub fn mac_installed_with(
    id: BrowserId,
    home: &Path,
    system_applications: &Path,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let s = spec(id);
    if let Some(bundle) = s.mac_bundle_id
        && let Some(path) = find(bundle)
        && path.is_dir()
    {
        return Some(path);
    }
    let app = s.mac_app?;
    for dir in [system_applications.to_path_buf(), home.join("Applications")] {
        let path = dir.join(app);
        if path.is_dir() {
            return Some(path);
        }
    }
    None
}

fn mac_installed(id: BrowserId, layout: &Layout) -> Option<PathBuf> {
    mac_installed_with(id, &layout.home, Path::new("/Applications"), bundle_app_path)
}

#[cfg(target_os = "macos")]
fn bundle_app_path(bundle_id: &str) -> Option<PathBuf> {
    use std::ffi::{CString, c_char, c_void};
    type CFTypeRef = *const c_void;
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn LSCopyApplicationURLsForBundleIdentifier(bundle_id: CFTypeRef, error: *mut CFTypeRef) -> CFTypeRef;
        fn CFStringCreateWithCString(alloc: CFTypeRef, s: *const c_char, encoding: u32) -> CFTypeRef;
        fn CFArrayGetCount(array: CFTypeRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
        fn CFURLGetFileSystemRepresentation(url: CFTypeRef, resolve: u8, buffer: *mut u8, capacity: isize) -> u8;
        fn CFRelease(cf: CFTypeRef);
    }

    let cstr = CString::new(bundle_id).ok()?;
    // SAFETY: CoreFoundation objects are valid until released below; the buffer is
    // owned by this function and copied into a PathBuf before any object is released.
    unsafe {
        let cf_id = CFStringCreateWithCString(std::ptr::null(), cstr.as_ptr(), UTF8);
        if cf_id.is_null() {
            return None;
        }
        let urls = LSCopyApplicationURLsForBundleIdentifier(cf_id, std::ptr::null_mut());
        CFRelease(cf_id);
        if urls.is_null() {
            return None;
        }
        let mut out = None;
        if CFArrayGetCount(urls) > 0 {
            let url = CFArrayGetValueAtIndex(urls, 0);
            let mut buf = [0u8; 4096];
            if CFURLGetFileSystemRepresentation(url, 1, buf.as_mut_ptr(), buf.len() as isize) != 0 {
                let len = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
                if let Ok(path) = std::str::from_utf8(&buf[..len]) {
                    out = Some(PathBuf::from(path));
                }
            }
        }
        CFRelease(urls);
        out
    }
}

#[cfg(not(target_os = "macos"))]
fn bundle_app_path(_bundle_id: &str) -> Option<PathBuf> {
    None
}

/// Linux: known programs on `PATH`. Snap and Flatpak installs are left out because
/// they cannot start the app's helper; the docs say so.
pub fn linux_installed(id: BrowserId, layout: &Layout) -> Option<PathBuf> {
    if layout.platform != Platform::Linux || !supported(Platform::Linux, id) {
        return None;
    }
    let s = spec(id);
    for dir in std::env::split_paths(&layout.path_var) {
        if dir.as_os_str().is_empty() || is_snap_or_flatpak(&dir) {
            continue;
        }
        for name in s.linux_programs {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn is_snap_or_flatpak(dir: &Path) -> bool {
    dir.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s == "snap" || s.contains("flatpak")
    })
}

/// Windows: `App Paths` in the registry, current user first, then machine.
pub fn windows_app_path(id: BrowserId, get: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let s = spec(id);
    for exe in s.windows_app_paths {
        for hive in ["HKCU", "HKLM"] {
            let key = format!(r"{hive}\Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
            if let Some(value) = get(&key) {
                let value = value.trim().trim_matches('"');
                if !value.is_empty() {
                    return Some(PathBuf::from(value));
                }
            }
        }
    }
    None
}

fn windows_installed(id: BrowserId) -> Option<PathBuf> {
    windows_app_path(id, query_registry)
}

fn registry_command(args: &[&str]) -> io::Result<std::process::Output> {
    let mut cmd = Command::new("reg");
    cmd.args(args);
    tw_core::process::clean_env(&mut cmd, &[]);
    tw_core::process::isolate(&mut cmd);
    cmd.output()
}

fn parse_reg_sz(output: &str) -> Option<String> {
    for line in output.lines() {
        if let Some((_, rest)) = line.split_once("REG_SZ") {
            let value = rest.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn query_registry(key: &str) -> Option<String> {
    let out = registry_command(&["query", key, "/ve"]).ok()?;
    out.status.success().then(|| parse_reg_sz(&String::from_utf8_lossy(&out.stdout))).flatten()
}

fn set_registry(key: &str, value: &str) -> io::Result<()> {
    let out = registry_command(&["add", key, "/ve", "/d", value, "/f"])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("reg add failed: {}", String::from_utf8_lossy(&out.stderr).trim())))
    }
}

fn delete_registry(key: &str) -> io::Result<()> {
    if query_registry(key).is_none() {
        return Ok(());
    }
    let out = registry_command(&["delete", key, "/f"])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("reg delete failed: {}", String::from_utf8_lossy(&out.stderr).trim())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(platform: Platform, root: &Path) -> Layout {
        let home = root.join("home");
        Layout { platform, config_home: home.join(".config"), home, data: root.join("data"), path_var: OsString::new() }
    }

    #[test]
    fn registration_places_match_each_system_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        let mac = layout(Platform::Macos, root);
        let chrome = registration_place(&mac, BrowserId::Chrome).unwrap();
        assert_eq!(
            chrome.file(),
            mac.home.join(
                "Library/Application Support/Google/Chrome/NativeMessagingHosts/io.github.edtechstack.paperwriter.json"
            )
        );
        assert!(chrome.key().is_none());
        let edge = registration_place(&mac, BrowserId::Edge).unwrap();
        assert_eq!(
            edge.file(),
            mac.home.join(
                "Library/Application Support/Microsoft Edge/NativeMessagingHosts/io.github.edtechstack.paperwriter.json"
            )
        );
        let search = registration_place(&mac, BrowserId::Search).unwrap();
        assert_eq!(
            search.file(),
            mac.home.join(
                "Library/Application Support/Chromium/NativeMessagingHosts/io.github.edtechstack.paperwriter.json"
            )
        );

        let linux = layout(Platform::Linux, root);
        assert_eq!(
            registration_place(&linux, BrowserId::Chrome).unwrap().file(),
            linux.config_home.join("google-chrome/NativeMessagingHosts/io.github.edtechstack.paperwriter.json")
        );
        assert_eq!(
            registration_place(&linux, BrowserId::Edge).unwrap().file(),
            linux.config_home.join("microsoft-edge/NativeMessagingHosts/io.github.edtechstack.paperwriter.json")
        );
        assert!(registration_place(&linux, BrowserId::Search).is_none());

        let windows = layout(Platform::Windows, root);
        let chrome = registration_place(&windows, BrowserId::Chrome).unwrap();
        assert_eq!(chrome.file(), windows.data.join("browser/io.github.edtechstack.paperwriter.json"));
        assert_eq!(
            chrome.key(),
            Some(r"HKCU\Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter")
        );
        let edge = registration_place(&windows, BrowserId::Edge).unwrap();
        assert_eq!(edge.file(), chrome.file(), "one registration file under <data>/browser/");
        assert_eq!(
            edge.key(),
            Some(r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\io.github.edtechstack.paperwriter")
        );
        assert!(registration_place(&windows, BrowserId::Search).is_none());
    }

    #[test]
    fn extension_folders_are_one_per_browser_under_data() {
        let tmp = tempfile::tempdir().unwrap();
        let linux = layout(Platform::Linux, tmp.path());
        assert_eq!(
            extension_folder(&linux, BrowserId::Chrome),
            linux.data.join("browser/extension/Paper Writer for Chrome")
        );
        assert_eq!(
            extension_folder(&linux, BrowserId::Edge),
            linux.data.join("browser/extension/Paper Writer for Edge")
        );
        assert_eq!(
            extension_folder(&linux, BrowserId::Search),
            linux.data.join("browser/extension/Paper Writer for Search")
        );
    }

    #[test]
    fn xdg_config_home_is_respected_like_chrome() {
        let home = Path::new("/home/lena");
        assert_eq!(config_home(Platform::Linux, home, Some(OsStr::new("/xdg/config"))), Path::new("/xdg/config"));
        assert_eq!(
            config_home(Platform::Linux, home, Some(OsStr::new("relative/config"))),
            home.join(".config"),
            "relative values are ignored"
        );
        assert_eq!(config_home(Platform::Linux, home, Some(OsStr::new(""))), home.join(".config"));
        assert_eq!(config_home(Platform::Linux, home, None), home.join(".config"));
    }

    #[test]
    fn linux_detection_skips_snap_and_flatpak_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let snap = root.join("snap/bin");
        let flatpak = root.join("flatpak/exports/bin");
        let normal = root.join("usr/bin");
        for dir in [&snap, &flatpak, &normal] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(snap.join("google-chrome"), "").unwrap();
        std::fs::write(flatpak.join("google-chrome-stable"), "").unwrap();
        let mut layout = layout(Platform::Linux, root);
        layout.path_var = std::env::join_paths([&snap, &flatpak, &normal]).unwrap();
        assert_eq!(linux_installed(BrowserId::Chrome, &layout), None);

        std::fs::write(normal.join("google-chrome-stable"), "").unwrap();
        assert_eq!(linux_installed(BrowserId::Chrome, &layout), Some(normal.join("google-chrome-stable")));
        assert_eq!(linux_installed(BrowserId::Edge, &layout), None);
        assert_eq!(linux_installed(BrowserId::Search, &layout), None);

        std::fs::write(normal.join("microsoft-edge"), "").unwrap();
        assert_eq!(linux_installed(BrowserId::Edge, &layout), Some(normal.join("microsoft-edge")));
    }

    #[test]
    fn mac_detection_uses_bundle_ids_then_applications() {
        assert_eq!(spec(BrowserId::Chrome).mac_bundle_id, Some("com.google.Chrome"));
        assert_eq!(spec(BrowserId::Edge).mac_bundle_id, Some("com.microsoft.edgemac"));
        assert_eq!(spec(BrowserId::Search).mac_bundle_id, Some("com.officecommun.search"));

        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let system_apps = tmp.path().join("Applications");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&system_apps).unwrap();
        let found = tmp.path().join("Elsewhere/Chrome.app");
        std::fs::create_dir_all(&found).unwrap();
        assert_eq!(
            mac_installed_with(BrowserId::Chrome, &home, &system_apps, |id| {
                assert_eq!(id, "com.google.Chrome");
                Some(found.clone())
            }),
            Some(found)
        );
        assert_eq!(mac_installed_with(BrowserId::Chrome, &home, &system_apps, |_| None), None);

        let user_app = home.join("Applications/Search.app");
        std::fs::create_dir_all(&user_app).unwrap();
        assert_eq!(mac_installed_with(BrowserId::Search, &home, &system_apps, |_| None), Some(user_app));
        std::fs::create_dir_all(system_apps.join("Microsoft Edge.app")).unwrap();
        assert_eq!(
            mac_installed_with(BrowserId::Edge, &home, &system_apps, |_| None),
            Some(system_apps.join("Microsoft Edge.app"))
        );
    }

    #[test]
    fn windows_detection_reads_app_paths_current_user_first() {
        let value = |key: &str| match key {
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe" => {
                Some(r#""C:\Users\lena\AppData\Local\Google\Chrome\Application\chrome.exe""#.to_string())
            }
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe" => {
                Some(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".to_string())
            }
            _ => None,
        };
        assert_eq!(
            windows_app_path(BrowserId::Chrome, value),
            Some(PathBuf::from(r"C:\Users\lena\AppData\Local\Google\Chrome\Application\chrome.exe"))
        );
        assert_eq!(
            windows_app_path(BrowserId::Edge, value),
            Some(PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"))
        );
        assert_eq!(windows_app_path(BrowserId::Search, value), None);
    }

    #[test]
    fn registry_output_is_parsed_as_a_path() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Google\\Chrome\\NativeMessagingHosts\\io.github.edtechstack.paperwriter\r\n    (Default)    REG_SZ    C:\\Users\\lena\\AppData\\Local\\Paper Writer\\browser\\io.github.edtechstack.paperwriter.json\r\n\r\n";
        assert_eq!(
            parse_reg_sz(out).as_deref(),
            Some(r"C:\Users\lena\AppData\Local\Paper Writer\browser\io.github.edtechstack.paperwriter.json")
        );
        assert_eq!(parse_reg_sz("no value"), None);
    }
}
