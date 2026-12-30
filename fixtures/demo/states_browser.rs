//! Demo states for Settings › Save papers from your browser (boards 21C–21G).
//!
//! The demo's fake computer has Chrome, Edge and (on the Mac) Search installed. Every
//! browser state is seeded under the demo root exactly as the real app writes it:
//! a native-messaging registration file and `seen/<browser>.json`. The UI never
//! invents browser state. The two states the fake system cannot draw ("no supported
//! browser", "Move Paper Writer first") use the small demo seam file
//! `<data>/browser/demo-world.json` (see `browser::browsers::DemoWorld`).

use std::ffi::OsString;
use std::path::Path;

use browser::browsers::{self, DemoSystem, Layout, Platform, RegistrationPlace, System};
use browser::connect::{BrowserId, REGISTRATION_DESCRIPTION, Registration};
use browser::ids;
use browser::inbox::{Inbox, Seen};
use chrono::{DateTime, Utc};
use tw_core::{AppResult, Paths};

/// Registrations written by the screens. Everything else is reset, so one screen's
/// browser state never leaks into another screen.
const CHROME: [&str; 5] = ["21C.waiting", "21C.connected", "21C.menu", "21D", "21D.connected"];
const CHROME_OLD: [&str; 1] = ["21C.silent"];
const WAITING_CHROME_WITH_HELP: [&str; 1] = ["21D.waiting"];
const EDGE_WAITING: [&str; 1] = ["21D.edge"];
const SEARCH_WAITING: [&str; 1] = ["21E"];
const CHROME_CONNECTED: [&str; 1] = ["21F"];

fn layout(paths: &Paths) -> Layout {
    let home = paths.data.parent().map(Path::to_path_buf).unwrap_or_else(|| paths.data.clone());
    Layout {
        platform: Platform::current(),
        config_home: home.join(".config"),
        home,
        data: paths.data.clone(),
        path_var: OsString::new(),
    }
}

fn registration_path() -> String {
    if cfg!(target_os = "windows") {
        r"C:\Program Files\Paper Writer\paper-writer.exe".into()
    } else if cfg!(target_os = "macos") {
        "/Applications/Paper Writer.app/Contents/MacOS/paper-writer".into()
    } else {
        "/opt/paper-writer/paper-writer".into()
    }
}

fn registration() -> Registration {
    Registration {
        name: browser::HOST_NAME.to_string(),
        description: REGISTRATION_DESCRIPTION.to_string(),
        path: registration_path(),
        kind: "stdio".to_string(),
        allowed_origins: vec![ids::origin(ids::EXTENSION_ID)],
    }
}

/// Clear every browser file the demo might have left: registrations in the fake
/// home, seen marks, extension folders and the demo seam.
fn reset(layout: &Layout) {
    if layout.data.join("browser").exists() {
        let _ = std::fs::remove_dir_all(layout.data.join("browser"));
    }
    for id in browsers::ORDER {
        if let Some(place) = browsers::registration_place(layout, id) {
            let _ = std::fs::remove_file(place.file());
        }
    }
    // A previous screen might have left an empty registration folder under the demo root.
    let _ = std::fs::remove_dir(layout.home.join("Library/Application Support"));
}

/// Write the registration file (and on Windows the demo registry value) for `id`.
fn register(paths: &Paths, layout: &Layout, id: BrowserId) -> AppResult<()> {
    let Some(place) = browsers::registration_place(layout, id) else { return Ok(()) };
    let file = place.file();
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(&registration())?;
    tw_core::fsutil::write_atomic(file, &bytes)?;
    if let RegistrationPlace::Registry { key, .. } = &place {
        DemoSystem::new(&paths.data).registry_set(key, &file.to_string_lossy())?;
    }
    Ok(())
}

/// Write `seen/<browser>.json` = the extension said hello at `at`.
fn hello(paths: &Paths, id: BrowserId, at: DateTime<Utc>) -> AppResult<()> {
    Inbox::new(&paths.data).write_seen(&Seen {
        browser: id,
        extension_version: env!("CARGO_PKG_VERSION").to_string(),
        at,
    })?;
    Ok(())
}

fn seed_waiting(paths: &Paths, layout: &Layout, id: BrowserId) -> AppResult<()> {
    register(paths, layout, id)
}

fn seed_connected(paths: &Paths, layout: &Layout, id: BrowserId, at: DateTime<Utc>) -> AppResult<()> {
    register(paths, layout, id)?;
    hello(paths, id, at)
}

fn seed_seam(layout: &Layout, json: serde_json::Value) -> AppResult<()> {
    let file = browsers::demo_world_path(&layout.data);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    tw_core::fsutil::write_atomic(&file, &serde_json::to_vec_pretty(&json)?)?;
    Ok(())
}

