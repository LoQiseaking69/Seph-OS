# SephOS Security Model

## Security objectives

Protect system integrity, user data, credentials, development secrets, robotics hardware and the boot/update chain against malicious applications, compromised dependencies, hostile networks and unauthorized local access.

## Baseline controls

- UEFI Secure Boot with documented key enrollment and recovery.
- Verified kernel, initramfs and immutable/verified root image.
- Full-disk encryption using LUKS2; recovery keys handled separately from normal login credentials.
- SELinux or AppArmor enforcing policy.
- systemd service hardening, capability minimization, syscall filtering and read-only paths where practical.
- nftables firewall with conservative defaults.
- Application sandboxing and explicit permission grants.
- Signed package repositories and atomic OS updates with rollback.
- TPM-backed measurements and attestation as optional hardware-dependent controls.
- Centralized audit events with protected retention and export.

## Privilege boundaries

The graphical shell runs unprivileged. Privileged operations are exposed through small Rust system services over authenticated, versioned IPC. Services validate caller identity, arguments, resource ownership and authorization policy. No general-purpose shell endpoint should be exposed as a privileged API.

Device access is brokered per device and per application. Robotics applications do not receive blanket root access.

## Software supply chain

- Pin dependencies and generate SBOMs.
- Use reproducible build pipelines where possible.
- Sign release artifacts and publish provenance.
- Separate build, test and release credentials.
- Scan dependencies and build artifacts.
- Require review and tests before stable release.
- Never store private release-signing keys in source control, container images or ICP canisters.

## ICP-specific trust boundaries

Canister certification authenticates canister-served data under ICP's model; it does not establish that the OS image is benign. SephOS must independently verify its release signature, hashes, release sequence, architecture and revocation state. A trusted local root key is required.

## Security testing

Automate tests for boot tampering, update rollback, signature failure, IPC authorization, sandbox escape resistance, secret exposure, dependency integrity and recovery. Document limitations and supported hardware; do not claim measured boot or Secure Boot enforcement unless verified on the target platform.
