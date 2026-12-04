//! Turn an allowed request into a launch plan.
//!
//! With systemd available the program runs as a transient unit (`systemd-run --pipe --wait`)
//! with the restrictions below; this is what makes the policy hold even if the Tulpa program is
//! hostile, because the kernel (cgroup device controller, mount and network namespaces) enforces
//! it rather than the broker. Without systemd the plan is a direct exec with a scrubbed
//! environment, and physical capabilities are refused unless policy explicitly allows it.

use crate::capability::{Capability, Request};
use crate::policy::{Policy, SandboxMode};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Environment variables passed through to the Tulpa process.
pub const ENV_ALLOW: &[&str] = &[
    "HOME",
    "LANG",
    "LC_ALL",
    "TERM",
    "USER",
    "LOGNAME",
    "PATH",
    "NO_COLOR",
    "TULPA_NO_VM",
    "TULPA_GPIO_CHIP",
    "MUJOCO_DIR",
    "TULPA_PKG_HOME",
    "TULPA_REGISTRY",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Systemd,
    Direct,
}

#[derive(Clone, Debug)]
pub struct LaunchPlan {
    pub kind: Kind,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// systemd properties applied (also recorded in the audit log).
    pub properties: Vec<String>,
    /// Transient unit name, so the interlock watchdog can stop the whole unit.
    pub unit: Option<String>,
}

pub fn systemd_available() -> bool {
    Path::new("/run/systemd/system").is_dir() && which("systemd-run").is_some()
}

pub fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join(name))
            .find(|c| c.is_file())
    })
}

/// Is the current process a member of `group` (primary or supplementary)?
pub fn in_group(group: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        let Ok(etc) = std::fs::read_to_string("/etc/group") else {
            return false;
        };
        let Some(gid) = etc.lines().find_map(|l| {
            let mut f = l.split(':');
            (f.next() == Some(group))
                .then(|| f.nth(1))
                .flatten()
                .and_then(|g| g.parse::<u32>().ok())
        }) else {
            return false;
        };
        let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
            return false;
        };
        status
            .lines()
            .filter(|l| l.starts_with("Groups:") || l.starts_with("Gid:"))
            .any(|l| {
                l.split_whitespace()
                    .skip(1)
                    .filter_map(|x| x.parse::<u32>().ok())
                    .any(|g| g == gid)
            })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = group;
        false
    }
}

pub fn is_root() -> bool {
    caller_ids().map(|(u, _)| u == 0).unwrap_or(false)
}

/// Real uid/gid of this process (Linux `/proc/self/status`), used so the transient unit runs as
/// the caller and never as root.
pub fn caller_ids() -> Option<(u32, u32)> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = |name: &str| -> Option<u32> {
        status
            .lines()
            .find(|l| l.starts_with(name))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    Some((field("Uid:")?, field("Gid:")?))
}

/// Decide whether the systemd sandbox is used for this request.
pub fn use_systemd(policy: &Policy, available: bool) -> bool {
    match policy.sandbox {
        SandboxMode::Systemd => true,
        SandboxMode::None => false,
        SandboxMode::Auto => available,
    }
}

pub fn systemd_properties(policy: &Policy, req: &Request, workdir: &Path) -> Vec<String> {
    let caps: &BTreeSet<Capability> = &req.caps;
    let mut p: Vec<String> = [
        "NoNewPrivileges=yes",
        "PrivateTmp=yes",
        "ProtectSystem=strict",
        "ProtectHome=read-only",
        "ProtectKernelTunables=yes",
        "ProtectKernelModules=yes",
        "ProtectKernelLogs=yes",
        "ProtectControlGroups=yes",
        "ProtectClock=yes",
        "ProtectHostname=yes",
        "RestrictSUIDSGID=yes",
        "RestrictRealtime=no",
        "RestrictNamespaces=yes",
        "LockPersonality=yes",
        "CapabilityBoundingSet=",
        "SystemCallArchitectures=native",
        "UMask=0077",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    if caps.contains(&Capability::Native)
        || caps.contains(&Capability::Packages)
        || caps.contains(&Capability::Keys)
    {
        p.push(format!("ReadWritePaths={}", workdir.display()));
    }
    if caps.iter().any(|c| c.is_physical()) {
        if let Some(g) = &policy.hardware.require_group {
            p.push(format!("SupplementaryGroups={g}"));
        }
        p.push("DevicePolicy=closed".into());
        for d in &policy.hardware.devices {
            p.push(format!("DeviceAllow={d} rw"));
        }
    } else {
        p.push("PrivateDevices=yes".into());
    }
    if caps.contains(&Capability::Network) || caps.contains(&Capability::Packages) {
        p.push("RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6".into());
    } else {
        p.push("PrivateNetwork=yes".into());
        p.push("RestrictAddressFamilies=AF_UNIX".into());
    }
    if !caps.contains(&Capability::NetworkListen) {
        p.push("SocketBindDeny=any".into());
    }
    p
}

pub fn scrubbed_env(principal: &str) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = ENV_ALLOW
        .iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
        .collect();
    env.push(("SEPHOS_PRINCIPAL".into(), principal.into()));
    env
}

#[allow(clippy::too_many_arguments)]
pub fn plan(
    policy: &Policy,
    req: &Request,
    tulpa: &Path,
    args: &[String],
    principal: &str,
    workdir: &Path,
    systemd: bool,
    ids: Option<(u32, u32)>,
) -> LaunchPlan {
    plan_with_env(
        policy,
        req,
        tulpa,
        args,
        principal,
        workdir,
        systemd,
        ids,
        scrubbed_env(principal),
    )
}

