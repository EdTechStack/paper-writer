//! One table of supported browsers: names, how to find them installed, where their
//! native-messaging registration lives on each system, and their extensions page.
//!
//! Every root and the platform are parameters, so the macOS, Windows and Linux
//! layouts can be tested on any computer. `cfg` sits only at the OS seam.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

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

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hive {
    CurrentUser,
    LocalMachine,
}

#[cfg(any(windows, test))]
fn split_hive(key: &str) -> Option<(Hive, &str)> {
    if let Some(rest) = key.strip_prefix(r"HKCU\") {
        Some((Hive::CurrentUser, rest))
    } else if let Some(rest) = key.strip_prefix(r"HKLM\") {
        Some((Hive::LocalMachine, rest))
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn decode_registry_sz(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> =
        bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).take_while(|unit| *unit != 0).collect();
    let text = String::from_utf16(&units).ok()?;
    (!text.is_empty()).then_some(text)
}

/// The real Windows registry, through the Win32 API (UTF-16; never a console process).
#[cfg(windows)]
mod registry {
    use std::io;
    use std::ptr;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_WOW64_64KEY, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteKeyExW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW,
    };

    use super::{Hive, decode_registry_sz, split_hive};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn hive_handle(hive: Hive) -> HKEY {
        match hive {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        }
    }

    pub fn get(key: &str) -> Option<String> {
        let (hive, subkey) = split_hive(key)?;
        let subkey = wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        // SAFETY: `subkey` is a valid NUL-terminated UTF-16 string; the key is closed below.
        let status = unsafe { RegOpenKeyExW(hive_handle(hive), subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) };
        if status != ERROR_SUCCESS {
            return None;
        }
        let mut kind: u32 = 0;
        let mut size: u32 = 0;
        // SAFETY: valid open key; the first call asks for the byte length only.
        let status = unsafe { RegQueryValueExW(hkey, ptr::null(), ptr::null(), &mut kind, ptr::null_mut(), &mut size) };
        let result = (|| {
            if status != ERROR_SUCCESS || size == 0 || size > 1024 * 1024 {
                return None;
            }
            let mut bytes = vec![0u8; size as usize];
            // SAFETY: buffer holds `size` bytes; `size` is updated by the API.
            let status =
                unsafe { RegQueryValueExW(hkey, ptr::null(), ptr::null(), &mut kind, bytes.as_mut_ptr(), &mut size) };
            if status != ERROR_SUCCESS {
                return None;
            }
            bytes.truncate(size as usize);
            decode_registry_sz(&bytes)
        })();
        // SAFETY: `hkey` was opened successfully above.
        unsafe { RegCloseKey(hkey) };
        result
    }

    pub fn set(key: &str, value: &str) -> io::Result<()> {
        let Some((hive, subkey)) = split_hive(key) else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsupported registry key"));
        };
        let subkey = wide(subkey);
        let mut hkey: HKEY = ptr::null_mut();
        // SAFETY: pointers are valid for the call; null security attributes use the process default.
        let status = unsafe {
            RegCreateKeyExW(
                hive_handle(hive),
                subkey.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE | KEY_WOW64_64KEY,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if status != ERROR_SUCCESS {
            return Err(io::Error::other(format!("could not open the registry key ({status})")));
        }
        let value = wide(value);
        let bytes = value.len() * 2;
        // SAFETY: `hkey` is open; the value buffer is valid UTF-16 for `bytes` bytes.
        let status = unsafe { RegSetValueExW(hkey, ptr::null(), 0, REG_SZ, value.as_ptr().cast(), bytes as u32) };
        // SAFETY: `hkey` was opened successfully above.
        unsafe { RegCloseKey(hkey) };
        if status != ERROR_SUCCESS {
            return Err(io::Error::other(format!("could not write the registry value ({status})")));
        }
        Ok(())
    }

    pub fn delete(key: &str) -> io::Result<()> {
        let Some((hive, subkey)) = split_hive(key) else {
            return Ok(());
        };
        let subkey = wide(subkey);
        // SAFETY: `subkey` is a valid NUL-terminated UTF-16 string.
        let status = unsafe { RegDeleteKeyExW(hive_handle(hive), subkey.as_ptr(), KEY_WOW64_64KEY, 0) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(io::Error::other(format!("could not remove the registry key ({status})")))
        }
    }
}

#[cfg(not(windows))]
mod registry {
    use std::io;

    pub fn get(_key: &str) -> Option<String> {
        None
    }
    pub fn set(_key: &str, _value: &str) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "the Windows registry is not available here"))
    }
    pub fn delete(_key: &str) -> io::Result<()> {
        Ok(())
    }
}

fn query_registry(key: &str) -> Option<String> {
    registry::get(key)
}

fn set_registry(key: &str, value: &str) -> io::Result<()> {
    registry::set(key, value)
}

fn delete_registry(key: &str) -> io::Result<()> {
    registry::delete(key)
}

/// Demo worlds have their own system: all supported browsers are installed and the
/// Windows registry is a file under the demo root, so nothing reads or writes the real
/// computer and every picture is the same.
#[derive(Debug, Clone)]
pub struct DemoSystem {
    registry_file: PathBuf,
}

impl DemoSystem {
    pub fn new(data: &Path) -> Self {
        DemoSystem { registry_file: data.join("browser").join("demo-registry.json") }
    }

