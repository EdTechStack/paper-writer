//! Which browsers are on this computer and how they are connected. Slice `connect`.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;
use tw_core::fsutil;
use tw_core::{AppError, AppResult};

use crate::browsers::{self, Layout, Platform, RegistrationPlace, System};
use crate::ids;
use crate::inbox::{Inbox, Seen};

pub use crate::protocol::BrowserId;

/// No sign of life for this long: the browser row says it may be switched off.
const SILENT_AFTER_DAYS: i64 = 14;
/// "Try it with this paper": the paper of the design boards.
pub const TRY_URL: &str = "https://arxiv.org/abs/1706.03762";
pub const REGISTRATION_DESCRIPTION: &str = "Paper Writer";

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

/// What a browser reads to start our helper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Registration {
    pub name: String,
    pub description: String,
    pub path: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub allowed_origins: Vec<String>,
}

/// Everything the connection work reads from the computer. The app builds one from
/// its paths; tests build one with temp folders and a fake [`System`].
pub struct Machine {
    pub layout: Layout,
    /// Path of the running app program (`current_exe`).
    pub exe: PathBuf,
    /// `$APPIMAGE` on Linux when the app runs from an AppImage.
    pub appimage: Option<PathBuf>,
    /// Folder with the extension files to copy (`manifest.json` inside).
    pub source: PathBuf,
    pub system: Box<dyn System>,
    pub now: DateTime<Utc>,
    /// Whether the program's volume is read-only (`statfs` `MNT_RDONLY` on macOS).
    /// A parameter so the rule can be tested on every computer.
    pub read_only_volume: bool,
}

/// `/AppTranslocation/` (quarantined app) or a read-only volume (mounted disk image).
/// A writable `/Volumes/` folder is an ordinary external drive and is allowed.
pub fn needs_move_first(path: &Path, read_only_volume: bool) -> bool {
    let s = path.to_string_lossy().replace('\\', "/");
    s.starts_with("/AppTranslocation/") || s.contains("/AppTranslocation/") || read_only_volume
}

