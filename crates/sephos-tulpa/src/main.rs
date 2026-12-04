//! `sephos-tulpa` — run the Tulpa toolchain under SephOS policy.
//!
//! Installed a second time as `/usr/lib/sephos/shims/tulpa` (a symlink to this binary), it acts
//! as a drop-in `tulpa`: every argument is forwarded to the real toolchain after the policy
//! check, so .RAV IDE (`TULPA_BIN`), the VS Code extension and scripts work unchanged.

use sephos_tulpa::capability::classify;
use sephos_tulpa::policy::{decide, Policy};
use sephos_tulpa::runner::{self, Options};
use sephos_tulpa::{audit, interlock, package, sandbox, toolchain, EXIT_DENIED};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
sephos-tulpa — SephOS broker for the Tulpa toolchain

USAGE:
    sephos-tulpa run [--as PRINCIPAL] [--dry-run] [--] <tulpa args...>
    sephos-tulpa doctor                          toolchain, policy, sandbox and interlock report
    sephos-tulpa policy show|default             print the effective / built-in policy (JSON)
    sephos-tulpa policy check [--as P] -- <tulpa args...>   explain the decision, run nothing
    sephos-tulpa interlock status                hardware interlock state
    sephos-tulpa audit verify [LOG]              verify the audit hash chain
    sephos-tulpa ide-env                         environment for .RAV IDE / editors
    sephos-tulpa launcherd [--socket P] [--group G] [--policy FILE]
                                                 root launcher daemon for unprivileged callers
    sephos-tulpa pkg keygen <out-prefix>         developer Ed25519 key pair (<prefix>.key, <prefix>.pub)
    sephos-tulpa pkg sign <dir> --name N --version V --seq S --key K <files...>
    sephos-tulpa pkg verify <dir> [--keyring DIR]
    sephos-tulpa pkg install <dir> [--keyring DIR] [--dest DIR] [--state FILE]

PRINCIPALS: user (default), ide, ai-agent, tutor. Invoked as `tulpa`, the principal comes
from SEPHOS_PRINCIPAL. Exit 77 = denied by policy, 69 = toolchain unavailable,
75 = stopped by the hardware interlock.
";

const KEYRING: &str = "/etc/sephos/keys/packages";
const PKG_DEST: &str = "/var/lib/sephos/tulpa/packages";
const PKG_STATE: &str = "/var/lib/sephos/tulpa/package-sequences.json";

fn flag(args: &mut Vec<String>, name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == name)?;
    args.remove(i);
    if i < args.len() {
        Some(args.remove(i))
    } else {
        None
    }
}

fn switch(args: &mut Vec<String>, name: &str) -> bool {
    match args.iter().position(|a| a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

/// Split `[broker flags] [--] tulpa args`: broker flags are only recognised before `--`/the
/// first non-flag, so `tulpa run --dry-run` style arguments pass through untouched.
fn split_broker(args: &[String]) -> (Vec<String>, Vec<String>) {
    let mut ours = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--" => return (ours, args[i + 1..].to_vec()),
            "--as" if i + 1 < args.len() => {
                ours.extend([args[i].clone(), args[i + 1].clone()]);
                i += 2;
            }
            "--dry-run" | "--quiet" => {
                ours.push(args[i].clone());
                i += 1;
            }
            _ => break,
        }
    }
    (ours, args[i..].to_vec())
}

