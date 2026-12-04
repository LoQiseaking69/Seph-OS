//! Signed Tulpa package bundles for SephOS.
//!
//! A bundle is a directory holding `sephos-package.json` (the manifest), `sephos-package.sig`
//! (hex Ed25519 signature over the exact manifest bytes) and the files the manifest lists with
//! their SHA-256 digests. Installation requires a signature from a key in the local keyring
//! (`/etc/sephos/keys/packages/*.pub`, hex public keys), every digest to match, no path escapes
//! and a `sequence` strictly greater than the last installed sequence for that package
//! (rollback protection). This is local verification; it does not depend on any registry,
//! network, blockchain or ICP service being honest or reachable.

use crate::hex;
use ring::signature::{self, Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

pub const MANIFEST: &str = "sephos-package.json";
pub const SIGNATURE: &str = "sephos-package.sig";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    /// Monotonic release counter used for rollback protection.
    pub sequence: u64,
    /// Minimum Tulpa toolchain version, e.g. "3.6.0".
    pub tulpa_min: String,
    pub files: Vec<FileEntry>,
}

#[derive(Clone, Debug)]
pub struct Verified {
    pub manifest: Manifest,
    pub key_id: String,
}

fn safe_rel(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Load hex public keys from `*.pub` files in a directory; key id = file stem.
pub fn load_keyring(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut keys = BTreeMap::new();
    let rd = std::fs::read_dir(dir).map_err(|e| format!("keyring {}: {e}", dir.display()))?;
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "pub") {
            let k = hex::decode(&std::fs::read_to_string(&p).map_err(|e| e.to_string())?)?;
            if k.len() != 32 {
                return Err(format!("{}: not an Ed25519 public key", p.display()));
            }
            keys.insert(p.file_stem().unwrap().to_string_lossy().into_owned(), k);
        }
    }
    Ok(keys)
}

pub fn verify_bundle(dir: &Path, keyring: &BTreeMap<String, Vec<u8>>) -> Result<Verified, String> {
    let raw = std::fs::read(dir.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let sig = hex::decode(
        &std::fs::read_to_string(dir.join(SIGNATURE)).map_err(|e| format!("{SIGNATURE}: {e}"))?,
    )?;
    let key_id = keyring
        .iter()
        .find(|(_, k)| {
            signature::UnparsedPublicKey::new(&signature::ED25519, k)
                .verify(&raw, &sig)
                .is_ok()
        })
        .map(|(id, _)| id.clone())
        .ok_or("signature does not verify against any trusted key")?;
    let manifest: Manifest = serde_json::from_slice(&raw).map_err(|e| format!("manifest: {e}"))?;
    if !valid_name(&manifest.name) {
        return Err(format!("invalid package name {:?}", manifest.name));
    }
    if manifest.files.is_empty() {
        return Err("manifest lists no files".into());
    }
    for f in &manifest.files {
        if !safe_rel(&f.path) || f.path == MANIFEST || f.path == SIGNATURE {
            return Err(format!("unsafe path in manifest: {:?}", f.path));
        }
        let data = std::fs::read(dir.join(&f.path)).map_err(|e| format!("{}: {e}", f.path))?;
        if hex::sha256(&data) != f.sha256.to_ascii_lowercase() {
            return Err(format!("digest mismatch for {}", f.path));
        }
    }
    Ok(Verified { manifest, key_id })
}

/// Rollback state: package name → last installed sequence.
pub fn check_and_record_sequence(state: &Path, m: &Manifest) -> Result<(), String> {
    let mut seqs: BTreeMap<String, u64> = match std::fs::read_to_string(state) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", state.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => return Err(format!("{}: {e}", state.display())),
    };
    if let Some(&last) = seqs.get(&m.name) {
        if m.sequence <= last {
            return Err(format!(
                "rollback refused: {} sequence {} <= installed {last}",
                m.name, m.sequence
            ));
        }
    }
    seqs.insert(m.name.clone(), m.sequence);
    if let Some(d) = state.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = state.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&seqs).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, state).map_err(|e| e.to_string())
}

/// Copy a verified bundle into `dest/<name>/<version>/`.
pub fn install(dir: &Path, v: &Verified, dest: &Path, state: &Path) -> Result<PathBuf, String> {
    check_and_record_sequence(state, &v.manifest)?;
    let target = dest.join(&v.manifest.name).join(&v.manifest.version);
    for f in &v.manifest.files {
        let to = target.join(&f.path);
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::copy(dir.join(&f.path), &to).map_err(|e| format!("{}: {e}", f.path))?;
    }
    std::fs::copy(dir.join(MANIFEST), target.join(MANIFEST)).map_err(|e| e.to_string())?;
    std::fs::copy(dir.join(SIGNATURE), target.join(SIGNATURE)).map_err(|e| e.to_string())?;
    Ok(target)
}

