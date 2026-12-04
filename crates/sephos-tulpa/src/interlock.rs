//! Hardware interlock (e-stop / actuator-enable) state, read fail-safe.
//!
//! This is the *software* layer of a defence in depth. The authoritative emergency stop on a
//! SephOS robotics station is a hardware circuit that removes actuator power independently of
//! any software (docs/ROBOTICS_PLATFORM.md). The root-owned `sephos-interlockd` service mirrors
//! that circuit's state (and an operator's enable key) into a state file; the broker refuses
//! physical capabilities unless that file says `released`, is fresh and is root-owned, and kills
//! a running hardware session the moment it stops saying so. Every failure mode reads as engaged.

use crate::policy::InterlockPolicy;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Released,
    Engaged(String),
}

impl State {
    pub fn is_released(&self) -> bool {
        matches!(self, State::Released)
    }

    pub fn detail(&self) -> String {
        match self {
            State::Released => "released".into(),
            State::Engaged(why) => why.clone(),
        }
    }
}

pub fn read(p: &InterlockPolicy) -> State {
    read_at(p, SystemTime::now())
}

pub fn read_at(p: &InterlockPolicy, now: SystemTime) -> State {
    let path = &p.state_file;
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => return State::Engaged(format!("no interlock state at {} ({e})", path.display())),
    };
    #[cfg(unix)]
    if p.require_root_owned {
        use std::os::unix::fs::MetadataExt;
        if meta.uid() != 0 {
            return State::Engaged(format!("{} is not owned by root", path.display()));
        }
        if meta.mode() & 0o022 != 0 {
            return State::Engaged(format!("{} is group/world writable", path.display()));
        }
    }
    if p.max_age_secs > 0 {
        let age = meta
            .modified()
            .ok()
            .and_then(|m| now.duration_since(m).ok())
            .unwrap_or(Duration::MAX);
        if age > Duration::from_secs(p.max_age_secs) {
            return State::Engaged(format!(
                "interlock heartbeat is stale ({}s old)",
                age.as_secs()
            ));
        }
    }
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim() == "released" => State::Released,
        Ok(s) => State::Engaged(format!("interlock reports '{}'", s.trim())),
        Err(e) => State::Engaged(format!("cannot read interlock state ({e})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pol(tag: &str, content: Option<&str>) -> InterlockPolicy {
        let f: PathBuf =
            std::env::temp_dir().join(format!("sephos-interlock-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_file(&f);
        if let Some(c) = content {
            std::fs::write(&f, c).unwrap();
        }
        InterlockPolicy {
            state_file: f,
            max_age_secs: 5,
            require_root_owned: false,
        }
    }

    #[test]
    fn missing_file_is_engaged() {
        assert!(!read(&pol("missing", None)).is_released());
    }

    #[test]
    fn released_only_when_exact_and_fresh() {
        assert!(read(&pol("rel", Some("released\n"))).is_released());
        assert!(!read(&pol("eng", Some("engaged"))).is_released());
        assert!(!read(&pol("junk", Some("RELEASED please"))).is_released());
        let p = pol("stale", Some("released"));
        let later = SystemTime::now() + Duration::from_secs(60);
        assert!(matches!(read_at(&p, later), State::Engaged(ref s) if s.contains("stale")));
    }

    #[cfg(unix)]
    #[test]
    fn writable_state_file_is_engaged() {
        use std::os::unix::fs::PermissionsExt;
        let mut p = pol("perm", Some("released"));
        p.require_root_owned = true;
        std::fs::set_permissions(&p.state_file, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert!(!read(&p).is_released());
    }
}
