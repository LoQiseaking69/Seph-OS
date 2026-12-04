//! Locate and version-check the real `tulpa` toolchain.
//!
//! Search order: `SEPHOS_TULPA_BIN`, `TULPA_BIN` (the variable .RAV IDE also reads), the SephOS
//! image locations, then `PATH`. Any candidate that is this broker itself (the `tulpa` shim
//! installed in front of the real binary) is skipped, so the shim can never recurse into itself.

use std::path::{Path, PathBuf};
use std::process::Command;

pub const MIN_VERSION: Version = Version(3, 6, 0);

/// Install locations used by the Track A image (packaging/track-a).
pub const IMAGE_LOCATIONS: &[&str] = &["/usr/lib/sephos/tulpa/bin/tulpa", "/opt/tulpa/bin/tulpa"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Version {
    /// Parse the output of `tulpa -V` (`tulpa 3.6.0`) or a bare `3.6.0`.
    pub fn parse_banner(s: &str) -> Option<Version> {
        let tok = s
            .split_whitespace()
            .find(|t| t.chars().next().is_some_and(|c| c.is_ascii_digit()))?;
        let core = tok.split(['-', '+']).next()?;
        let mut it = core.split('.').map(|p| p.parse::<u32>());
        let v = Version(
            it.next()?.ok()?,
            it.next().unwrap_or(Ok(0)).ok()?,
            it.next().unwrap_or(Ok(0)).ok()?,
        );
        Some(v)
    }
}

#[derive(Clone, Debug)]
pub struct Toolchain {
    pub path: PathBuf,
    pub version: Version,
}

#[derive(Debug)]
pub enum ToolchainError {
    NotFound(Vec<PathBuf>),
    Unusable { path: PathBuf, reason: String },
    TooOld { path: PathBuf, found: Version },
}

impl std::fmt::Display for ToolchainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolchainError::NotFound(tried) => {
                write!(f, "tulpa toolchain not found (tried: ")?;
                for (i, p) in tried.iter().enumerate() {
                    write!(f, "{}{}", if i > 0 { ", " } else { "" }, p.display())?;
                }
                write!(
                    f,
                    "); set SEPHOS_TULPA_BIN or install Tulpa >= {MIN_VERSION}"
                )
            }
            ToolchainError::Unusable { path, reason } => {
                write!(f, "{} is not a usable tulpa: {reason}", path.display())
            }
            ToolchainError::TooOld { path, found } => {
                write!(
                    f,
                    "{} is Tulpa {found}; SephOS requires >= {MIN_VERSION}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for ToolchainError {}

fn is_self(p: &Path) -> bool {
    let (Ok(me), Ok(them)) = (
        std::env::current_exe().and_then(std::fs::canonicalize),
        std::fs::canonicalize(p),
    ) else {
        return false;
    };
    me == them
}

/// Candidate paths in priority order (existing or not), for diagnostics.
pub fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for var in ["SEPHOS_TULPA_BIN", "TULPA_BIN"] {
        if let Some(v) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            out.push(PathBuf::from(v));
        }
    }
    out.extend(IMAGE_LOCATIONS.iter().map(PathBuf::from));
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            out.push(dir.join(if cfg!(windows) { "tulpa.exe" } else { "tulpa" }));
        }
    }
    out
}

/// Probe one binary: run `-V` and parse the version.
pub fn probe(path: &Path) -> Result<Toolchain, ToolchainError> {
    let out = Command::new(path)
        .arg("-V")
        .output()
        .map_err(|e| ToolchainError::Unusable {
            path: path.into(),
            reason: e.to_string(),
        })?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() || !text.to_ascii_lowercase().contains("tulpa") {
        return Err(ToolchainError::Unusable {
            path: path.into(),
            reason: format!("unexpected -V output {text:?}"),
        });
    }
    let version = Version::parse_banner(&text).ok_or_else(|| ToolchainError::Unusable {
        path: path.into(),
        reason: format!("no version in {text:?}"),
    })?;
    if version < MIN_VERSION {
        return Err(ToolchainError::TooOld {
            path: path.into(),
            found: version,
        });
    }
    Ok(Toolchain {
        path: path.into(),
        version,
    })
}

/// Find the first usable toolchain. An explicitly configured path that is broken is an error
/// (rather than silently falling through to another binary).
pub fn discover() -> Result<Toolchain, ToolchainError> {
    let explicit = ["SEPHOS_TULPA_BIN", "TULPA_BIN"]
        .iter()
        .filter_map(|v| std::env::var_os(v).filter(|x| !x.is_empty()))
        .map(PathBuf::from)
        .find(|p| !is_self(p));
    if let Some(p) = explicit {
        return probe(&p);
    }
    let tried = candidates();
    for c in &tried {
        if c.is_file() && !is_self(c) {
            if let Ok(t) = probe(c) {
                return Ok(t);
            }
        }
    }
    Err(ToolchainError::NotFound(tried))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_banners() {
        assert_eq!(
            Version::parse_banner("tulpa 3.6.0\n"),
            Some(Version(3, 6, 0))
        );
        assert_eq!(
            Version::parse_banner("tulpa 3.10.2-rc1"),
            Some(Version(3, 10, 2))
        );
        assert_eq!(Version::parse_banner("4"), Some(Version(4, 0, 0)));
        assert_eq!(Version::parse_banner("tulpa"), None);
        assert!(Version(3, 5, 9) < MIN_VERSION && Version(3, 6, 0) >= MIN_VERSION);
    }
}
