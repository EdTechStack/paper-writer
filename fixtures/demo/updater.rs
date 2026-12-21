//! Updater demo states (artboard 10A-update and its side frames).
//!
//! The backend seeds the state the deep link shows; the UI never hard-codes a
//! state. Demo mode never touches the network (`services::updater`).

use chrono::{DateTime, Utc};

/// One seeded updater state. Versions and timestamps are design copy.
#[derive(Debug, Clone, PartialEq)]
pub struct DemoUpdaterState {
    /// "up_to_date" | "checking" | "downloading" | "ready" | "error"
    pub state: &'static str,
    pub version: Option<&'static str>,
    /// 0.0–1.0 while downloading.
    pub progress: Option<f32>,
    /// Bytes for the "18 of 42 MB" line (demo sizes; network states report real ones).
    pub downloaded: Option<u64>,
    pub total: Option<u64>,
    /// RFC 3339; "today at 09:12" / "yesterday at 18:40" on the board.
    pub last_checked: Option<&'static str>,
}

/// The state a `--screen` code seeds, if it is an updater screen.
pub fn state_for_screen(screen: Option<&str>) -> Option<DemoUpdaterState> {
    let checked_today = "2026-11-05T08:12:00Z";
    let checked_yesterday = "2026-11-04T17:40:00Z";
    match screen? {
        "10A-update" | "10A-update-ready" | "01A-update-dot" => Some(DemoUpdaterState {
            state: "ready",
            version: Some("0.9.1"),
            progress: None,
            downloaded: None,
            total: None,
            last_checked: Some(checked_today),
        }),
        "10A-update-uptodate" => Some(DemoUpdaterState {
            state: "up_to_date",
            version: None,
            progress: None,
            downloaded: None,
            total: None,
            last_checked: Some(checked_today),
        }),
        "10A-update-checking" => Some(DemoUpdaterState {
            state: "checking",
            version: None,
            progress: None,
            downloaded: None,
            total: None,
            last_checked: Some(checked_today),
        }),
        "10A-update-downloading" => Some(DemoUpdaterState {
            state: "downloading",
            version: Some("0.9.1"),
            progress: Some(18.0 / 42.0),
            downloaded: Some(18 * 1024 * 1024),
            total: Some(42 * 1024 * 1024),
            last_checked: Some(checked_today),
        }),
        "10A-update-error" => Some(DemoUpdaterState {
            state: "error",
            version: None,
            progress: None,
            downloaded: None,
            total: None,
            last_checked: Some(checked_yesterday),
        }),
        _ => None,
    }
}

/// Parse a seeded timestamp (kept out of the service so both stay testable).
pub fn parsed_last_checked(state: &DemoUpdaterState) -> Option<DateTime<Utc>> {
    state.last_checked.and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updater_screens_seed_states_and_others_stay_empty() {
        assert_eq!(state_for_screen(Some("10A-update-uptodate")).unwrap().state, "up_to_date");
        assert_eq!(state_for_screen(Some("10A-update-error")).unwrap().state, "error");
        assert_eq!(state_for_screen(Some("10A-update-downloading")).unwrap().progress, Some(18.0 / 42.0));
        assert!(state_for_screen(Some("10A-general")).is_none());
        assert!(state_for_screen(None).is_none());
    }

    #[test]
    fn ready_state_is_the_main_board_stage() {
        for code in ["10A-update", "10A-update-ready", "01A-update-dot"] {
            let s = state_for_screen(Some(code)).unwrap();
            assert_eq!(s.state, "ready", "{code}");
            assert_eq!(s.version, Some("0.9.1"));
        }
    }
}
