//! sha256 + minisign verification of downloads and of `components.json`.

use std::io::Read;
use std::path::Path;

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use crate::error::{ComponentError, Result};

/// Streaming sha256 of a file (lowercase hex).
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(path)?;
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(ComponentError::Checksum { expected: expected.trim().to_lowercase(), actual })
    }
}

fn parse(pubkey_b64: &str, sig: &str) -> Result<(PublicKey, Signature)> {
    let pk = PublicKey::from_base64(pubkey_b64.trim())
        .map_err(|e| ComponentError::Signature(format!("bad public key: {e}")))?;
    let sig = Signature::decode(sig.trim()).map_err(|e| ComponentError::Signature(format!("bad signature: {e}")))?;
    Ok((pk, sig))
}

/// Verify a minisign signature over in-memory data (the manifest).
pub fn verify_minisign_bytes(pubkey_b64: &str, data: &[u8], sig: &str) -> Result<()> {
    let (pk, sig) = parse(pubkey_b64, sig)?;
    pk.verify(data, &sig, false).map_err(|e| ComponentError::Signature(e.to_string()))
}

/// Verify a (prehashed) minisign signature over a file, streaming.
pub fn verify_minisign_file(pubkey_b64: &str, path: &Path, sig: &str) -> Result<()> {
    let (pk, sig) = parse(pubkey_b64, sig)?;
    let mut v = pk.verify_stream(&sig).map_err(|e| ComponentError::Signature(e.to_string()))?;
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        v.update(&buf[..n]);
    }
    v.finalize().map_err(|e| ComponentError::Signature(e.to_string()))
}

/// Test keypair helpers (minisign crate, dev-dependency only).
#[cfg(test)]
pub(crate) mod testkey {
    pub struct TestKey {
        pub public_b64: String,
        kp: minisign::KeyPair,
    }

    impl TestKey {
        pub fn generate() -> Self {
            let kp = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
            Self { public_b64: kp.pk.to_base64(), kp }
        }
        pub fn sign(&self, data: &[u8]) -> String {
            minisign::sign(Some(&self.kp.pk), &self.kp.sk, std::io::Cursor::new(data), Some("tw test"), None)
                .unwrap()
                .to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testkey::TestKey;
    use super::*;

    fn file_with(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("component.tar.zst");
        std::fs::write(&p, bytes).unwrap();
        (dir, p)
    }

    #[test]
    fn good_sha() {
        let (_d, p) = file_with(b"hello components");
        let sha = sha256_bytes(b"hello components");
        verify_sha256(&p, &sha).unwrap();
        verify_sha256(&p, &sha.to_uppercase()).unwrap();
    }

    #[test]
    fn bad_sha() {
        let (_d, p) = file_with(b"tampered");
        let err = verify_sha256(&p, &sha256_bytes(b"original")).unwrap_err();
        assert!(matches!(err, ComponentError::Checksum { .. }));
        assert_eq!(err.reason(), "Download corrupted (checksum mismatch)");
    }

    #[test]
    fn good_signature() {
        let key = TestKey::generate();
        let data = b"archive bytes".repeat(1000);
        let sig = key.sign(&data);
        let (_d, p) = file_with(&data);
        verify_minisign_file(&key.public_b64, &p, &sig).unwrap();
        verify_minisign_bytes(&key.public_b64, &data, &sig).unwrap();
    }

    #[test]
    fn bad_signature() {
        let key = TestKey::generate();
        let other = TestKey::generate();
        let data = b"archive bytes";
        let (_d, p) = file_with(b"archive bytez");
        // Tampered data.
        assert!(matches!(
            verify_minisign_file(&key.public_b64, &p, &key.sign(data)),
            Err(ComponentError::Signature(_))
        ));
        // Signed by a different key.
        assert!(matches!(
            verify_minisign_bytes(&key.public_b64, data, &other.sign(data)),
            Err(ComponentError::Signature(_))
        ));
        // Garbage signature.
        let err = verify_minisign_bytes(&key.public_b64, data, "not a signature").unwrap_err();
        assert_eq!(err.reason(), "Signature check failed");
    }
}