// ----------------------------------------------------------------- developer key tooling

/// Generate an Ed25519 key pair: (PKCS#8 private key as hex, public key as hex).
/// Release keys belong offline or in an HSM; never commit the private half.
pub fn keygen() -> Result<(String, String), String> {
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).map_err(|_| "key generation failed")?;
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "bad key")?;
    Ok((
        hex::encode(pkcs8.as_ref()),
        hex::encode(kp.public_key().as_ref()),
    ))
}

/// Write a manifest for the given files in `dir` and sign it with a hex PKCS#8 key.
pub fn sign_bundle(
    dir: &Path,
    name: &str,
    version: &str,
    sequence: u64,
    files: &[String],
    pkcs8_hex: &str,
) -> Result<(), String> {
    let mut entries = Vec::new();
    for f in files {
        if !safe_rel(f) {
            return Err(format!("unsafe path {f:?}"));
        }
        let data = std::fs::read(dir.join(f)).map_err(|e| format!("{f}: {e}"))?;
        entries.push(FileEntry {
            path: f.clone(),
            sha256: hex::sha256(&data),
        });
    }
    let m = Manifest {
        name: name.into(),
        version: version.into(),
        sequence,
        tulpa_min: "3.6.0".into(),
        files: entries,
    };
    let raw = serde_json::to_vec_pretty(&m).unwrap();
    let kp = Ed25519KeyPair::from_pkcs8(&hex::decode(pkcs8_hex)?)
        .map_err(|_| "invalid PKCS#8 Ed25519 key")?;
    std::fs::write(dir.join(MANIFEST), &raw).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(SIGNATURE), hex::encode(kp.sign(&raw).as_ref()))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(tag: &str) -> (PathBuf, BTreeMap<String, Vec<u8>>, String) {
        let d = std::env::temp_dir().join(format!("sephos-pkg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("lib")).unwrap();
        std::fs::write(d.join("main.rav"), "print(\"hi\")\n").unwrap();
        std::fs::write(d.join("lib/util.rav"), "fn f() { 1 }\n").unwrap();
        let (sk, pk) = keygen().unwrap();
        let mut ring = BTreeMap::new();
        ring.insert("dev".to_string(), hex::decode(&pk).unwrap());
        (d, ring, sk)
    }

    #[test]
    fn sign_verify_install_and_rollback() {
        let (d, ring, sk) = setup("ok");
        let files = vec!["main.rav".to_string(), "lib/util.rav".to_string()];
        sign_bundle(&d, "demo", "1.0.0", 2, &files, &sk).unwrap();
        let v = verify_bundle(&d, &ring).unwrap();
        assert_eq!(v.key_id, "dev");
        let dest = d.join("_installed");
        let state = d.join("_state/seq.json");
        let at = install(&d, &v, &dest, &state).unwrap();
        assert!(at.join("lib/util.rav").is_file());
        // same or older sequence is a rollback
        assert!(install(&d, &v, &dest, &state)
            .unwrap_err()
            .contains("rollback"));
        sign_bundle(&d, "demo", "0.9.0", 1, &files, &sk).unwrap();
        let old = verify_bundle(&d, &ring).unwrap();
        assert!(install(&d, &old, &dest, &state).is_err());
    }

    #[test]
    fn tampering_and_untrusted_keys_fail() {
        let (d, ring, sk) = setup("bad");
        sign_bundle(&d, "demo", "1.0.0", 1, &["main.rav".into()], &sk).unwrap();
        std::fs::write(d.join("main.rav"), "print(\"evil\")\n").unwrap();
        assert!(verify_bundle(&d, &ring).unwrap_err().contains("digest"));

        let (d2, _, sk2) = setup("other");
        sign_bundle(&d2, "demo", "1.0.0", 1, &["main.rav".into()], &sk2).unwrap();
        assert!(verify_bundle(&d2, &ring)
            .unwrap_err()
            .contains("trusted key"));

        let raw = std::fs::read_to_string(d2.join(MANIFEST)).unwrap();
        std::fs::write(
            d2.join(MANIFEST),
            raw.replace("\"sequence\": 1", "\"sequence\": 9"),
        )
        .unwrap();
        let mut ring2 = BTreeMap::new();
        ring2.insert("k".into(), vec![0u8; 32]);
        assert!(verify_bundle(&d2, &ring2).is_err());
        assert!(sign_bundle(&d, "demo", "1", 1, &["../etc/passwd".into()], &sk).is_err());
    }
}
