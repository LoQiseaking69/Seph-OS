//! End-to-end tests against the real Tulpa toolchain.
//!
//! Set SEPHOS_TULPA_BIN to a Tulpa >= 3.6 binary (CI builds it from LoQiSeaking69/Tulpa).
//! Without it these tests print a notice and pass vacuously, so `cargo test` still works on a
//! machine without Tulpa; CI sets SEPHOS_REQUIRE_TULPA=1 to make a missing toolchain a failure.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn tulpa() -> Option<PathBuf> {
    match std::env::var_os("SEPHOS_TULPA_BIN") {
        Some(p) => Some(PathBuf::from(p)),
        None => {
            assert!(
                std::env::var_os("SEPHOS_REQUIRE_TULPA").is_none(),
                "SEPHOS_TULPA_BIN is required"
            );
            eprintln!("SEPHOS_TULPA_BIN not set; skipping Tulpa integration test");
            None
        }
    }
}

struct Env {
    dir: PathBuf,
    policy: PathBuf,
    audit: PathBuf,
    state: PathBuf,
}

fn env(tag: &str, policy: serde_json::Value) -> Env {
    let dir = std::env::temp_dir().join(format!("sephos-it-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audit = dir.join("audit.jsonl");
    let state = dir.join("interlock");
    let mut p = policy;
    p["audit_log"] = serde_json::json!(audit);
    p["interlock"] =
        serde_json::json!({"state_file": state, "max_age_secs": 0, "require_root_owned": false});
    let policy = dir.join("policy.json");
    std::fs::write(&policy, serde_json::to_string_pretty(&p).unwrap()).unwrap();
    std::fs::write(dir.join("hello.rav"), "print(\"Hello from SephOS\")\n").unwrap();
    std::fs::write(
        dir.join("long.rav"),
        "print(\"start\")\nsleep(20)\nprint(\"finished\")\n",
    )
    .unwrap();
    Env {
        dir,
        policy,
        audit,
        state,
    }
}

fn base_policy(user: &[&str], agent: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "version": 1,
        "principals": {"user": {"allow": user}, "ide": {"allow": ["simulate"]}, "ai-agent": {"allow": agent}},
        "sandbox": "none",
        "hardware": {"devices": ["/dev/null"], "require_group": null, "allow_unsandboxed": true}
    })
}

fn broker(e: &Env, tulpa: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sephos-tulpa"))
        .args(args)
        .current_dir(&e.dir)
        .env("SEPHOS_TULPA_POLICY", &e.policy)
        .env("SEPHOS_TULPA_BIN", tulpa)
        .output()
        .unwrap()
}

fn audit_events(e: &Env) -> Vec<String> {
    std::fs::read_to_string(&e.audit)
        .unwrap_or_default()
        .lines()
        .map(|l| {
            serde_json::from_str::<serde_json::Value>(l).unwrap()["event"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect()
}

#[test]
fn simulated_run_goes_through_the_real_toolchain() {
    let Some(t) = tulpa() else { return };
    let e = env("sim", base_policy(&["simulate"], &["simulate"]));
    let out = broker(&e, &t, &["run", "--", "hello.rav"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "Hello from SephOS"
    );
    assert_eq!(audit_events(&e), vec!["launch"]);
    let v = broker(&e, &t, &["audit", "verify", e.audit.to_str().unwrap()]);
    assert!(v.status.success());
}

#[test]
fn hardware_is_denied_by_default_and_for_assistants() {
    let Some(t) = tulpa() else { return };
    let e = env(
        "deny",
        base_policy(&["simulate"], &["simulate", "hardware"]),
    );
    std::fs::write(&e.state, "released").unwrap();
    let out = broker(&e, &t, &["run", "--", "--hw", "hello.rav"]);
    assert_eq!(out.status.code(), Some(77));
    assert!(String::from_utf8_lossy(&out.stderr).contains("'hardware' is not granted"));
    let out = broker(
        &e,
        &t,
        &["run", "--as", "ai-agent", "--", "--hw", "hello.rav"],
    );
    assert_eq!(out.status.code(), Some(77));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("never available to automated assistants")
    );
    // the assistant can still check and simulate
    assert!(broker(
        &e,
        &t,
        &["run", "--as", "ai-agent", "--", "check", "hello.rav"]
    )
    .status
    .success());
    assert_eq!(audit_events(&e), vec!["deny", "deny", "launch"]);
}

#[test]
fn hardware_requires_released_interlock() {
    let Some(t) = tulpa() else { return };
    let e = env("lock", base_policy(&["simulate", "hardware"], &[]));
    // no state file at all: engaged (fail-safe)
    let out = broker(&e, &t, &["run", "--", "--hw", "hello.rav"]);
    assert_eq!(out.status.code(), Some(77));
    assert!(String::from_utf8_lossy(&out.stderr).contains("interlock is engaged"));
    std::fs::write(&e.state, "released").unwrap();
    let out = broker(&e, &t, &["run", "--", "--hw", "hello.rav"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(audit_events(&e), vec!["deny", "launch", "exit"]);
}

#[test]
fn engaging_the_interlock_stops_a_running_hardware_session() {
    let Some(t) = tulpa() else { return };
    let e = env("estop", base_policy(&["simulate", "hardware"], &[]));
    std::fs::write(&e.state, "released").unwrap();
    let state = e.state.clone();
    let flip = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        std::fs::write(state, "engaged").unwrap();
    });
    let t0 = Instant::now();
    let out = broker(&e, &t, &["run", "--", "--hw", "long.rav"]);
    flip.join().unwrap();
    assert_eq!(
        out.status.code(),
        Some(75),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        t0.elapsed() < Duration::from_secs(5),
        "session must stop promptly, took {:?}",
        t0.elapsed()
    );
    assert!(!String::from_utf8_lossy(&out.stdout).contains("finished"));
    assert!(audit_events(&e).contains(&"interlock-stop".to_string()));
}

#[cfg(unix)]
#[test]
fn shim_is_a_drop_in_tulpa() {
    let Some(t) = tulpa() else { return };
    let e = env("shim", base_policy(&["simulate"], &[]));
    let shim = e.dir.join("tulpa");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_sephos-tulpa"), &shim).unwrap();
    let run = |args: &[&str]| {
        Command::new(&shim)
            .args(args)
            .current_dir(&e.dir)
            .env("SEPHOS_TULPA_POLICY", &e.policy)
            .env("TULPA_BIN", &shim) // what .RAV IDE would see: must not recurse
            .env("SEPHOS_TULPA_BIN", &t)
            .env("SEPHOS_PRINCIPAL", "ide")
            .output()
            .unwrap()
    };
    let v = run(&["-V"]);
    assert!(
        String::from_utf8_lossy(&v.stdout).starts_with("tulpa 3."),
        "{:?}",
        v
    );
    let c = run(&["check", "hello.rav"]);
    assert!(c.status.success(), "{}", String::from_utf8_lossy(&c.stderr));
    assert_eq!(run(&["--hw", "hello.rav"]).status.code(), Some(77));
}

#[test]
fn missing_toolchain_is_reported_not_guessed() {
    let e = env("missing", base_policy(&["simulate"], &[]));
    let out = Command::new(env!("CARGO_BIN_EXE_sephos-tulpa"))
        .args(["run", "--", "hello.rav"])
        .current_dir(&e.dir)
        .env("SEPHOS_TULPA_POLICY", &e.policy)
        .env("SEPHOS_TULPA_BIN", e.dir.join("no-such-tulpa"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(69));
}
