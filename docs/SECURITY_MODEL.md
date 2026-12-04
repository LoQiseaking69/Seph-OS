# SephOS Security Model

## Implemented controls (branch `feat/tulpa-first-class-integration`)

| Control | Where | Verified by |
|---|---|---|
| Least-privilege Tulpa execution. Simulation by default; per-principal capabilities; assistants never physical. | `crates/sephos-tulpa` (`policy.rs`, `capability.rs`) | unit + integration tests; Track A self-test |
| Privileged launcher with kernel-verified caller identity (`SO_PEERCRED`) and its own policy re-check; no polkit grant | `launcher.rs`, `sephos-tulpa-launcher.service` | integration tests; Track A self-test (`sandboxed-unit-ran-as-caller`) |
| Process, filesystem, device, network and IPC isolation for Tulpa sessions: transient unit as the caller; `PrivateNetwork`, `PrivateDevices` or `DevicePolicy=closed` + `DeviceAllow`, `ProtectSystem=strict`, `ProtectHome=read-only`, empty capability bounding set, `NoNewPrivileges`, `RestrictNamespaces`, `SocketBindDeny` | `sandbox.rs` | plan unit tests; Track A self-test (`sim-session-has-no-network`) |
| Device-node ownership: gpiochip, i2c-dev, spidev and pwm restricted to `sephos-hw` | `70-sephos-hw.rules` | image config (no hardware attached in VMs) |
| Hardware interlock that does not rest on AI or user-space checks alone: hardware e-stop, then root daemon, then broker refusal and watchdog, then kernel device policy | `sephos-interlockd`, `interlock.rs`, `runner.rs` | pytest; integration test (session stopped < 5 s); fail-safe engaged state in the booted image |
| Tamper-evident audit: SHA-256 hash chain, append-only (`chattr +a` through tmpfiles), written by root through the launcher | `audit.rs`, `tmpfiles.d/sephos.conf` | tamper/delete tests; Track A self-test (`audit-chain-intact`, `audit-append-only`) |
| Signed packages: Ed25519 over manifest bytes, per-file SHA-256, path confinement, rollback sequence | `package.rs` | tamper, untrusted-key and rollback tests |
| Confined file service (host backend and status service) | `src/rust/Kernel/file.rs`, `status_service.py` | symlink-escape tests |
| Loopback status service: token-gated mutation (0600 token, constant-time compare), `IPAddressAllow=localhost` | `status_service.py`, unit file | HTTP tests |

**Still open:** Secure Boot and measured boot, disk encryption, verified A/B updates,
AppArmor/SELinux profiles for SephOS services, a key ceremony for package and release keys,
and a desktop-session security UX. Do not claim any of these yet.

## Objectives

Protect system integrity, user data, credentials, development secrets, FPGA firmware/bitstreams, robotics hardware and the boot/update chain against malicious applications, compromised dependencies, hostile networks and unauthorized local access.

## Current foundation and required transition

The current Rust IPC prototype uses in-process channels indexed by numeric process IDs; the memory manager uses host Vec allocations; and file operations call the host filesystem directly. These are prototype service semantics, not production OS isolation or kernel-enforced permissions. Before they are exposed to applications, replace PID-as-identity assumptions with authenticated caller credentials, bounded protocols, resource ownership checks and explicit policy enforcement.

The Python CLI/UI and future AI assistant are unprivileged clients. They must not gain system authority by virtue of being Python code, a local HTTP client or an AI model.

## Target controls

- UEFI Secure Boot for supported PC firmware and a documented signed boot chain for embedded targets.
- Verified kernel, initramfs, root image and recovery artifacts.
- Full-disk encryption and separately handled recovery keys.
- SELinux/AppArmor or equivalent enforcing access control in the deployable Linux backend.
- Service hardening, minimal capabilities, syscall filtering and read-only paths where practical.
- Default-deny firewall policy and explicit network permissions.
- Sandboxed applications, disposable analysis VMs and scoped security workspaces.
- TPM-backed measurements/attestation where hardware supports it.
- Protected audit logs and exportable incident bundles.
- Signed, board-specific FPGA bitstreams and firmware update artifacts.

## Privilege boundaries

The graphical shell, Python orchestration, AI agents and ordinary applications run without ambient root privileges. Privileged operations are exposed through small Rust services with typed, versioned, authenticated IPC. Every request validates caller identity, arguments, authorization, resource ownership and rate/size limits.

A local HTTP API, if retained, must bind narrowly, authenticate callers, validate requests and avoid arbitrary filesystem paths or shell execution. The current UI's unauthenticated localhost endpoint assumptions must not become the production security boundary.

## AI policy boundary

AI can explain, recommend, diagnose and prepare operations. It cannot authorize itself. High-impact operations—system changes, credential access, network scans, firmware flashing, package installation and physical actuation—must pass explicit policy checks and user confirmation appropriate to the risk. All privileged actions are auditable.

## Supply chain and ICP

- Pin dependencies, generate SBOMs and record source commits.
- Use reproducible builds where practical.
- Sign release artifacts and publish build provenance.
- Separate build, test and release credentials.
- Keep signing private keys outside source control, images and ICP canisters.
- Verify ICP response certification, release signatures, artifact hashes, target compatibility and rollback policy independently.

## Robotics and FPGA safety

Device access is granted per device and application. Actuator access defaults to disabled until an operator enables a validated control session. FPGA/firmware updates require board identity, compatible image metadata, integrity verification and recovery strategy. OS-level controls do not by themselves confer functional-safety certification.

## Verification

Automate tests for boot tampering, update rollback, IPC authorization, sandbox boundaries, secret exposure, dependency integrity, device permissions, invalid FPGA artifacts and recovery. Do not claim Secure Boot, measured boot, isolation or hardware safety on targets until the corresponding behavior is tested and documented.