/// Apply the browser state a deep link needs. `screen == None` (interactive `--demo`)
/// leaves whatever the user connected alone; every `--screen` run starts clean.
pub fn apply(paths: &Paths, screen: Option<&str>) -> AppResult<()> {
    let Some(code) = screen else { return Ok(()) };
    let layout = layout(paths);
    reset(&layout);

    // Frozen seed time is 2026-11-05 13:36 UTC. "Today" = 12:36 UTC; Monday = 2026-10-19.
    let today = "2026-11-05T12:36:00Z".parse::<DateTime<Utc>>().expect("valid today");
    let monday = "2026-10-19T09:00:00Z".parse::<DateTime<Utc>>().expect("valid Monday");

    if CHROME.contains(&code) || WAITING_CHROME_WITH_HELP.contains(&code) {
        if code == "21C.waiting" || code == "21D" || WAITING_CHROME_WITH_HELP.contains(&code) {
            seed_waiting(paths, &layout, BrowserId::Chrome)?;
        } else {
            seed_connected(paths, &layout, BrowserId::Chrome, today)?;
        }
    } else if CHROME_OLD.contains(&code) {
        seed_connected(paths, &layout, BrowserId::Chrome, monday)?;
    } else if CHROME_CONNECTED.contains(&code) {
        seed_connected(paths, &layout, BrowserId::Chrome, today)?;
    } else if EDGE_WAITING.contains(&code) {
        seed_waiting(paths, &layout, BrowserId::Edge)?;
    } else if SEARCH_WAITING.contains(&code) {
        seed_waiting(paths, &layout, BrowserId::Search)?;
    } else if code == "21C.none" {
        seed_seam(&layout, serde_json::json!({ "no_browsers": true }))?;
    } else if code == "21C.disk" {
        seed_seam(&layout, serde_json::json!({ "move_app_first": true }))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use browser::connect::{self, BrowserConnections, BrowserState, Machine};

    fn world() -> (tempfile::TempDir, Paths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(tmp.path());
        paths.ensure().unwrap();
        (tmp, paths)
    }

    fn machine(paths: &Paths) -> Machine {
        // Same seam as services::browser_connect::machine: the demo marker points at a
        // translocated app path so "Move Paper Writer to Applications first" shows up.
        let moved = browsers::demo_world(&paths.data).move_app_first;
        Machine {
            layout: layout(paths),
            exe: if moved {
                PathBuf::from("/AppTranslocation/demo/Paper Writer.app/Contents/MacOS/paper-writer")
            } else {
                PathBuf::from("/app/paper-writer")
            },
            appimage: None,
            source: PathBuf::from("/none"),
            system: Box::new(DemoSystem::new(&paths.data)),
            now: crate::seed_now(),
            read_only_volume: false,
        }
    }

    fn connections(paths: &Paths) -> BrowserConnections {
        connect::connections(&machine(paths))
    }

    fn state_of(paths: &Paths, id: BrowserId) -> Option<BrowserState> {
        connections(paths).browsers.into_iter().find(|b| b.id == id).map(|b| b.state)
    }

    #[test]
    fn seeds_waiting_connected_and_silent_from_registration_and_seen_files() {
        let (_tmp, paths) = world();
        apply(&paths, Some("21C.waiting")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Waiting));
        assert!(connections(&paths).browsers.iter().any(|b| b.id == BrowserId::Edge));

        apply(&paths, Some("21C.connected")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Connected));

        apply(&paths, Some("21C.menu")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Connected));

        apply(&paths, Some("21C.silent")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Silent));
        assert_eq!(state_of(&paths, BrowserId::Edge), Some(BrowserState::NotConnected));
    }

    #[test]
    fn seeds_the_sheet_and_card_states_including_edge_and_search() {
        let (_tmp, paths) = world();
        for code in ["21D", "21D.waiting"] {
            apply(&paths, Some(code)).unwrap();
            assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Waiting), "{code}");
        }
        apply(&paths, Some("21D.connected")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Connected));

        apply(&paths, Some("21D.edge")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Edge), Some(BrowserState::Waiting));
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::NotConnected));

        apply(&paths, Some("21E")).unwrap();
        if Platform::current() == Platform::Macos {
            assert_eq!(state_of(&paths, BrowserId::Search), Some(BrowserState::Waiting));
        }

        apply(&paths, Some("21F")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Connected));
        apply(&paths, Some("21F.off")).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::NotConnected));
    }

    #[test]
    fn seeds_the_two_demo_seams_and_resets_between_screens() {
        let (_tmp, paths) = world();
        apply(&paths, Some("21C.connected")).unwrap();
        apply(&paths, Some("21C.none")).unwrap();
        let all = connections(&paths);
        assert!(all.browsers.is_empty(), "no supported browser on this computer");
        assert!(!all.move_app_first);

        apply(&paths, Some("21C.disk")).unwrap();
        let all = connections(&paths);
        // A disk image is a Mac state (the board); the seam file is still written everywhere.
        assert_eq!(all.move_app_first, Platform::current() == Platform::Macos);
        assert!(!all.browsers.is_empty(), "rows stay visible, buttons off");

        apply(&paths, Some("21C")).unwrap();
        let all = connections(&paths);
        assert!(!all.move_app_first);
        assert!(all.browsers.iter().all(|b| b.state == BrowserState::NotConnected));
    }

    #[test]
    fn interactive_demo_keeps_browser_connections_the_user_made() {
        let (_tmp, paths) = world();
        apply(&paths, Some("21C.waiting")).unwrap();
        apply(&paths, None).unwrap();
        assert_eq!(state_of(&paths, BrowserId::Chrome), Some(BrowserState::Waiting));
    }
}
