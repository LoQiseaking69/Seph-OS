//! Per-principal capability policy.
//!
//! Policy lives in `/etc/sephos/tulpa-policy.json` (override with `SEPHOS_TULPA_POLICY`). With
//! no file the built-in default applies: simulation, analysis and native builds for people,
//! nothing physical for anyone. Two rules are not configurable:
//!
//! * the `ai-agent` and `tutor` principals (Tulpa AI agent mode, TulpaTutor) can never hold a
//!   physical capability (`hardware`, `deploy`) or `keys`, whatever the file says;
//! * a physical capability is granted only when the interlock is released, the caller is in the
//!   configured hardware group and the launch is sandboxed (unless the file explicitly allows
//!   unsandboxed hardware for bench setups).

use crate::capability::{Capability, Request};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const DEFAULT_PATH: &str = "/etc/sephos/tulpa-policy.json";

/// Principals that represent automated assistants; physical access is refused unconditionally.
pub const RESTRICTED_PRINCIPALS: &[&str] = &["ai-agent", "tutor"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PrincipalPolicy {
    #[serde(default)]
    pub allow: BTreeSet<Capability>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HardwarePolicy {
    /// Device nodes a hardware session may open (exact paths, e.g. /dev/gpiochip0, /dev/i2c-1).
    #[serde(default)]
    pub devices: Vec<String>,
    /// Unix group the caller must belong to for physical capabilities (None: no group check).
    #[serde(default = "default_group")]
    pub require_group: Option<String>,
    /// Allow physical capabilities without a sandbox (bench/dev machines only).
    #[serde(default)]
    pub allow_unsandboxed: bool,
}

fn default_group() -> Option<String> {
    Some("sephos-hw".into())
}

impl Default for HardwarePolicy {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            require_group: default_group(),
            allow_unsandboxed: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SandboxMode {
    /// systemd transient unit when available, otherwise direct exec (physical caps refused).
    #[default]
    Auto,
    Systemd,
    None,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InterlockPolicy {
    /// State file written by the root-owned interlock daemon: `released` or `engaged`.
    #[serde(default = "default_state_file")]
    pub state_file: PathBuf,
    /// Treat the state as engaged if the file is older than this (0 disables the check).
    #[serde(default = "default_max_age")]
    pub max_age_secs: u64,
    /// Require the state file to be owned by root and not group/world writable.
    #[serde(default = "default_true")]
    pub require_root_owned: bool,
}

fn default_state_file() -> PathBuf {
    PathBuf::from("/run/sephos/interlock/state")
}
fn default_max_age() -> u64 {
    5
}
fn default_true() -> bool {
    true
}

impl Default for InterlockPolicy {
    fn default() -> Self {
        Self {
            state_file: default_state_file(),
            max_age_secs: default_max_age(),
            require_root_owned: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub version: u32,
    pub principals: BTreeMap<String, PrincipalPolicy>,
    #[serde(default)]
    pub hardware: HardwarePolicy,
    #[serde(default)]
    pub sandbox: SandboxMode,
    #[serde(default)]
    pub interlock: InterlockPolicy,
    #[serde(default = "default_audit")]
    pub audit_log: PathBuf,
}

fn default_audit() -> PathBuf {
    PathBuf::from("/var/log/sephos/tulpa-audit.jsonl")
}

impl Default for Policy {
    fn default() -> Self {
        use Capability::*;
        let p = |c: &[Capability]| PrincipalPolicy {
            allow: c.iter().copied().collect(),
        };
        let mut principals = BTreeMap::new();
        principals.insert("user".into(), p(&[Simulate, Native]));
        principals.insert("ide".into(), p(&[Simulate, Native]));
        principals.insert("ai-agent".into(), p(&[Simulate]));
        principals.insert("tutor".into(), p(&[Simulate]));
        Self {
            version: 1,
            principals,
            hardware: HardwarePolicy::default(),
            sandbox: SandboxMode::Auto,
            interlock: InterlockPolicy::default(),
            audit_log: default_audit(),
        }
    }
}

impl Policy {
    pub fn from_json(s: &str) -> Result<Policy, String> {
        let p: Policy = serde_json::from_str(s).map_err(|e| format!("invalid policy: {e}"))?;
        if p.version != 1 {
            return Err(format!("unsupported policy version {}", p.version));
        }
        for d in &p.hardware.devices {
            if !d.starts_with("/dev/") || d.contains("..") {
                return Err(format!(
                    "hardware device {d:?} must be an absolute /dev path"
                ));
            }
        }
        Ok(p)
    }

    /// Load from `SEPHOS_TULPA_POLICY`, else the default path, else built-in defaults.
    pub fn load() -> Result<(Policy, Option<PathBuf>), String> {
        let path = std::env::var_os("SEPHOS_TULPA_POLICY")
            .map(PathBuf::from)
            .unwrap_or_else(|| DEFAULT_PATH.into());
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> Result<(Policy, Option<PathBuf>), String> {
        match std::fs::read_to_string(path) {
            Ok(s) => Ok((
                Self::from_json(&s).map_err(|e| format!("{}: {e}", path.display()))?,
                Some(path.into()),
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Policy::default(), None)),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Capabilities the policy grants a principal (before runtime conditions).
    pub fn granted(&self, principal: &str) -> BTreeSet<Capability> {
        let mut g = self
            .principals
            .get(principal)
            .map(|p| p.allow.clone())
            .unwrap_or_default();
        if RESTRICTED_PRINCIPALS.contains(&principal) {
            g.retain(|c| !c.is_physical() && *c != Capability::Keys);
        }
        g
    }
}

/// Runtime facts the decision depends on.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub interlock_released: bool,
    pub interlock_detail: String,
    pub in_hw_group: bool,
    pub sandbox_available: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Decision {
    pub allowed: bool,
    pub principal: String,
    pub needed: BTreeSet<Capability>,
    pub granted: BTreeSet<Capability>,
    pub reasons: Vec<String>,
}

pub fn decide(policy: &Policy, principal: &str, req: &Request, ctx: &Context) -> Decision {
    let granted = policy.granted(principal);
    let mut reasons = Vec::new();
    if !policy.principals.contains_key(principal) {
        reasons.push(format!("unknown principal '{principal}'"));
    }
    for c in &req.caps {
        if !granted.contains(c) {
            let why = if RESTRICTED_PRINCIPALS.contains(&principal)
                && (c.is_physical() || *c == Capability::Keys)
            {
                "is never available to automated assistants"
            } else {
                "is not granted by policy"
            };
            reasons.push(format!(
                "capability '{}' {why} for principal '{principal}'",
                c.name()
            ));
        }
    }
    if req.caps.iter().any(|c| c.is_physical()) {
        if !ctx.interlock_released {
            reasons.push(format!(
                "hardware interlock is engaged ({})",
                ctx.interlock_detail
            ));
        }
        if let Some(g) = &policy.hardware.require_group {
            if !ctx.in_hw_group {
                reasons.push(format!("caller is not in the '{g}' group"));
            }
        }
        if !ctx.sandbox_available && !policy.hardware.allow_unsandboxed {
            reasons
                .push("hardware access requires the systemd sandbox, which is unavailable".into());
        }
        if req.caps.contains(&Capability::Hardware) && policy.hardware.devices.is_empty() {
            reasons.push("no hardware devices are configured in policy".into());
        }
    }
    Decision {
        allowed: reasons.is_empty(),
        principal: principal.into(),
        needed: req.caps.clone(),
        granted,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::classify;

    fn req(a: &[&str]) -> Request {
        classify(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    fn hw_policy() -> Policy {
        let mut p = Policy::default();
        for who in ["user", "ai-agent", "tutor"] {
            p.principals.get_mut(who).unwrap().allow.extend([
                Capability::Hardware,
                Capability::Deploy,
                Capability::Keys,
            ]);
        }
        p.hardware.devices = vec!["/dev/gpiochip0".into()];
        p
    }

    fn ok_ctx() -> Context {
        Context {
            interlock_released: true,
            interlock_detail: "released".into(),
            in_hw_group: true,
            sandbox_available: true,
        }
    }

    #[test]
    fn default_policy_allows_simulation_denies_hardware() {
        let p = Policy::default();
        assert!(decide(&p, "user", &req(&["main.rav"]), &ok_ctx()).allowed);
        let d = decide(&p, "user", &req(&["--hw", "main.rav"]), &ok_ctx());
        assert!(!d.allowed);
        assert!(d
            .reasons
            .iter()
            .any(|r| r.contains("'hardware' is not granted")));
    }

    #[test]
    fn assistants_never_get_physical_access() {
        let p = hw_policy();
        for who in ["ai-agent", "tutor"] {
            let d = decide(&p, who, &req(&["--hw", "main.rav"]), &ok_ctx());
            assert!(!d.allowed, "{who}");
            assert!(d.reasons.iter().any(|r| r.contains("never available")));
            assert!(!decide(&p, who, &req(&["depin", "sign"]), &ok_ctx()).allowed);
            assert!(decide(&p, who, &req(&["check", "a.rav"]), &ok_ctx()).allowed);
        }
        assert!(decide(&p, "user", &req(&["--hw", "main.rav"]), &ok_ctx()).allowed);
    }

    #[test]
    fn hardware_needs_interlock_group_and_sandbox() {
        let p = hw_policy();
        let r = req(&["--hw", "main.rav"]);
        let mut c = ok_ctx();
        c.interlock_released = false;
        assert!(!decide(&p, "user", &r, &c).allowed);
        let mut c = ok_ctx();
        c.in_hw_group = false;
        assert!(!decide(&p, "user", &r, &c).allowed);
        let mut c = ok_ctx();
        c.sandbox_available = false;
        assert!(!decide(&p, "user", &r, &c).allowed);
        let mut p2 = p.clone();
        p2.hardware.allow_unsandboxed = true;
        assert!(decide(&p2, "user", &r, &c).allowed);
        let mut p3 = p.clone();
        p3.hardware.devices.clear();
        assert!(!decide(&p3, "user", &r, &ok_ctx()).allowed);
    }

    #[test]
    fn unknown_principal_denied() {
        assert!(
            !decide(
                &Policy::default(),
                "mallory",
                &req(&["main.rav"]),
                &ok_ctx()
            )
            .allowed
        );
    }

    #[test]
    fn json_round_trip_and_validation() {
        let p = hw_policy();
        let s = serde_json::to_string_pretty(&p).unwrap();
        assert_eq!(Policy::from_json(&s).unwrap(), p);
        let bad = s.replace("/dev/gpiochip0", "/etc/shadow");
        assert!(Policy::from_json(&bad).is_err());
        assert!(Policy::from_json(r#"{"version":1,"principals":{},"bogus":1}"#).is_err());
        assert!(Policy::from_json(r#"{"version":2,"principals":{}}"#).is_err());
    }
}
