// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(code) = app_lib::browser_helper::run_if_caller() {
        std::process::exit(code);
    }
    app_lib::run();
}