/// As [`plan`], with an explicit environment (the launcher passes the caller's allow-listed
/// variables rather than its own).
#[allow(clippy::too_many_arguments)]
pub fn plan_with_env(
    policy: &Policy,
    req: &Request,
    tulpa: &Path,
    args: &[String],
    principal: &str,
    workdir: &Path,
    systemd: bool,
    ids: Option<(u32, u32)>,
    env: Vec<(String, String)>,
) -> LaunchPlan {
    if !systemd {
        return LaunchPlan {
            kind: Kind::Direct,
            program: tulpa.into(),
            args: args.to_vec(),
            env,
            properties: vec![],
            unit: None,
        };
    }
    let properties = systemd_properties(policy, req, workdir);
    let unit = format!("sephos-tulpa-{}-{}", principal, std::process::id());
    let mut a: Vec<String> = vec![
        "--quiet".into(),
        "--collect".into(),
        "--wait".into(),
        "--pipe".into(),
        "--same-dir".into(),
        format!("--unit={unit}"),
    ];
    // Run as the caller. Without --uid, a system transient unit would run as root.
    let (uid, gid) = ids.unwrap_or((65534, 65534));
    a.push(format!("--uid={uid}"));
    a.push(format!("--gid={gid}"));
    if req.command == "repl" {
        a.retain(|x| x != "--pipe");
        a.push("--pty".into());
    }
    for (k, v) in &env {
        a.push(format!("--setenv={k}={v}"));
    }
    for prop in &properties {
        a.push(format!("--property={prop}"));
    }
    a.push(tulpa.display().to_string());
    a.extend(args.iter().cloned());
    LaunchPlan {
        kind: Kind::Systemd,
        program: "systemd-run".into(),
        args: a,
        env: vec![],
        properties,
        unit: Some(unit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::classify;

    fn req(a: &[&str]) -> (Request, Vec<String>) {
        let v: Vec<String> = a.iter().map(|s| s.to_string()).collect();
        (classify(&v), v)
    }

    #[test]
    fn simulation_plan_has_no_devices_or_network() {
        let p = Policy::default();
        let (r, a) = req(&["main.rav"]);
        let lp = plan(
            &p,
            &r,
            Path::new("/usr/bin/tulpa"),
            &a,
            "user",
            Path::new("/w"),
            true,
            Some((1000, 1000)),
        );
        assert_eq!(lp.kind, Kind::Systemd);
        assert!(lp.properties.contains(&"PrivateDevices=yes".into()));
        assert!(lp.properties.contains(&"PrivateNetwork=yes".into()));
        assert!(!lp.properties.iter().any(|x| x.starts_with("DeviceAllow")));
        assert!(!lp
            .properties
            .iter()
            .any(|x| x.starts_with("ReadWritePaths")));
        assert_eq!(lp.args.last().unwrap(), "main.rav");
        assert!(lp.args.contains(&"--setenv=SEPHOS_PRINCIPAL=user".into()));
        assert!(lp.args.contains(&"--uid=1000".into()) && lp.args.contains(&"--gid=1000".into()));
    }

    #[test]
    fn hardware_plan_allows_only_configured_devices() {
        let mut p = Policy::default();
        p.hardware.devices = vec!["/dev/gpiochip0".into(), "/dev/i2c-1".into()];
        let (r, a) = req(&["--hw", "main.rav"]);
        let lp = plan(
            &p,
            &r,
            Path::new("/usr/bin/tulpa"),
            &a,
            "user",
            Path::new("/w"),
            true,
            Some((1000, 1000)),
        );
        assert!(lp.properties.contains(&"DevicePolicy=closed".into()));
        assert!(lp
            .properties
            .contains(&"SupplementaryGroups=sephos-hw".into()));
        assert!(lp
            .properties
            .contains(&"DeviceAllow=/dev/gpiochip0 rw".into()));
        assert!(lp.properties.contains(&"DeviceAllow=/dev/i2c-1 rw".into()));
        assert!(!lp.properties.contains(&"PrivateDevices=yes".into()));
        assert!(lp.properties.contains(&"PrivateNetwork=yes".into()));
    }

    #[test]
    fn build_and_package_plans() {
        let p = Policy::default();
        let (r, a) = req(&["build", "--target", "linux", "m.rav"]);
        let lp = plan(
            &p,
            &r,
            Path::new("/t"),
            &a,
            "user",
            Path::new("/proj"),
            true,
            Some((1000, 1000)),
        );
        assert!(lp.properties.contains(&"ReadWritePaths=/proj".into()));
        let (r, a) = req(&["pkg", "install"]);
        let lp = plan(
            &p,
            &r,
            Path::new("/t"),
            &a,
            "user",
            Path::new("/proj"),
            true,
            Some((1000, 1000)),
        );
        assert!(!lp.properties.contains(&"PrivateNetwork=yes".into()));
    }

    #[test]
    fn direct_plan_scrubs_environment() {
        std::env::set_var("SEPHOS_TEST_SECRET", "x");
        let p = Policy::default();
        let (r, a) = req(&["main.rav"]);
        let lp = plan(
            &p,
            &r,
            Path::new("/t"),
            &a,
            "ide",
            Path::new("/w"),
            false,
            None,
        );
        assert_eq!(lp.kind, Kind::Direct);
        assert!(!lp.env.iter().any(|(k, _)| k == "SEPHOS_TEST_SECRET"));
        assert!(lp
            .env
            .iter()
            .any(|(k, v)| k == "SEPHOS_PRINCIPAL" && v == "ide"));
    }
}
