//! End-to-end: classify → decide → audit → launch → watch the interlock.

use crate::capability::{classify, Capability};
use crate::policy::{decide, Context, Decision, Policy};
use crate::sandbox::{self, Kind, LaunchPlan};
use crate::{audit, interlock, toolchain, EXIT_DENIED, EXIT_INTERLOCK, EXIT_UNAVAILABLE};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub struct Options {
    pub principal: String,
    pub dry_run: bool,
    pub quiet: bool,
}

/// Where audit records go when the system log is not writable by this caller.
pub fn user_audit_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("sephos/tulpa-audit.jsonl")
}

pub fn context(policy: &Policy, needs_physical: bool) -> Context {
    let state = if needs_physical {
        interlock::read(&policy.interlock)
    } else {
        interlock::State::Engaged("not checked".into())
    };
    Context {
        interlock_released: state.is_released(),
        interlock_detail: state.detail(),
        in_hw_group: policy
            .hardware
            .require_group
            .as_deref()
            .map(sandbox::in_group)
            .unwrap_or(true),
        // without the launcher only root can start system transient units
        sandbox_available: sandbox::use_systemd(
            policy,
            sandbox::systemd_available() && sandbox::is_root(),
        ),
    }
}

fn record(
    policy: &Policy,
    event: serde_json::Value,
    require_system: bool,
) -> Result<PathBuf, String> {
    match audit::append(&policy.audit_log, event.clone()) {
        Ok(_) => Ok(policy.audit_log.clone()),
        Err(e) if require_system => Err(format!("system audit log unavailable: {e}")),
        Err(_) => {
            let p = user_audit_path();
            let mut ev = event;
            ev["audit_fallback"] = json!(true);
            audit::append(&p, ev).map(|_| p)
        }
    }
}

fn stop_unit(plan: &LaunchPlan) {
    if let Some(u) = &plan.unit {
        let _ = Command::new("systemctl")
            .args(["kill", "--signal=SIGKILL", u])
            .status();
        let _ = Command::new("systemctl").args(["stop", u]).status();
    }
}

/// Run the plan; for physical sessions poll the interlock and kill the session if it engages.
pub fn execute(plan: &LaunchPlan, policy: &Policy, physical: bool) -> Result<i32, String> {
    let mut cmd = Command::new(&plan.program);
    cmd.args(&plan.args);
    if plan.kind == Kind::Direct {
        cmd.env_clear();
        cmd.envs(plan.env.iter().map(|(k, v)| (k, v)));
    }
    execute_command(cmd, plan, policy, physical, &|| false)
}

/// Spawn a prepared command and supervise it: stop it when the interlock engages (physical
/// sessions) or when `cancelled()` turns true (the launcher's caller hung up).
pub fn execute_command(
    mut cmd: Command,
    plan: &LaunchPlan,
    policy: &Policy,
    physical: bool,
    cancelled: &dyn Fn() -> bool,
) -> Result<i32, String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", plan.program.display()))?;
    loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(st.code().unwrap_or(1));
        }
        if physical {
            let s = interlock::read(&policy.interlock);
            if !s.is_released() {
                stop_unit(plan);
                let _ = child.kill();
                let _ = child.wait();
                let _ = record(
                    policy,
                    json!({"event": "interlock-stop", "unit": plan.unit, "detail": s.detail()}),
                    false,
                );
                eprintln!(
                    "sephos-tulpa: hardware session stopped: interlock {}",
                    s.detail()
                );
                return Ok(EXIT_INTERLOCK);
            }
        }
        if cancelled() {
            stop_unit(plan);
            let _ = child.kill();
            let _ = child.wait();
            return Ok(130);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn run(args: &[String], opts: &Options) -> i32 {
    // Unprivileged callers go through the root launcher when it is running: it alone may start
    // sandboxed units, and it re-checks policy with kernel-verified credentials.
    #[cfg(target_os = "linux")]
    if !opts.dry_run
        && (!sandbox::is_root() || std::env::var_os("SEPHOS_TULPA_USE_LAUNCHER").is_some())
    {
        let sock = crate::launcher::socket_path();
        if sock.exists() {
            if let Some(r) = crate::launcher::request(&sock, &opts.principal, args) {
                for m in &r.messages {
                    eprintln!("sephos-tulpa: {m}");
                }
                return r.code;
            }
        }
    }
    let (policy, policy_path) = match Policy::load() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("sephos-tulpa: {e}");
            return EXIT_DENIED; // a broken policy file never fails open
        }
    };
    let req = classify(args);
    let physical = req.caps.iter().any(|c| c.is_physical());
    let ctx = context(&policy, physical);
    let decision: Decision = decide(&policy, &opts.principal, &req, &ctx);
    let workdir = std::env::current_dir().unwrap_or_else(|_| Path::new("/").into());

    let base = json!({
        "principal": opts.principal,
        "command": req.command,
        "files": req.files,
        "needed": req.caps.iter().map(|c| c.name()).collect::<Vec<_>>(),
        "policy": policy_path.as_ref().map(|p| p.display().to_string()),
        "cwd": workdir.display().to_string(),
    });

    if !decision.allowed {
        let mut ev = base.clone();
        ev["event"] = json!("deny");
        ev["reasons"] = json!(decision.reasons);
        let _ = record(&policy, ev, false);
        for r in &decision.reasons {
            eprintln!("sephos-tulpa: denied: {r}");
        }
        return EXIT_DENIED;
    }

    let tc = match toolchain::discover() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("sephos-tulpa: {e}");
            return EXIT_UNAVAILABLE;
        }
    };
    let plan = sandbox::plan(
        &policy,
        &req,
        &tc.path,
        args,
        &opts.principal,
        &workdir,
        ctx.sandbox_available,
        sandbox::caller_ids(),
    );

    let mut ev = base;
    ev["event"] = json!("launch");
    ev["tulpa"] = json!(tc.path.display().to_string());
    ev["tulpa_version"] = json!(tc.version.to_string());
    ev["sandbox"] = json!(if plan.kind == Kind::Systemd {
        "systemd"
    } else {
        "none"
    });
    ev["properties"] = json!(plan.properties);
    if let Err(e) = record(&policy, ev, physical) {
        eprintln!("sephos-tulpa: denied: {e} (hardware sessions must be auditable)");
        return EXIT_DENIED;
    }

    if opts.dry_run {
        println!("{} {}", plan.program.display(), plan.args.join(" "));
        return 0;
    }
    if !opts.quiet && req.caps.contains(&Capability::Hardware) {
        eprintln!(
            "sephos-tulpa: hardware session (devices: {})",
            policy.hardware.devices.join(", ")
        );
    }
    match execute(&plan, &policy, physical) {
        Ok(code) => {
            if physical {
                let _ = record(
                    &policy,
                    json!({"event": "exit", "principal": opts.principal, "code": code}),
                    false,
                );
            }
            code
        }
        Err(e) => {
            eprintln!("sephos-tulpa: {e}");
            EXIT_UNAVAILABLE
        }
    }
}
