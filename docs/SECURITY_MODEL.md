# SephOS Security Model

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
