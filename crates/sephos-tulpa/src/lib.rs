//! SephOS ↔ Tulpa integration broker.
//!
//! SephOS does not ship its own Tulpa runtime or compiler. It runs the real `tulpa` toolchain
//! (Tulpa ≥ 3.6, `LoQiSeaking69/Tulpa`) through this broker, which decides per invocation what
//! the program may touch:
//!
//! * [`toolchain`] finds and version-checks the installed `tulpa` binary;
//! * [`capability`] maps a `tulpa` command line to the capabilities it needs
//!   (simulation, hardware, network, deploy/flash, packages, keys, native builds);
//! * [`policy`] grants capabilities per principal (`user`, `ide`, `ai-agent`, `tutor`);
//! * [`interlock`] reads the e-stop / actuator-enable state, fail-safe;
//! * [`sandbox`] turns a decision into a launch plan (systemd transient unit with device,
//!   network and filesystem restrictions, or a plain exec when only simulation is granted);
//! * [`audit`] appends hash-chained JSON audit records;
//! * [`launcher`] is the root daemon that starts sandboxed sessions for unprivileged callers;
//! * [`package`] verifies Ed25519-signed package manifests with rollback protection.
//!
//! Hardware is never the default: a Tulpa program runs on Tulpa's in-memory simulator unless the
//! policy grants `hardware` to the principal, the caller is in the hardware group, the interlock
//! is released and a sandbox restricts device access to the granted nodes.

pub mod audit;
pub mod capability;
pub mod hex;
pub mod interlock;
#[cfg(target_os = "linux")]
pub mod launcher;
pub mod package;
pub mod policy;
pub mod runner;
pub mod sandbox;
pub mod toolchain;

/// Exit code for a denied request (BSD `EX_NOPERM`).
pub const EXIT_DENIED: i32 = 77;
/// Exit code when the toolchain is missing or unusable (`EX_UNAVAILABLE`).
pub const EXIT_UNAVAILABLE: i32 = 69;
/// Exit code when the interlock stopped a running program.
pub const EXIT_INTERLOCK: i32 = 75;
