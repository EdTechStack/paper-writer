//! Windows/release webview surface: every custom scheme has its CSP origins in
//! both shipped CSPs, the Rust host registers exactly those schemes, and the
//! release build exposes no devtools.

use app_lib::schemes::SCHEMES;

const CONF: &str = include_str!("../tauri.conf.json");
const HOST: &str = include_str!("../src/lib.rs");
const APP_CARGO: &str = include_str!("../Cargo.toml");
const WORKSPACE_CARGO: &str = include_str!("../../../Cargo.toml");
const CAPABILITIES: &str = include_str!("../capabilities/default.json");

fn directives(csp: &str) -> std::collections::HashMap<String, Vec<String>> {
    csp.split(';')
        .filter_map(|part| {
            let mut words = part.split_whitespace();
            let name = words.next()?.to_string();
            Some((name, words.map(str::to_string).collect()))
        })
        .collect()
}

#[test]
fn both_csps_allow_both_url_forms_of_every_scheme() {
    let conf: serde_json::Value = serde_json::from_str(CONF).unwrap();
    for key in ["csp", "devCsp"] {
        let raw = conf["app"]["security"][key].as_str().unwrap_or_else(|| panic!("{key} present"));
        let map = directives(raw);
        let img: &[String] = map.get("img-src").unwrap_or_else(|| panic!("{key} has img-src"));
        for scheme in SCHEMES {
            let custom = format!("{scheme}:");
            let http = format!("http://{scheme}.localhost");
            assert!(img.contains(&custom), "{key} img-src misses {custom}");
            assert!(img.contains(&http), "{key} img-src misses {http}");
        }
        for directive in ["frame-src", "object-src"] {
            let list = &map[directive];
            assert!(list.contains(&"twfile:".into()), "{key} {directive} misses twfile:");
            assert!(list.contains(&"http://twfile.localhost".into()), "{key} {directive} misses twfile http");
        }
    }
}

#[test]
fn host_registers_exactly_the_declared_schemes() {
    let prefix = ".register_asynchronous_uri_scheme_protocol(\"";
    let mut registered: Vec<String> = Vec::new();
    for line in HOST.lines() {
        let Some(rest) = line.trim().strip_prefix(prefix) else { continue };
        let (name, _) = rest.split_once('"').expect("scheme name ends");
        registered.push(name.to_string());
    }
    registered.sort();
    let mut want: Vec<String> = SCHEMES.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(registered, want);
}

#[test]
fn release_build_has_no_devtools() {
    let conf: serde_json::Value = serde_json::from_str(CONF).unwrap();
    for window in conf["app"]["windows"].as_array().unwrap() {
        assert!(window.get("devtools").and_then(|v| v.as_bool()) != Some(true), "window enables devtools");
    }
    for (name, source) in [("app Cargo.toml", APP_CARGO), ("workspace Cargo.toml", WORKSPACE_CARGO)] {
        assert!(!source.contains("\"devtools\""), "{name} enables the devtools feature");
    }
    assert!(!CAPABILITIES.contains("devtools"), "capabilities expose devtools");
    for needle in ["open_devtools", "devtools"] {
        assert!(!HOST.contains(needle), "host references {needle}");
    }
}