    fn load(&self) -> HashMap<String, String> {
        std::fs::read(&self.registry_file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn save(&self, map: &HashMap<String, String>) -> io::Result<()> {
        if map.is_empty() {
            return match std::fs::remove_file(&self.registry_file) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
            };
        }
        let bytes = serde_json::to_vec_pretty(map).map_err(io::Error::other)?;
        tw_core::fsutil::write_atomic(&self.registry_file, &bytes)
    }
}

/// Demo worlds fake the computer (every supported browser installed) and keep
/// registrations under the demo root. The two states that fake cannot draw —
/// "no supported browser" and "Move Paper Writer first" — need one small, loud
/// seam: `<data>/browser/demo-world.json`. Demo mode only; never read elsewhere.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct DemoWorld {
    #[serde(default)]
    pub no_browsers: bool,
    #[serde(default)]
    pub move_app_first: bool,
}

/// The demo seam file (`<data>/browser/demo-world.json`).
pub fn demo_world_path(data: &Path) -> PathBuf {
    data.join("browser").join("demo-world.json")
}

/// What the demo world asks the fake system to hide. Missing or broken file = normal demo.
pub fn demo_world(data: &Path) -> DemoWorld {
    std::fs::read(demo_world_path(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl System for DemoSystem {
    fn installed(&self, id: BrowserId, layout: &Layout) -> Option<PathBuf> {
        let world = self.registry_file.with_file_name("demo-world.json");
        if std::fs::read(&world)
            .ok()
            .and_then(|b| serde_json::from_slice::<DemoWorld>(&b).ok())
            .is_some_and(|w| w.no_browsers)
        {
            return None;
        }
        supported(layout.platform, id).then(|| PathBuf::from(format!("/demo/{}", spec(id).name)))
    }

    fn registry_get(&self, key: &str) -> Option<String> {
        self.load().get(key).cloned()
    }

    fn registry_set(&self, key: &str, value: &str) -> io::Result<()> {
        let mut map = self.load();
        map.insert(key.to_string(), value.to_string());
        self.save(&map)
    }

    fn registry_delete(&self, key: &str) -> io::Result<()> {
        let mut map = self.load();
        map.remove(key);
        self.save(&map)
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
        let absolute = if cfg!(windows) { r"C:\xdg\config" } else { "/xdg/config" };
        assert_eq!(config_home(Platform::Linux, home, Some(OsStr::new(absolute))), Path::new(absolute));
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
        let chrome_path = r#""C:\Users\Jürgen\AppData\Local\Google\Chrome\Application\chrome.exe""#;
        let value = |key: &str| match key {
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe" => Some(chrome_path.to_string()),
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe" => {
                Some(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".to_string())
            }
            _ => None,
        };
        assert_eq!(
            windows_app_path(BrowserId::Chrome, value),
            Some(PathBuf::from(r"C:\Users\Jürgen\AppData\Local\Google\Chrome\Application\chrome.exe"))
        );
        assert_eq!(
            windows_app_path(BrowserId::Edge, value),
            Some(PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"))
        );
        assert_eq!(windows_app_path(BrowserId::Search, value), None);
    }

    #[test]
    fn registry_values_keep_unicode_paths() {
        let path = r"C:\Users\Jürgen\AppData\Local\Paper Writer\browser\io.github.edtechstack.paperwriter.json";
        let mut bytes: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        bytes.extend([0, 0]);
        assert_eq!(decode_registry_sz(&bytes).as_deref(), Some(path));
        assert_eq!(decode_registry_sz(&[0, 0]), None);
        assert_eq!(split_hive(r"HKCU\Software\Google\Chrome"), Some((Hive::CurrentUser, r"Software\Google\Chrome")));
        assert_eq!(split_hive(r"HKLM\Software\Microsoft"), Some((Hive::LocalMachine, r"Software\Microsoft")));
        assert_eq!(split_hive(r"Other\Key"), None);
    }

    #[test]
    fn demo_system_has_supported_browsers_and_its_registry_under_the_demo_root() {
        for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            let layout = layout(platform, root);
            let system = DemoSystem::new(&layout.data);
            for id in ORDER {
                assert_eq!(system.installed(id, &layout).is_some(), supported(platform, id), "{platform:?} {id:?}");
            }
            let key = r"HKCU\Software\Google\Chrome\NativeMessagingHosts\io.github.edtechstack.paperwriter";
            assert_eq!(system.registry_get(key), None);
            system.registry_set(key, r"C:\Users\Jürgen\Paper Writer\host.json").unwrap();
            let file = layout.data.join("browser/demo-registry.json");
            assert!(file.is_file(), "demo registry lives under the demo root");
            assert_eq!(
                DemoSystem::new(&layout.data).registry_get(key).as_deref(),
                Some(r"C:\Users\Jürgen\Paper Writer\host.json")
            );
            system.registry_delete(key).unwrap();
            assert_eq!(system.registry_get(key), None);
            assert!(!file.exists(), "empty demo registry is removed");
        }
    }
    #[test]
    fn demo_world_seam_hides_browsers_only_when_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        assert_eq!(demo_world(&data), DemoWorld::default());
        let system = DemoSystem::new(&data);
        let layout = layout(Platform::Macos, tmp.path());
        assert!(system.installed(BrowserId::Chrome, &layout).is_some());

        std::fs::create_dir_all(data.join("browser")).unwrap();
        std::fs::write(demo_world_path(&data), r#"{"no_browsers":true}"#).unwrap();
        assert!(demo_world(&data).no_browsers);
        for id in ORDER {
            assert_eq!(system.installed(id, &layout), None, "{id:?}");
        }
        std::fs::write(demo_world_path(&data), r#"{"move_app_first":true}"#).unwrap();
        assert!(demo_world(&data).move_app_first);
        assert!(system.installed(BrowserId::Chrome, &layout).is_some());
    }
}
