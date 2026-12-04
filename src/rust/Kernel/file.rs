//! Confined file-service reference backend.
//!
//! The original prototype read, wrote and deleted any host path it was given. The service now
//! operates inside one root directory: relative paths only, no `..`, no absolute paths, and the
//! resolved location (after following symlinks) must stay under the root. This is the policy the
//! Track A storage service and the UI's read-file action use.

use log::info;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct FileManager {
    root: PathBuf,
}

fn denied(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, msg.into())
}

impl FileManager {
    /// Confine the service to `root`, which must exist.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self {
            root: fs::canonicalize(root)?,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Map a caller-supplied relative path into the root, rejecting escapes.
    pub fn resolve(&self, rel: &str) -> io::Result<PathBuf> {
        let p = Path::new(rel);
        if rel.is_empty() || rel.contains('\0') {
            return Err(denied("empty or invalid path"));
        }
        for c in p.components() {
            match c {
                Component::Normal(_) | Component::CurDir => {}
                _ => return Err(denied(format!("path escapes the service root: {rel}"))),
            }
        }
        let joined = self.root.join(p);
        // Follow symlinks on the longest existing prefix and check it is still inside the root.
        let mut probe = joined.as_path();
        loop {
            if probe.exists() {
                let real = fs::canonicalize(probe)?;
                if !real.starts_with(&self.root) {
                    return Err(denied(format!(
                        "path resolves outside the service root: {rel}"
                    )));
                }
                break;
            }
            match probe.parent() {
                Some(parent) => probe = parent,
                None => break,
            }
        }
        Ok(joined)
    }

    pub fn read_file(&self, rel: &str) -> io::Result<String> {
        let path = self.resolve(rel)?;
        let s = fs::read_to_string(&path)?;
        info!("read {}", path.display());
        Ok(s)
    }

    pub fn write_file(&self, rel: &str, data: &str) -> io::Result<()> {
        let path = self.resolve(rel)?;
        if let Some(parent) = path.parent() {
            if !parent.exists() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "parent directory does not exist",
                ));
            }
        }
        // write to a temporary sibling, then rename: readers never see a half-written file
        let tmp = path.with_extension("sephos-tmp");
        fs::write(&tmp, data.as_bytes())?;
        fs::rename(&tmp, &path)?;
        info!("wrote {}", path.display());
        Ok(())
    }

    pub fn delete_file(&self, rel: &str) -> io::Result<()> {
        let path = self.resolve(rel)?;
        if path == self.root {
            return Err(denied("refusing to delete the service root"));
        }
        fs::remove_file(&path)?;
        info!("deleted {}", path.display());
        Ok(())
    }

    pub fn file_exists(&self, rel: &str) -> bool {
        self.resolve(rel).map(|p| p.exists()).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sephos-file-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn round_trip_inside_root() {
        let d = tmpdir("rt");
        let fm = FileManager::new(&d).unwrap();
        fm.write_file("a.txt", "hello").unwrap();
        assert!(fm.file_exists("a.txt"));
        assert_eq!(fm.read_file("./a.txt").unwrap(), "hello");
        fm.delete_file("a.txt").unwrap();
        assert!(!fm.file_exists("a.txt"));
        assert_eq!(
            fm.read_file("a.txt").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn escapes_are_denied() {
        let d = tmpdir("esc");
        let fm = FileManager::new(&d).unwrap();
        for bad in ["../x", "/etc/passwd", "a/../../x", ""] {
            assert_eq!(
                fm.resolve(bad).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied,
                "{bad}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_denied() {
        let d = tmpdir("sym");
        let outside = tmpdir("sym-out");
        fs::write(outside.join("secret"), "s").unwrap();
        std::os::unix::fs::symlink(&outside, d.join("link")).unwrap();
        let fm = FileManager::new(&d).unwrap();
        assert_eq!(
            fm.read_file("link/secret").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(
            fm.write_file("link/new", "x").unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }
}
