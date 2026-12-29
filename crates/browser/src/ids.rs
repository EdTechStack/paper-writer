//! Who may talk to the helper.

use std::path::Path;

use sha2::{Digest, Sha256};

/// Public key in the extension's manifest: it gives the same id on every computer. The private
/// half was never stored.
pub const EXTENSION_KEY: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA0gRkq2t5cOrYtCT6AhE8mQ7n2BHqBHiuiBD7sxVhIlkpM4ZhjCXOscYXVJXJjGOBLBpTpt6FZXdeYRlaGwYCjpDWy5HG6GcPXKP7GHhemp2CGZLttNslg5AV+rkFJ0CFw16+LQYwhOz/h2Y017I3N8CayMgzb8CHBivYd4PACOcEcqDj2aSvsIeU1ry09ICvadz6am5hzoqUIC+LfI1k2j6tF5UwVHh5GbFIJbIgi5dyXdi00AJVtk7otCeV1BsaGnjw6zdo9L4y7xR1u3ZF/5gjAYNnhqSVjoc8PiUkmWJuSAyuoWvQmaOUKdgRmnitbsT84QSgsb2UihQC+hWAkQIDAQAB";
/// [`EXTENSION_KEY`] as Chrome and Edge show it.
pub const EXTENSION_ID: &str = "fjhlbocfaobobhndogjbnaplkdfajkji";

fn id_of(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().take(16).flat_map(|b| [b >> 4, b & 15]).map(|n| char::from(b'a' + n)).collect()
}

/// The id Search gives an extension it loaded from `folder`: it ignores the key and uses the path.
pub fn id_from_folder(folder: &Path) -> String {
    let real = dunce::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    id_of(real.to_string_lossy().as_bytes())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchExtension {
    id: String,
    #[serde(default)]
    from_store: bool,
}

fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The ids Search gave our extension, wherever the user loaded it from (a copy in Downloads has
/// another id than our own folder). Read from Search's own list; ours is known by its key.
pub fn ids_in_search(home: &Path) -> Vec<String> {
    let support = home.join("Library/Application Support/Search");
    let mut roots = vec![support.join("Extensions")];
    if let Ok(profiles) = std::fs::read_dir(support.join("ProfileExtensions")) {
        roots.extend(profiles.flatten().map(|entry| entry.path()));
    }
    let mut ids = Vec::new();
    for root in roots {
        let Some(list) = std::fs::read(root.join("installed.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<serde_json::Value>>(&bytes).ok())
        else {
            continue;
        };
        for item in list.into_iter().filter_map(|v| serde_json::from_value::<SearchExtension>(v).ok()) {
            if item.from_store || !is_id(&item.id) || ids.contains(&item.id) {
                continue;
            }
            let key = std::fs::read(root.join(&item.id).join("manifest.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|manifest| manifest.get("key")?.as_str().map(str::to_string));
            if key.as_deref() == Some(EXTENSION_KEY) {
                ids.push(item.id);
            }
        }
    }
    ids.sort();
    ids
}

/// Every id our extension can have: the fixed one, and on the Mac the ones Search made.
pub fn accepted_ids(home: &Path, search_folder: &Path) -> Vec<String> {
    let mut ids = vec![EXTENSION_ID.to_string(), id_from_folder(search_folder)];
    for id in ids_in_search(home) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// The caller a browser names as the helper's first argument.
pub fn origin(id: &str) -> String {
    format!("chrome-extension://{id}/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_id_matches_the_one_search_made() {
        // The same rule gave the id Search 1.0.30 showed for a real folder (2026-12-26).
        let folder = Path::new("/Users/lena/Downloads/Paper Writer for Chrome");
        assert_eq!(id_of(folder.to_string_lossy().as_bytes()), "cipmemdmclkdgkcbkppgjeikdplhikik");
        assert_eq!(origin("abc"), "chrome-extension://abc/");
    }

    #[test]
    fn search_ids_are_found_by_our_key_in_every_profile() {
        let home = tempfile::tempdir().unwrap();
        let support = home.path().join("Library/Application Support/Search");
        assert!(ids_in_search(home.path()).is_empty());
        let (ours, other, store, profile) = ("a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(32));
        let add = |root: &Path, id: &str, key: &str| {
            std::fs::create_dir_all(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("manifest.json"), serde_json::json!({ "key": key }).to_string()).unwrap();
        };
        let main = support.join("Extensions");
        add(&main, &ours, EXTENSION_KEY);
        add(&main, &other, "someone else's key");
        add(&main, &store, EXTENSION_KEY);
        let list = serde_json::json!([
            { "id": ours, "fromStore": false, "source": "/Users/lena/Downloads/Paper Writer for Search" },
            { "id": other, "fromStore": false },
            { "id": store, "fromStore": true },
            { "id": "../../etc", "fromStore": false },
            { "name": "no id" },
        ]);
        std::fs::write(main.join("installed.json"), list.to_string()).unwrap();
        let second = support.join("ProfileExtensions/7D1C");
        add(&second, &profile, EXTENSION_KEY);
        std::fs::write(second.join("installed.json"), serde_json::json!([{ "id": profile }]).to_string()).unwrap();
        assert_eq!(ids_in_search(home.path()), vec![ours.clone(), profile.clone()]);

        let folder = home.path().join("Paper Writer for Search");
        assert_eq!(
            accepted_ids(home.path(), &folder),
            vec![EXTENSION_ID.to_string(), id_from_folder(&folder), ours, profile]
        );
    }
}