fn principal_from_env() -> String {
    std::env::var("SEPHOS_PRINCIPAL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "user".into())
}

fn doctor() -> i32 {
    let (policy, path) = match Policy::load() {
        Ok(p) => p,
        Err(e) => {
            println!("policy:      ERROR {e}");
            return 1;
        }
    };
    println!(
        "policy:      {}",
        path.map(|p| p.display().to_string())
            .unwrap_or_else(|| "built-in default".into())
    );
    match toolchain::discover() {
        Ok(t) => println!("toolchain:   {} (Tulpa {})", t.path.display(), t.version),
        Err(e) => println!("toolchain:   MISSING — {e}"),
    }
    let sd = sandbox::systemd_available();
    println!(
        "sandbox:     {:?} policy; systemd {}",
        policy.sandbox,
        if sd { "available" } else { "unavailable" }
    );
    println!(
        "interlock:   {} ({})",
        interlock::read(&policy.interlock).detail(),
        policy.interlock.state_file.display()
    );
    if let Some(g) = &policy.hardware.require_group {
        println!(
            "hw group:    {g} ({})",
            if sandbox::in_group(g) {
                "member"
            } else {
                "not a member"
            }
        );
    }
    println!(
        "hw devices:  {}",
        if policy.hardware.devices.is_empty() {
            "none".into()
        } else {
            policy.hardware.devices.join(", ")
        }
    );
    for who in ["user", "ide", "ai-agent", "tutor"] {
        let g: Vec<_> = policy.granted(who).into_iter().map(|c| c.name()).collect();
        println!("grant {who:<8} {}", g.join(", "));
    }
    println!("audit log:   {}", policy.audit_log.display());
    0
}

fn pkg(mut a: Vec<String>) -> Result<(), String> {
    let sub = if a.is_empty() {
        String::new()
    } else {
        a.remove(0)
    };
    let keyring = PathBuf::from(flag(&mut a, "--keyring").unwrap_or_else(|| KEYRING.into()));
    match sub.as_str() {
        "keygen" => {
            let prefix = a.first().ok_or("keygen needs an output prefix")?;
            let (sk, pk) = package::keygen()?;
            let key = format!("{prefix}.key");
            #[cfg(unix)]
            {
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&key)
                    .map_err(|e| format!("{key}: {e}"))?;
                f.write_all(sk.as_bytes()).map_err(|e| e.to_string())?;
            }
            #[cfg(not(unix))]
            std::fs::write(&key, &sk).map_err(|e| e.to_string())?;
            std::fs::write(format!("{prefix}.pub"), &pk).map_err(|e| e.to_string())?;
            println!("wrote {prefix}.key (keep private) and {prefix}.pub");
            Ok(())
        }
        "sign" => {
            let name = flag(&mut a, "--name").ok_or("--name required")?;
            let version = flag(&mut a, "--version").ok_or("--version required")?;
            let seq: u64 = flag(&mut a, "--seq")
                .ok_or("--seq required")?
                .parse()
                .map_err(|_| "--seq must be an integer")?;
            let key = std::fs::read_to_string(flag(&mut a, "--key").ok_or("--key required")?)
                .map_err(|e| e.to_string())?;
            if a.len() < 2 {
                return Err("sign needs <dir> and at least one file".into());
            }
            let dir = PathBuf::from(a.remove(0));
            package::sign_bundle(&dir, &name, &version, seq, &a, key.trim())?;
            println!("signed {name} {version} (sequence {seq})");
            Ok(())
        }
        "verify" | "install" => {
            let dest = PathBuf::from(flag(&mut a, "--dest").unwrap_or_else(|| PKG_DEST.into()));
            let state = PathBuf::from(flag(&mut a, "--state").unwrap_or_else(|| PKG_STATE.into()));
            let dir = PathBuf::from(a.first().ok_or("need a bundle directory")?);
            let ring = package::load_keyring(&keyring)?;
            let v = package::verify_bundle(&dir, &ring)?;
            println!(
                "verified {} {} (sequence {}) signed by '{}'",
                v.manifest.name, v.manifest.version, v.manifest.sequence, v.key_id
            );
            if sub == "install" {
                let at = package::install(&dir, &v, &dest, &state)?;
                println!("installed to {}", at.display());
            }
            Ok(())
        }
        _ => Err("usage: sephos-tulpa pkg keygen|sign|verify|install".into()),
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    let invoked_as = argv
        .first()
        .map(|a| {
            Path::new(a)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let rest: Vec<String> = argv.iter().skip(1).cloned().collect();

    // Shim mode: behave exactly like `tulpa`, under policy.
    if invoked_as == "tulpa" {
        let o = Options {
            principal: principal_from_env(),
            dry_run: false,
            quiet: true,
        };
        return ExitCode::from(runner::run(&rest, &o) as u8);
    }

    let mut a = rest;
    let cmd = if a.is_empty() {
        String::new()
    } else {
        a.remove(0)
    };
    let code: i32 = match cmd.as_str() {
        "run" => {
            let (mut ours, tulpa_args) = split_broker(&a);
            let principal = flag(&mut ours, "--as").unwrap_or_else(principal_from_env);
            let o = Options {
                principal,
                dry_run: switch(&mut ours, "--dry-run"),
                quiet: switch(&mut ours, "--quiet"),
            };
            runner::run(&tulpa_args, &o)
        }
        "doctor" => doctor(),
        "policy" => {
            let sub = if a.is_empty() {
                String::new()
            } else {
                a.remove(0)
            };
            match sub.as_str() {
                "show" => match Policy::load() {
                    Ok((p, _)) => {
                        println!("{}", serde_json::to_string_pretty(&p).unwrap());
                        0
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        1
                    }
                },
                "default" => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&Policy::default()).unwrap()
                    );
                    0
                }
                "check" => {
                    let (mut ours, tulpa_args) = split_broker(&a);
                    let principal = flag(&mut ours, "--as").unwrap_or_else(principal_from_env);
                    match Policy::load() {
                        Ok((p, _)) => {
                            let req = classify(&tulpa_args);
                            let ctx = runner::context(&p, req.caps.iter().any(|c| c.is_physical()));
                            let d = decide(&p, &principal, &req, &ctx);
                            println!("{}", serde_json::to_string_pretty(&d).unwrap());
                            if d.allowed {
                                0
                            } else {
                                EXIT_DENIED
                            }
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            EXIT_DENIED
                        }
                    }
                }
                _ => {
                    eprint!("{USAGE}");
                    2
                }
            }
        }
        "interlock" => match Policy::load() {
            Ok((p, _)) => {
                let s = interlock::read(&p.interlock);
                println!("{}", s.detail());
                if s.is_released() {
                    0
                } else {
                    1
                }
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        "audit" => {
            let path = a
                .get(1)
                .map(PathBuf::from)
                .or_else(|| Policy::load().ok().map(|(p, _)| p.audit_log));
            match path.map(|p| audit::verify(&p).map(|n| (p, n))) {
                Some(Ok((p, n))) => {
                    println!("{}: {n} records, chain intact", p.display());
                    0
                }
                Some(Err(e)) => {
                    eprintln!("audit verification FAILED: {e}");
                    1
                }
                None => 1,
            }
        }
        #[cfg(target_os = "linux")]
        "launcherd" => {
            let socket = flag(&mut a, "--socket")
                .map(PathBuf::from)
                .unwrap_or_else(sephos_tulpa::launcher::socket_path);
            let group = flag(&mut a, "--group").unwrap_or_else(|| "sephos-tulpa".into());
            let policy = flag(&mut a, "--policy").map(PathBuf::from);
            match sephos_tulpa::launcher::bind(&socket, Some(&group)) {
                Ok(l) => {
                    eprintln!("sephos-tulpa launcherd: listening on {}", socket.display());
                    sephos_tulpa::launcher::serve(l, policy)
                }
                Err(e) => {
                    eprintln!("sephos-tulpa launcherd: {}: {e}", socket.display());
                    1
                }
            }
        }
        "ide-env" => {
            let me = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let shim = Path::new("/usr/lib/sephos/shims/tulpa");
            let bin = if shim.exists() {
                shim.display().to_string()
            } else {
                me
            };
            println!("TULPA_BIN={bin}\nSEPHOS_PRINCIPAL=ide");
            0
        }
        "pkg" => match pkg(a) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("sephos-tulpa pkg: {e}");
                1
            }
        },
        "-h" | "--help" | "help" | "" => {
            print!("{USAGE}");
            if cmd.is_empty() {
                2
            } else {
                0
            }
        }
        "-V" | "--version" => {
            println!("sephos-tulpa {}", env!("CARGO_PKG_VERSION"));
            0
        }
        other => {
            eprintln!("sephos-tulpa: unknown command '{other}'\n\n{USAGE}");
            2
        }
    };
    ExitCode::from(code.clamp(0, 255) as u8)
}

#[cfg(test)]
mod tests {
    use super::split_broker;

    #[test]
    fn broker_flags_only_before_tulpa_args() {
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let (o, t) = split_broker(&v(&[
            "--as",
            "ide",
            "--dry-run",
            "--",
            "deploy",
            "--dry-run",
        ]));
        assert_eq!(o, v(&["--as", "ide", "--dry-run"]));
        assert_eq!(t, v(&["deploy", "--dry-run"]));
        let (o, t) = split_broker(&v(&["main.rav", "--dry-run"]));
        assert!(o.is_empty());
        assert_eq!(t, v(&["main.rav", "--dry-run"]));
    }
}