/// Whether the volume holding `path` is mounted read-only. Only macOS uses this rule;
/// elsewhere the answer is always `false`.
#[cfg(target_os = "macos")]
pub fn volume_is_read_only(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;

    let Ok(c_path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut fs: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a valid C string and `fs` is a valid buffer for statfs.
    let ok = unsafe { libc::statfs(c_path.as_ptr(), &mut fs) } == 0;
    ok && (fs.f_flags & libc::MNT_RDONLY as u32) != 0
}

#[cfg(not(target_os = "macos"))]
pub fn volume_is_read_only(_path: &Path) -> bool {
    false
}

/// The app runs from a read-only volume or a translocated path: wait until it is moved.
pub fn move_app_first(m: &Machine) -> bool {
    m.layout.platform == Platform::Macos
        && (needs_move_first(&m.exe, m.read_only_volume)
            || m.appimage.as_ref().is_some_and(|p| needs_move_first(p, m.read_only_volume)))
}

/// Program path written into the registration. AppImage: `$APPIMAGE` (the mount path
/// changes on every start); otherwise the running program itself.
pub fn program_path(m: &Machine) -> AppResult<PathBuf> {
    let path = match &m.appimage {
        Some(appimage) if m.layout.platform == Platform::Linux && !appimage.as_os_str().is_empty() => appimage.clone(),
        _ => m.exe.clone(),
    };
    if path.as_os_str().is_empty() {
        return Err(AppError::internal("Could not find the Paper Writer program"));
    }
    if m.layout.platform == Platform::Macos && needs_move_first(&path, m.read_only_volume) {
        return Err(AppError::invalid("Move Paper Writer to Applications first"));
    }
    Ok(path)
}

/// A developer build outside a demo must not point the user's browser at `target/debug`.
/// Connecting by a click stays possible; only the start-up refresh is skipped.
pub fn refresh_allowed(debug_build: bool, demo: bool) -> bool {
    !debug_build || demo
}

fn registration_ours(reg: &Registration) -> bool {
    reg.name == crate::HOST_NAME
        && reg.kind == "stdio"
        && reg.allowed_origins.iter().any(|origin| origin == &ids::origin(ids::EXTENSION_ID))
}

fn read_registration(path: &Path) -> Option<Registration> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn ours_at(path: &Path) -> bool {
    read_registration(path).is_some_and(|reg| registration_ours(&reg))
}

fn paths_equal(platform: Platform, value: &str, file: &Path) -> bool {
    let value = value.trim().trim_matches('"');
    let file = file.to_string_lossy();
    match platform {
        Platform::Windows => value.replace('/', "\\").eq_ignore_ascii_case(&file.replace('/', "\\")),
        Platform::Macos | Platform::Linux => value == file,
    }
}

/// Is the browser connected (our registration file and, on Windows, our key)?
pub fn registered(m: &Machine, id: BrowserId) -> bool {
    let Some(place) = browsers::registration_place(&m.layout, id) else {
        return false;
    };
    if !ours_at(place.file()) {
        return false;
    }
    match place {
        RegistrationPlace::File(_) => true,
        RegistrationPlace::Registry { file, key } => {
            m.system.registry_get(&key).is_some_and(|value| paths_equal(m.layout.platform, &value, &file))
        }
    }
}

fn ensure_can_write(m: &Machine, place: &RegistrationPlace) -> AppResult<()> {
    let conflict =
        || AppError::conflict("Another program already uses this browser connection. Paper Writer did not change it.");
    if place.file().exists() && !ours_at(place.file()) {
        return Err(conflict());
    }
    if let RegistrationPlace::Registry { file, key } = place
        && let Some(value) = m.system.registry_get(key)
        && !paths_equal(m.layout.platform, &value, file)
    {
        return Err(conflict());
    }
    Ok(())
}

/// The version that identifies an extension build: `version_name` (prereleases such as
/// `0.11.0-rc.1`) when present, else Chrome's numeric `version`.
pub(crate) fn manifest_value_version(value: &serde_json::Value) -> Option<String> {
    ["version_name", "version"].into_iter().find_map(|key| {
        value.get(key).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
    })
}

/// The app carries a readable extension.
fn check_source(source: &Path) -> AppResult<()> {
    let manifest = source.join("manifest.json");
    if !manifest.is_file() {
        return Err(AppError::not_found(
            "The browser extension is missing from this copy of Paper Writer. Reinstall Paper Writer and try again.",
        )
        .with_detail(manifest.display().to_string()));
    }
    let bytes = fs::read(&manifest)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| {
        AppError::invalid("The browser extension in this copy is damaged. Reinstall Paper Writer and try again.")
            .with_detail(e.to_string())
    })?;
    manifest_value_version(&value).ok_or_else(|| {
        AppError::invalid("The browser extension in this copy is damaged. Reinstall Paper Writer and try again.")
            .with_detail("manifest.json has no version")
    })?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// Every file of `source` is in `folder` with the same content. More files there are fine: a
/// browser may add its own.
fn has_all_of(folder: &Path, source: &Path) -> std::io::Result<bool> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let there = folder.join(entry.file_name());
        let same = if entry.file_type()?.is_dir() {
            has_all_of(&there, &entry.path())?
        } else {
            fs::read(&there).ok() == Some(fs::read(entry.path())?)
        };
        if !same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Copy `source` into `folder`, replacing it only when a file differs or is missing.
/// The copy is made beside and then swapped in, so the folder path never changes and the
/// browser never sees half a folder. Returns whether the folder was replaced.
fn install_extension(folder: &Path, source: &Path) -> AppResult<bool> {
    if folder.is_dir() && has_all_of(folder, source)? {
        return Ok(false);
    }
    let parent = folder.parent().ok_or_else(|| {
        AppError::internal("The extension folder has no parent").with_detail(folder.display().to_string())
    })?;
    fs::create_dir_all(parent)?;
    let name = folder.file_name().and_then(|n| n.to_str()).unwrap_or("extension");
    let id = ulid::Ulid::new().to_string();
    let new_dir = parent.join(format!(".{name}.new-{id}"));
    let old_dir = parent.join(format!(".{name}.old-{id}"));
    if let Err(e) = copy_dir(source, &new_dir) {
        let _ = fsutil::remove_dir_all(&new_dir);
        return Err(AppError::internal("Could not copy the browser extension")
            .with_detail(format!("{}: {e}", new_dir.display())));
    }
    let had_old = folder.exists();
    if had_old && let Err(e) = fsutil::rename(folder, &old_dir) {
        let _ = fsutil::remove_dir_all(&new_dir);
        return Err(e.into());
    }
    if let Err(e) = fsutil::rename(&new_dir, folder) {
        if had_old {
            let _ = fsutil::rename(&old_dir, folder);
        }
        let _ = fsutil::remove_dir_all(&new_dir);
        return Err(e.into());
    }
    if had_old {
        let _ = fsutil::remove_dir_all(&old_dir);
    }
    Ok(true)
}

fn registration_for(m: &Machine, id: BrowserId) -> AppResult<Registration> {
    // Search reads Chrome's folder before Chromium's and takes the first file it finds, so once
    // Search is connected every registration has to let it in.
    let allowed_origins = if id == BrowserId::Search || registered(m, BrowserId::Search) {
        let folder = browsers::extension_folder(&m.layout, BrowserId::Search);
        ids::accepted_ids(&m.layout.home, &folder).iter().map(|id| ids::origin(id)).collect()
    } else {
        vec![ids::origin(ids::EXTENSION_ID)]
    };
    Ok(Registration {
        name: crate::HOST_NAME.to_string(),
        description: REGISTRATION_DESCRIPTION.to_string(),
        path: program_path(m)?.to_string_lossy().into_owned(),
        kind: "stdio".to_string(),
        allowed_origins,
    })
}

/// Write the registration file atomically (and on Windows the HKCU value). Skips a write
/// when nothing changed. Returns whether anything was written.
fn write_registration(m: &Machine, place: &RegistrationPlace, reg: &Registration) -> AppResult<bool> {
    let bytes = serde_json::to_vec_pretty(reg)
        .map_err(|e| AppError::internal("Could not encode the registration").with_detail(e.to_string()))?;
    let file = place.file();
    let existed = file.exists();
    let mut changed = false;
    if fs::read(file).ok().as_deref() != Some(bytes.as_slice()) {
        if let Err(e) = fsutil::write_atomic(file, &bytes) {
            return Err(AppError::internal("Could not write the browser connection").with_detail(e.to_string()));
        }
        changed = true;
    }
    if let RegistrationPlace::Registry { file, key } = place {
        let value = file.to_string_lossy().into_owned();
        let current_ok = m.system.registry_get(key).is_some_and(|v| paths_equal(m.layout.platform, &v, file));
        if !current_ok {
            if let Err(e) = m.system.registry_set(key, &value) {
                if !existed {
                    let _ = fs::remove_file(file);
                }
                return Err(AppError::internal("Could not register the browser connection").with_detail(e.to_string()));
            }
            changed = true;
        }
    }
    Ok(changed)
}

/// Connect a browser: write the extension folder and the registration. Nothing is written
/// when the browser is not supported or someone else's registration occupies the place.
pub fn connect(m: &Machine, id: BrowserId) -> AppResult<BrowserConnection> {
    let place = browsers::registration_place(&m.layout, id)
        .ok_or_else(|| AppError::invalid(format!("{} is not supported on this computer", browsers::spec(id).name)))?;
    if move_app_first(m) {
        return Err(AppError::invalid("Move Paper Writer to Applications first"));
    }
    program_path(m)?;
    ensure_can_write(m, &place)?;
    check_source(&m.source)?;
    let folder = browsers::extension_folder(&m.layout, id);
    install_extension(&folder, &m.source)?;
    write_registration(m, &place, &registration_for(m, id)?)?;
    admit(m)?;
    // Set up again on a silent browser: forget the old hello, so the row shows
    // "waiting" and turns to "connected" with the next hello.
    match fs::remove_file(seen_file(&m.layout.data, id)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(connection(m, id))
}

fn seen_file(data: &Path, id: BrowserId) -> PathBuf {
    let name =
        serde_json::to_value(id).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "other".into());
    Inbox::new(data).seen_folder().join(format!("{name}.json"))
}

/// Remove the registration (only when it is ours) and the extension folder, so the next
/// connection starts clean. A foreign file is left alone.
pub fn disconnect(m: &Machine, id: BrowserId) -> AppResult<BrowserConnection> {
    let Some(place) = browsers::registration_place(&m.layout, id) else {
        return Ok(connection(m, id));
    };
    match &place {
        RegistrationPlace::File(path) => {
            if ours_at(path) {
                fs::remove_file(path)?;
            }
        }
        RegistrationPlace::Registry { file, key } => {
            if let Some(value) = m.system.registry_get(key)
                && paths_equal(m.layout.platform, &value, file)
            {
                m.system.registry_delete(key).map_err(|e| {
                    AppError::internal("Could not remove the browser connection").with_detail(e.to_string())
                })?;
            }
            let other_uses_file = browsers::ORDER.iter().any(|other| {
                *other != id
                    && browsers::supported(m.layout.platform, *other)
                    && matches!(
                        browsers::registration_place(&m.layout, *other),
                        Some(RegistrationPlace::Registry { file: other_file, key: other_key })
                            if other_file == *file
                                && m.system.registry_get(&other_key)
                                    .is_some_and(|v| paths_equal(m.layout.platform, &v, &other_file))
                    )
            });
            if !other_uses_file && ours_at(file) {
                fs::remove_file(file)?;
            }
        }
    }
    if id == BrowserId::Search {
        // The other browsers' registrations let Search in too: take that back.
        admit(m)?;
    }
    let folder = browsers::extension_folder(&m.layout, id);
    if folder.exists() {
        fsutil::remove_dir_all(&folder)?;
    }
    let root = browsers::extension_root(&m.layout.data);
    if root.is_dir() && fs::read_dir(&root).is_ok_and(|mut entries| entries.next().is_none()) {
        let _ = fs::remove_dir(&root);
    }
    let seen = seen_file(&m.layout.data, id);
    match fs::remove_file(&seen) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(connection(m, id))
}

/// State of one browser from its registration, `seen/<browser>.json` and the extension
/// folder's last change.
pub fn connection(m: &Machine, id: BrowserId) -> BrowserConnection {
    let spec = browsers::spec(id);
    let is_registered = registered(m, id);
    let seen = Inbox::new(&m.layout.data).seen(id);
    let state = if !is_registered {
        BrowserState::NotConnected
    } else {
        match &seen {
            None => BrowserState::Waiting,
            Some(seen) => {
                let keepalive = Duration::days(SILENT_AFTER_DAYS);
                let old_hello = m.now.signed_duration_since(seen.at) > keepalive;
                let folder = browsers::extension_folder(&m.layout, id);
                let changed_long_after_hello = fs::metadata(&folder)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .map(DateTime::<Utc>::from)
                    .is_some_and(|changed| changed.signed_duration_since(seen.at) > keepalive);
                if old_hello || changed_long_after_hello { BrowserState::Silent } else { BrowserState::Connected }
            }
        }
    };
    BrowserConnection {
        id,
        name: spec.name.to_string(),
        state,
        last_seen: seen.map(|Seen { at, .. }| at.to_rfc3339()),
        extensions_address: spec.extensions_address.map(str::to_string),
        folder_name: spec.folder_name.to_string(),
    }
}

/// Installed browsers we support, in the fixed order, with their state.
pub fn connections(m: &Machine) -> BrowserConnections {
    let mut browsers = Vec::new();
    for id in browsers::ORDER {
        if !browsers::supported(m.layout.platform, id) {
            continue;
        }
        if m.system.installed(id, &m.layout).is_some() {
            browsers.push(connection(m, id));
        }
    }
    BrowserConnections { move_app_first: move_app_first(m), browsers }
}

/// Every start: for connected browsers only, refresh the program path and replace the
/// extension folder when its version differs. Never from a read-only volume or translocated app.
pub fn refresh(m: &Machine) -> AppResult<()> {
    if move_app_first(m) {
        tracing::info!("app runs from a disk image; browser connections were not refreshed");
        return Ok(());
    }
    let connected: Vec<BrowserId> = browsers::ORDER
        .into_iter()
        .filter(|id| browsers::supported(m.layout.platform, *id) && registered(m, *id))
        .collect();
    if connected.is_empty() {
        return Ok(());
    }
    check_source(&m.source)?;
    for id in connected {
        let folder = browsers::extension_folder(&m.layout, id);
        install_extension(&folder, &m.source)?;
    }
    admit(m)
}

/// Bring the registrations of all connected browsers up to date: the program's path and the ids
/// that may call it. Search makes a new id for every folder the extension is loaded from, so this
/// also runs while the app waits for the first contact.
pub fn admit(m: &Machine) -> AppResult<()> {
    if move_app_first(m) {
        return Ok(());
    }
    for id in browsers::ORDER {
        if !browsers::supported(m.layout.platform, id) || !registered(m, id) {
            continue;
        }
        let Some(place) = browsers::registration_place(&m.layout, id) else {
            continue;
        };
        if place.file().exists() && !ours_at(place.file()) {
            continue;
        }
        write_registration(m, &place, &registration_for(m, id)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::sync::{Arc, Mutex};

    use chrono::TimeZone;
    use tw_core::ErrorKind;

    use crate::browsers::Layout;
    use crate::ids::{EXTENSION_ID, origin};
    use crate::protocol::BrowserId;

    #[derive(Clone, Default)]
    struct FakeSystem {
        installed: Arc<Mutex<HashMap<BrowserId, PathBuf>>>,
        registry: Arc<Mutex<HashMap<String, String>>>,
    }

    impl System for FakeSystem {
        fn installed(&self, id: BrowserId, _layout: &Layout) -> Option<PathBuf> {
            self.installed.lock().unwrap().get(&id).cloned()
        }
        fn registry_get(&self, key: &str) -> Option<String> {
            self.registry.lock().unwrap().get(key).cloned()
        }
        fn registry_set(&self, key: &str, value: &str) -> std::io::Result<()> {
            self.registry.lock().unwrap().insert(key.to_string(), value.to_string());
            Ok(())
        }
        fn registry_delete(&self, key: &str) -> std::io::Result<()> {
            self.registry.lock().unwrap().remove(key);
            Ok(())
        }
    }

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        source: PathBuf,
        fake: FakeSystem,
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 27, 10, 0, 0).unwrap()
    }

    fn write_source(dir: &Path, version: &str, js: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("manifest.json"),
            serde_json::json!({"manifest_version": 3, "version": version}).to_string(),
        )
        .unwrap();
        fs::write(dir.join("background.js"), js).unwrap();
    }

    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let source = root.join("extension-dist");
        write_source(&source, "0.10.0", "v1");
        Fixture { _tmp: tmp, root, source, fake: FakeSystem::default() }
    }

    fn layout_for(platform: Platform, root: &Path) -> Layout {
        let home = root.join("home");
        Layout {
            platform,
            data: root.join("data"),
            config_home: browsers::config_home(platform, &home, None),
            home,
            path_var: OsString::new(),
        }
    }

    fn exe_for(platform: Platform, root: &Path) -> PathBuf {
        match platform {
            Platform::Macos => PathBuf::from("/Applications/Paper Writer.app/Contents/MacOS/paper-writer"),
            Platform::Windows => PathBuf::from(r"C:\Program Files\Paper Writer\paper-writer.exe"),
            Platform::Linux => root.join("opt/paper-writer/paper-writer"),
        }
    }

    fn machine_with(
        f: &Fixture,
        layout: Layout,
        exe: PathBuf,
        appimage: Option<PathBuf>,
        now: DateTime<Utc>,
    ) -> Machine {
        Machine {
            layout,
            exe,
            appimage,
            source: f.source.clone(),
            system: Box::new(f.fake.clone()),
            now,
            read_only_volume: false,
        }
    }

    fn machine_on(f: &Fixture, platform: Platform, now: DateTime<Utc>) -> Machine {
        let layout = layout_for(platform, &f.root);
        let exe = exe_for(platform, &f.root);
        machine_with(f, layout, exe, None, now)
    }

    #[test]
    fn connect_writes_registration_and_folder_on_all_three_layouts() {
        for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
            for id in [BrowserId::Chrome, BrowserId::Edge] {
                let f = fixture();
                let m = machine_on(&f, platform, now());
                let conn = connect(&m, id).unwrap();
                assert_eq!(conn.state, BrowserState::Waiting);
                assert_eq!(conn.name, browsers::spec(id).name);
                assert_eq!(conn.folder_name, format!("Paper Writer for {}", browsers::spec(id).name));

                let place = browsers::registration_place(&m.layout, id).unwrap();
                let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
                assert_eq!(reg.name, crate::HOST_NAME);
                assert_eq!(reg.description, REGISTRATION_DESCRIPTION);
                assert_eq!(reg.kind, "stdio");
                assert_eq!(reg.path, exe_for(platform, &f.root).to_string_lossy());
                assert_eq!(reg.allowed_origins, vec![origin(EXTENSION_ID)]);

                let folder = browsers::extension_folder(&m.layout, id);
                assert_eq!(
                    folder,
                    f.root.join("data/browser/extension").join(format!("Paper Writer for {}", browsers::spec(id).name))
                );
                assert_eq!(
                    fs::read_to_string(folder.join("manifest.json")).unwrap(),
                    fs::read_to_string(f.source.join("manifest.json")).unwrap()
                );
                assert_eq!(fs::read_to_string(folder.join("background.js")).unwrap(), "v1");

                match &place {
                    RegistrationPlace::File(path) => {
                        assert!(path.is_file());
                        assert!(path.starts_with(f.root.join("home")), "{}", path.display());
                    }
                    RegistrationPlace::Registry { file, key } => {
                        assert!(file.is_file());
                        assert!(file.starts_with(f.root.join("data/browser")));
                        assert_eq!(f.fake.registry_get(key).as_deref(), Some(file.to_string_lossy().as_ref()));
                    }
                }
            }
        }
    }

    #[test]
    fn a_changed_extension_of_the_same_version_is_replaced_and_extra_files_stay() {
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let folder = browsers::extension_folder(&m.layout, BrowserId::Chrome);
        fs::write(folder.join("made-by-chrome"), "x").unwrap();
        refresh(&m).unwrap();
        assert!(folder.join("made-by-chrome").exists(), "nothing changed: the folder is left alone");
        fs::write(f.source.join("background.js"), "same version, new code").unwrap();
        refresh(&m).unwrap();
        assert_eq!(fs::read_to_string(folder.join("background.js")).unwrap(), "same version, new code");
    }

    /// What went wrong in the owner's test: the extension was loaded from Downloads, and Search
    /// found Chrome's registration first.
    #[test]
    fn search_gets_in_from_any_folder_and_through_chromes_registration() {
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        let origins = |id| {
            let place = browsers::registration_place(&m.layout, id).unwrap();
            serde_json::from_slice::<Registration>(&fs::read(place.file()).unwrap()).unwrap().allowed_origins
        };
        connect(&m, BrowserId::Chrome).unwrap();
        assert_eq!(origins(BrowserId::Chrome), vec![origin(EXTENSION_ID)]);
        connect(&m, BrowserId::Search).unwrap();
        assert_eq!(origins(BrowserId::Chrome).len(), 2);
        assert_eq!(origins(BrowserId::Chrome), origins(BrowserId::Search));

        let loaded = "ejffknhngjgckjdangjfigfponhpccgm";
        let list = m.layout.home.join("Library/Application Support/Search/Extensions");
        fs::create_dir_all(list.join(loaded)).unwrap();
        let manifest = serde_json::json!({ "key": crate::ids::EXTENSION_KEY });
        fs::write(list.join(loaded).join("manifest.json"), manifest.to_string()).unwrap();
        let installed = serde_json::json!([{ "id": loaded, "fromStore": false }]);
        fs::write(list.join("installed.json"), installed.to_string()).unwrap();
        admit(&m).unwrap();
        for id in [BrowserId::Chrome, BrowserId::Search] {
            assert!(origins(id).contains(&origin(loaded)), "{id:?}");
        }
        assert!(!browsers::registration_place(&m.layout, BrowserId::Edge).unwrap().file().exists());

        disconnect(&m, BrowserId::Search).unwrap();
        assert_eq!(origins(BrowserId::Chrome), vec![origin(EXTENSION_ID)]);
    }

    #[test]
    fn search_connects_only_on_mac_and_uses_the_folder_id() {
        for platform in [Platform::Windows, Platform::Linux] {
            let f = fixture();
            let m = machine_on(&f, platform, now());
            assert!(browsers::registration_place(&m.layout, BrowserId::Search).is_none());
            let err = connect(&m, BrowserId::Search).unwrap_err();
            assert_eq!(err.kind, ErrorKind::Invalid);
            assert!(!browsers::extension_folder(&m.layout, BrowserId::Search).exists());
        }
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        let conn = connect(&m, BrowserId::Search).unwrap();
        assert_eq!(conn.folder_name, "Paper Writer for Search");
        let folder = browsers::extension_folder(&m.layout, BrowserId::Search);
        assert!(folder.is_dir());
        let place = browsers::registration_place(&m.layout, BrowserId::Search).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        let folder_origin = origin(&ids::id_from_folder(&folder));
        assert_eq!(reg.allowed_origins.len(), 2);
        assert!(reg.allowed_origins.contains(&origin(EXTENSION_ID)));
        assert!(reg.allowed_origins.contains(&folder_origin));
    }

    #[test]
    fn disconnect_leaves_nothing_on_each_layout() {
        for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
            for id in [BrowserId::Chrome, BrowserId::Edge] {
                let f = fixture();
                let m = machine_on(&f, platform, now());
                connect(&m, id).unwrap();
                let inbox = Inbox::new(&m.layout.data);
                inbox.write_seen(&Seen { browser: id, extension_version: "0.10.0".into(), at: now() }).unwrap();
                let place = browsers::registration_place(&m.layout, id).unwrap();
                let folder = browsers::extension_folder(&m.layout, id);
                assert!(place.file().is_file() && folder.is_dir());

                let conn = disconnect(&m, id).unwrap();
                assert_eq!(conn.state, BrowserState::NotConnected);
                assert!(!place.file().exists(), "{:?}", place);
                if let Some(key) = place.key() {
                    assert!(f.fake.registry_get(key).is_none());
                }
                assert!(!folder.exists());
                assert!(!browsers::extension_root(&m.layout.data).exists());
                assert!(inbox.seen(id).is_none());
            }
        }
    }

    #[test]
    fn windows_one_registration_file_serves_both_browsers() {
        let f = fixture();
        let m = machine_on(&f, Platform::Windows, now());
        connect(&m, BrowserId::Chrome).unwrap();
        connect(&m, BrowserId::Edge).unwrap();
        let chrome = browsers::registration_place(&m.layout, BrowserId::Chrome).unwrap();
        let edge = browsers::registration_place(&m.layout, BrowserId::Edge).unwrap();
        assert_eq!(chrome.file(), edge.file());
        assert!(chrome.file().is_file());

        disconnect(&m, BrowserId::Chrome).unwrap();
        assert!(chrome.file().is_file(), "Edge still needs it");
        assert!(f.fake.registry_get(chrome.key().unwrap()).is_none());
        assert!(f.fake.registry_get(edge.key().unwrap()).is_some());

        disconnect(&m, BrowserId::Edge).unwrap();
        assert!(!chrome.file().exists());
    }

    #[test]
    fn a_foreign_registration_file_survives_connect_refresh_and_disconnect() {
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        let place = browsers::registration_place(&m.layout, BrowserId::Search).unwrap();
        let foreign = br#"{"name":"io.github.edtechstack.paperwriter","description":"Other","path":"/usr/local/bin/other-helper","type":"stdio","allowed_origins":["chrome-extension://someoneelse/"]}"#;
        fs::create_dir_all(place.file().parent().unwrap()).unwrap();
        fs::write(place.file(), foreign).unwrap();

        let err = connect(&m, BrowserId::Search).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Conflict);
        assert_eq!(fs::read(place.file()).unwrap(), foreign);
        assert!(
            !browsers::extension_folder(&m.layout, BrowserId::Search).exists(),
            "nothing is written before the conflict check"
        );

        refresh(&m).unwrap();
        assert_eq!(fs::read(place.file()).unwrap(), foreign);
        disconnect(&m, BrowserId::Search).unwrap();
        assert_eq!(fs::read(place.file()).unwrap(), foreign);
    }

    #[test]
    fn a_foreign_windows_registry_key_survives() {
        let f = fixture();
        let m = machine_on(&f, Platform::Windows, now());
        let place = browsers::registration_place(&m.layout, BrowserId::Chrome).unwrap();
        let key = place.key().unwrap().to_string();
        let foreign = r"C:\Other\host.json".to_string();
        f.fake.registry.lock().unwrap().insert(key.clone(), foreign.clone());

        let err = connect(&m, BrowserId::Chrome).unwrap_err();
        assert_eq!(err.kind, ErrorKind::Conflict);
        assert_eq!(f.fake.registry_get(&key), Some(foreign.clone()));
        assert!(!place.file().exists());

        disconnect(&m, BrowserId::Chrome).unwrap();
        assert_eq!(f.fake.registry_get(&key), Some(foreign));
    }

    #[test]
    fn refresh_with_nothing_changed_touches_nothing() {
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let place = browsers::registration_place(&m.layout, BrowserId::Chrome).unwrap();
        let folder = browsers::extension_folder(&m.layout, BrowserId::Chrome);
        let reg_file = place.file().to_path_buf();
        let before_file = fs::metadata(&reg_file).unwrap().modified().unwrap();
        let before_dir = fs::metadata(&folder).unwrap().modified().unwrap();
        let before_manifest = fs::metadata(folder.join("manifest.json")).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        refresh(&m).unwrap();

        assert_eq!(fs::metadata(&reg_file).unwrap().modified().unwrap(), before_file);
        assert_eq!(fs::metadata(&folder).unwrap().modified().unwrap(), before_dir);
        assert_eq!(fs::metadata(folder.join("manifest.json")).unwrap().modified().unwrap(), before_manifest);
        let names: Vec<_> =
            fs::read_dir(browsers::extension_root(&m.layout.data)).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["Paper Writer for Chrome"]);
    }

    #[test]
    fn refresh_corrects_the_program_path_after_a_move_or_appimage_rename() {
        // macOS: app moved to another folder.
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let place = browsers::registration_place(&m.layout, BrowserId::Chrome).unwrap();
        let moved = PathBuf::from("/Applications/Moved/Paper Writer.app/Contents/MacOS/paper-writer");
        let m2 = machine_with(&f, m.layout.clone(), moved.clone(), None, now());
        refresh(&m2).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        assert_eq!(reg.path, moved.to_string_lossy());

        // Windows: exe moved.
        let f = fixture();
        let m = machine_on(&f, Platform::Windows, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let place = browsers::registration_place(&m.layout, BrowserId::Chrome).unwrap();
        let moved = PathBuf::from(r"D:\Apps\Paper Writer\paper-writer.exe");
        let m2 = machine_with(&f, m.layout.clone(), moved.clone(), None, now());
        refresh(&m2).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        assert_eq!(reg.path, moved.to_string_lossy());

        // Linux: AppImage file renamed; the mount path inside is not registered.
        let f = fixture();
        let layout = layout_for(Platform::Linux, &f.root);
        let old_image = f.root.join("Downloads/PaperWriter-old.AppImage");
        let m = machine_with(&f, layout.clone(), f.root.join("tmp/.mount_old/AppRun"), Some(old_image), now());
        connect(&m, BrowserId::Chrome).unwrap();
        let place = browsers::registration_place(&layout, BrowserId::Chrome).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        assert!(reg.path.ends_with("PaperWriter-old.AppImage"));
        let renamed = f.root.join("Downloads/PaperWriter-new.AppImage");
        let m2 = machine_with(&f, layout.clone(), m.exe.clone(), Some(renamed.clone()), now());
        refresh(&m2).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        assert_eq!(reg.path, renamed.to_string_lossy());
    }

    #[test]
    fn only_a_read_only_volume_or_translocation_needs_moving_first() {
        assert!(needs_move_first(
            Path::new("/Volumes/Paper Writer/Paper Writer.app/Contents/MacOS/paper-writer"),
            true
        ));
        assert!(needs_move_first(
            Path::new("/private/var/folders/x/d/AppTranslocation/ABC/d/Paper Writer.app/Contents/MacOS/paper-writer"),
            false
        ));
        assert!(
            !needs_move_first(Path::new("/Volumes/Backup/Paper Writer.app/Contents/MacOS/paper-writer"), false),
            "a writable external drive is not a disk image"
        );
        assert!(!needs_move_first(Path::new("/Applications/Paper Writer.app/Contents/MacOS/paper-writer"), false));
    }

    #[test]
    fn a_read_only_volume_or_translocated_app_never_registers() {
        let f = fixture();
        let layout = layout_for(Platform::Macos, &f.root);
        let disk_image = PathBuf::from("/Volumes/Paper Writer/Paper Writer.app/Contents/MacOS/paper-writer");
        let mut read_only = machine_with(&f, layout.clone(), disk_image, None, now());
        read_only.read_only_volume = true;
        let translocated = PathBuf::from(
            "/private/var/folders/x/d/AppTranslocation/ABC/d/Paper Writer.app/Contents/MacOS/paper-writer",
        );
        let translocated = machine_with(&f, layout.clone(), translocated, None, now());
        for m in [read_only, translocated] {
            assert!(move_app_first(&m));
            assert!(connections(&m).move_app_first);
            let err = connect(&m, BrowserId::Chrome).unwrap_err();
            assert!(err.message.contains("Move Paper Writer to Applications first"), "{}", err.message);
            assert!(!browsers::extension_folder(&layout, BrowserId::Chrome).exists());
        }

        let f = fixture();
        let good = machine_on(&f, Platform::Macos, now());
        connect(&good, BrowserId::Chrome).unwrap();
        let place = browsers::registration_place(&good.layout, BrowserId::Chrome).unwrap();
        let bytes = fs::read(place.file()).unwrap();
        let mut bad = machine_with(
            &f,
            good.layout.clone(),
            PathBuf::from("/Volumes/Paper Writer/Paper Writer.app/Contents/MacOS/paper-writer"),
            None,
            now(),
        );
        bad.read_only_volume = true;
        refresh(&bad).unwrap();
        assert_eq!(fs::read(place.file()).unwrap(), bytes);
    }

    #[test]
    fn a_writable_external_drive_can_connect() {
        let f = fixture();
        let layout = layout_for(Platform::Macos, &f.root);
        let external = PathBuf::from("/Volumes/Backup/Paper Writer.app/Contents/MacOS/paper-writer");
        let m = machine_with(&f, layout.clone(), external.clone(), None, now());
        assert!(!move_app_first(&m));
        assert!(!connections(&m).move_app_first);
        let conn = connect(&m, BrowserId::Chrome).unwrap();
        assert_eq!(conn.state, BrowserState::Waiting);
        let place = browsers::registration_place(&layout, BrowserId::Chrome).unwrap();
        let reg: Registration = serde_json::from_slice(&fs::read(place.file()).unwrap()).unwrap();
        assert_eq!(reg.path, external.to_string_lossy());
    }

    #[test]
    fn demo_connections_are_the_same_on_every_computer() {
        for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
            let f = fixture();
            let layout = layout_for(platform, &f.root);
            let m = Machine {
                layout: layout.clone(),
                exe: exe_for(platform, &f.root),
                appimage: None,
                source: f.source.clone(),
                system: Box::new(crate::browsers::DemoSystem::new(&layout.data)),
                now: now(),
                read_only_volume: false,
            };
            let list = connections(&m);
            let ids: Vec<BrowserId> = list.browsers.iter().map(|b| b.id).collect();
            let expected: &[BrowserId] = if platform == Platform::Macos {
                &[BrowserId::Chrome, BrowserId::Edge, BrowserId::Search]
            } else {
                &[BrowserId::Chrome, BrowserId::Edge]
            };
            assert_eq!(ids, expected);
            assert!(list.browsers.iter().all(|b| b.state == BrowserState::NotConnected));
        }
    }

    #[test]
    fn connecting_again_clears_the_old_hello_and_waits() {
        let f = fixture();
        let mut m = machine_on(&f, Platform::Macos, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let inbox = Inbox::new(&m.layout.data);
        inbox.write_seen(&Seen { browser: BrowserId::Chrome, extension_version: "0.10.0".into(), at: now() }).unwrap();
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::Connected);

        let conn = connect(&m, BrowserId::Chrome).unwrap();
        assert_eq!(conn.state, BrowserState::Waiting, "set up again forgets the old hello");
        assert!(inbox.seen(BrowserId::Chrome).is_none());

        m.now = now() + chrono::Duration::minutes(5);
        inbox.write_seen(&Seen { browser: BrowserId::Chrome, extension_version: "0.10.0".into(), at: m.now }).unwrap();
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::Connected);
    }

    #[test]
    fn a_developer_build_outside_a_demo_does_not_refresh_at_start() {
        assert!(!refresh_allowed(true, false));
        assert!(refresh_allowed(true, true));
        assert!(refresh_allowed(false, false));
        assert!(refresh_allowed(false, true));
    }

    #[test]
    fn a_new_extension_version_replaces_the_folder_at_the_same_path() {
        let f = fixture();
        let m = machine_on(&f, Platform::Linux, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let folder = browsers::extension_folder(&m.layout, BrowserId::Chrome);
        assert_eq!(fs::read_to_string(folder.join("background.js")).unwrap(), "v1");
        fs::write(folder.join("stale.txt"), "old").unwrap();

        write_source(&f.source, "0.11.0", "v2");
        fs::remove_file(f.source.join("background.js")).unwrap();
        fs::write(f.source.join("panel.js"), "new").unwrap();
        refresh(&m).unwrap();

        assert_eq!(browsers::extension_folder(&m.layout, BrowserId::Chrome), folder);
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["version"], "0.11.0");
        assert_eq!(fs::read_to_string(folder.join("panel.js")).unwrap(), "new");
        assert!(!folder.join("background.js").exists());
        assert!(!folder.join("stale.txt").exists());
        let names: Vec<String> = fs::read_dir(browsers::extension_root(&m.layout.data))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["Paper Writer for Chrome"]);
    }

    #[test]
    fn prerelease_versions_use_version_name_and_replace_rc1_with_rc2() {
        let f = fixture();
        let m = machine_on(&f, Platform::Linux, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let folder = browsers::extension_folder(&m.layout, BrowserId::Chrome);

        let write = |version_name: &str, js: &str| {
            fs::write(
                f.source.join("manifest.json"),
                serde_json::json!({
                    "manifest_version": 3,
                    "version": "0.11.0",
                    "version_name": version_name,
                })
                .to_string(),
            )
            .unwrap();
            fs::write(f.source.join("background.js"), js).unwrap();
        };

        write("0.11.0-rc.1", "v2");
        refresh(&m).unwrap();
        assert_eq!(fs::read_to_string(folder.join("background.js")).unwrap(), "v2");
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["version_name"], "0.11.0-rc.1");

        write("0.11.0-rc.2", "v3");
        refresh(&m).unwrap();
        assert_eq!(fs::read_to_string(folder.join("background.js")).unwrap(), "v3");
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["version_name"], "0.11.0-rc.2");
    }

    #[test]
    fn a_missing_extension_is_a_clear_error_and_keeps_the_old_folder() {
        let f = fixture();
        let m = machine_on(&f, Platform::Macos, now());
        connect(&m, BrowserId::Chrome).unwrap();
        let folder = browsers::extension_folder(&m.layout, BrowserId::Chrome);
        let manifest = fs::read(folder.join("manifest.json")).unwrap();

        let bad = Machine {
            layout: m.layout.clone(),
            exe: m.exe.clone(),
            appimage: None,
            source: f.root.join("missing"),
            system: Box::new(f.fake.clone()),
            now: now(),
            read_only_volume: false,
        };
        let err = refresh(&bad).unwrap_err();
        assert_eq!(err.kind, ErrorKind::NotFound);
        assert!(err.message.contains("browser extension"), "{}", err.message);
        assert_eq!(fs::read(folder.join("manifest.json")).unwrap(), manifest);

        let other = fixture();
        let m = machine_on(&other, Platform::Macos, now());
        let bad = Machine {
            layout: m.layout.clone(),
            exe: m.exe.clone(),
            appimage: None,
            source: other.root.join("missing"),
            system: Box::new(other.fake.clone()),
            now: now(),
            read_only_volume: false,
        };
        let err = connect(&bad, BrowserId::Chrome).unwrap_err();
        assert_eq!(err.kind, ErrorKind::NotFound);
        assert!(err.message.contains("browser extension"), "{}", err.message);
        assert!(!browsers::extension_folder(&m.layout, BrowserId::Chrome).exists());
    }

    #[test]
    fn states_follow_registration_and_last_hello() {
        let f = fixture();
        let mut m = machine_on(&f, Platform::Macos, now());
        f.fake.installed.lock().unwrap().insert(BrowserId::Chrome, PathBuf::from("/Applications/Google Chrome.app"));
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::NotConnected);

        connect(&m, BrowserId::Chrome).unwrap();
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::Waiting);
        assert_eq!(connection(&m, BrowserId::Chrome).last_seen, None);

        let hello = now() - chrono::Duration::hours(2);
        Inbox::new(&m.layout.data)
            .write_seen(&Seen { browser: BrowserId::Chrome, extension_version: "0.10.0".into(), at: hello })
            .unwrap();
        let conn = connection(&m, BrowserId::Chrome);
        assert_eq!(conn.state, BrowserState::Connected);
        assert_eq!(conn.last_seen, Some(hello.to_rfc3339()));

        m.now = now() + chrono::Duration::days(13);
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::Connected);
        m.now = now() + chrono::Duration::days(15);
        assert_eq!(connection(&m, BrowserId::Chrome).state, BrowserState::Silent);

        f.fake.installed.lock().unwrap().insert(BrowserId::Edge, PathBuf::from("/Applications/Microsoft Edge.app"));
        f.fake.installed.lock().unwrap().insert(BrowserId::Search, PathBuf::from("/Applications/Search.app"));
        let list = connections(&m);
        assert_eq!(
            list.browsers.iter().map(|b| b.id).collect::<Vec<_>>(),
            [BrowserId::Chrome, BrowserId::Edge, BrowserId::Search]
        );
        assert_eq!(list.browsers[0].state, BrowserState::Silent);
        assert_eq!(list.browsers[1].state, BrowserState::NotConnected);
        assert_eq!(list.browsers[0].extensions_address.as_deref(), Some("chrome://extensions"));
        assert_eq!(list.browsers[1].extensions_address.as_deref(), Some("edge://extensions"));
        assert_eq!(list.browsers[2].extensions_address, None);
        assert!(!list.move_app_first);
    }

    #[test]
    fn connections_leave_search_out_off_mac() {
        for platform in [Platform::Windows, Platform::Linux] {
            let f = fixture();
            let m = machine_on(&f, platform, now());
            {
                let mut installed = f.fake.installed.lock().unwrap();
                installed.insert(BrowserId::Chrome, PathBuf::from("/x/chrome"));
                installed.insert(BrowserId::Edge, PathBuf::from("/x/edge"));
                installed.insert(BrowserId::Search, PathBuf::from("/x/search"));
            }
            let list = connections(&m);
            assert_eq!(list.browsers.iter().map(|b| b.id).collect::<Vec<_>>(), [BrowserId::Chrome, BrowserId::Edge]);
        }
    }

    #[test]
    fn linux_registration_follows_xdg_config_home() {
        let f = fixture();
        let layout = Layout {
            platform: Platform::Linux,
            home: f.root.join("home"),
            data: f.root.join("data"),
            config_home: f.root.join("xdg"),
            path_var: OsString::new(),
        };
        let m = machine_with(&f, layout.clone(), exe_for(Platform::Linux, &f.root), None, now());
        connect(&m, BrowserId::Chrome).unwrap();
        assert!(f.root.join("xdg/google-chrome/NativeMessagingHosts/io.github.edtechstack.paperwriter.json").is_file());
        connect(&m, BrowserId::Edge).unwrap();
        assert!(
            f.root.join("xdg/microsoft-edge/NativeMessagingHosts/io.github.edtechstack.paperwriter.json").is_file()
        );
    }
}
