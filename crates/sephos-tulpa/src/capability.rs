//! Map a `tulpa` command line to the capabilities it needs.
//!
//! The table mirrors the Tulpa 3.6 CLI (`tulpa --help`). Anything the broker does not recognise
//! is treated as "run a program file", which is the CLI's own fallback.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    /// Run on Tulpa's in-memory simulator / analyse source. The floor every request needs.
    Simulate,
    /// Write build outputs (native objects, bundles, generated runtimes, new projects).
    Native,
    /// Real device I/O: GPIO, I2C, SPI, UART, PWM, CAN.
    Hardware,
    /// Program a microcontroller / board (implies hardware on the attached device).
    Deploy,
    /// Outbound network: Tulpa Link discovery, remote deploy, co-simulation over TLS.
    Network,
    /// Listen for inbound connections (package registry server).
    NetworkListen,
    /// Fetch or publish packages from a registry.
    Packages,
    /// Use or change long-lived identity keys (Link identity, DePIN device keys).
    Keys,
}

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::Simulate,
        Capability::Native,
        Capability::Hardware,
        Capability::Deploy,
        Capability::Network,
        Capability::NetworkListen,
        Capability::Packages,
        Capability::Keys,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Capability::Simulate => "simulate",
            Capability::Native => "native",
            Capability::Hardware => "hardware",
            Capability::Deploy => "deploy",
            Capability::Network => "network",
            Capability::NetworkListen => "network-listen",
            Capability::Packages => "packages",
            Capability::Keys => "keys",
        }
    }

    /// Capabilities that can move or energise physical hardware.
    pub fn is_physical(self) -> bool {
        matches!(self, Capability::Hardware | Capability::Deploy)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Request {
    /// Normalised subcommand (`run` for a bare program file, `repl` with no arguments).
    pub command: String,
    pub caps: BTreeSet<Capability>,
    /// Tulpa source files named on the command line (for auditing).
    pub files: Vec<String>,
}

fn is_source(a: &str) -> bool {
    a.ends_with(".rav") || a.ends_with(".tlp")
}

pub fn classify(args: &[String]) -> Request {
    let mut caps = BTreeSet::from([Capability::Simulate]);
    let has = |f: &str| args.iter().any(|a| a == f);
    let files: Vec<String> = args.iter().filter(|a| is_source(a)).cloned().collect();
    let first = args.first().map(String::as_str).unwrap_or("");
    let second = args.get(1).map(String::as_str).unwrap_or("");

    let command = match first {
        "" => "repl",
        "-h" | "--help" | "-V" | "--version" => "info",
        "check" | "ast" | "verify" | "prove" | "graph" | "bytecode" | "emit-llvm" | "targets"
        | "lsp" => first,
        "repl" | "run" | "test" => first,
        "build" | "runtime" | "new" | "bundle" => first,
        "deploy" | "link" | "depin" | "pkg" | "registry" => first,
        // flags before the file, or a bare file: `tulpa [FLAGS] file.rav`
        _ => "run",
    }
    .to_string();

    match command.as_str() {
        "repl" | "run" | "test" => {
            if has("--hw") {
                caps.insert(Capability::Hardware);
            }
        }
        "build" | "runtime" | "new" | "bundle" | "emit-llvm" => {
            caps.insert(Capability::Native);
        }
        "deploy" => {
            caps.insert(Capability::Native);
            if !has("--dry-run") {
                caps.insert(Capability::Deploy);
                caps.insert(Capability::Hardware);
            }
            if has("--host") {
                caps.insert(Capability::Network);
            }
        }
        "link" => match second {
            "graph" | "echo" => {
                caps.insert(Capability::Network);
            }
            "bridge" => {
                caps.insert(Capability::Network);
                caps.insert(Capability::Hardware);
            }
            _ => {
                caps.insert(Capability::Keys);
            }
        },
        "depin" => {
            caps.insert(Capability::Keys);
        }
        "pkg" => match second {
            "" | "init" | "list" | "tree" => {}
            _ => {
                caps.insert(Capability::Packages);
                caps.insert(Capability::Network);
            }
        },
        "registry" => {
            caps.insert(Capability::NetworkListen);
            caps.insert(Capability::Network);
        }
        _ => {}
    }
    Request {
        command,
        caps,
        files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Capability::*;

    fn c(args: &[&str]) -> Request {
        classify(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn simulation_is_the_default() {
        let r = c(&["main.rav"]);
        assert_eq!(r.command, "run");
        assert_eq!(r.caps, BTreeSet::from([Simulate]));
        assert_eq!(r.files, vec!["main.rav"]);
        assert_eq!(c(&["--trace", "x.tlp"]).caps, BTreeSet::from([Simulate]));
        assert_eq!(c(&[]).command, "repl");
    }

    #[test]
    fn hardware_flag_requires_hardware() {
        assert!(c(&["--hw", "main.rav"]).caps.contains(&Hardware));
        assert!(c(&["run", "--hw", "main.rav"]).caps.contains(&Hardware));
        assert!(c(&["test", "--hw", "t.rav"]).caps.contains(&Hardware));
    }

    #[test]
    fn analysis_commands_are_simulation_only() {
        for cmd in [
            "check", "prove", "verify", "graph", "ast", "bytecode", "lsp", "targets",
        ] {
            assert_eq!(c(&[cmd, "a.rav"]).caps, BTreeSet::from([Simulate]), "{cmd}");
        }
    }

    #[test]
    fn deploy_link_pkg_registry() {
        assert_eq!(
            c(&["deploy", "proj"]).caps,
            BTreeSet::from([Simulate, Native, Hardware, Deploy])
        );
        assert_eq!(
            c(&["deploy", "--dry-run"]).caps,
            BTreeSet::from([Simulate, Native])
        );
        assert!(c(&["deploy", "--host", "pi@robot"]).caps.contains(&Network));
        assert!(c(&["link", "bridge", "/dev/ttyUSB0"])
            .caps
            .contains(&Hardware));
        assert_eq!(
            c(&["link", "graph"]).caps,
            BTreeSet::from([Simulate, Network])
        );
        assert_eq!(
            c(&["link", "rotate"]).caps,
            BTreeSet::from([Simulate, Keys])
        );
        assert_eq!(c(&["pkg", "init"]).caps, BTreeSet::from([Simulate]));
        assert!(c(&["pkg", "install"]).caps.contains(&Packages));
        assert!(c(&["registry", "serve"]).caps.contains(&NetworkListen));
        assert!(c(&["depin", "sign"]).caps.contains(&Keys));
        assert!(c(&["build", "--target", "rp2040", "m.rav"])
            .caps
            .contains(&Native));
    }
}
