//! Counters for the typing-stall probe (`--screen typing-perf-*`) and the
//! performance scripts (`--perf-script <name>`).
//!
//! The probe measures the UI side (long tasks, frame gaps, keystroke → paint,
//! IPC durations in JS). Counters here add the backend side: which events were
//! emitted how often during the run, so an event storm is visible without
//! reading the log. Off unless a perf screen is active; counting is one
//! relaxed load + a mutex hit per event.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

static ENABLED: AtomicBool = AtomicBool::new(false);
static EVENTS: LazyLock<Mutex<BTreeMap<String, u64>>> = LazyLock::new(Mutex::default);

/// Start/stop counting (set once at boot from the CLI screen).
pub fn enable(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn event(name: &str) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let mut m = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
    *m.entry(name.to_string()).or_default() += 1;
}

/// Clear the counters (a perf script samples one phase at a time).
pub fn reset() {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// JSON object of `event name → count` since the process started.
pub fn events_json() -> String {
    let m = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
    serde_json::to_string(&*m).unwrap_or_else(|_| "{}".into())
}
