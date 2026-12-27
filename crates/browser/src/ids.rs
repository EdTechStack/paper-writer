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
}
