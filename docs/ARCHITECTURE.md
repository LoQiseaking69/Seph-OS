# SephOS Platform Architecture

**Status:** Target architecture / implementation plan  
**Project:** SephOS — a general-purpose graphical operating system with security, software-development, and robotics workspaces.

## 1. Product definition

SephOS is intended to become a bootable, general-purpose desktop operating system rather than remain only a Rust interaction layer. It should support ordinary personal-computing tasks while providing first-class, integrated environments for:

- **Security:** hardened system configuration, isolation, encryption, key management, auditability, incident-response tooling, and controlled security-testing environments.
- **Development:** native toolchains, reproducible builds, containers/VMs, IDE integrations, Git workflows, SDKs, and local AI-assisted development.
- **Robotics:** device discovery, serial/CAN/USB access, ROS 2 interoperability, simulation, telemetry, hardware-in-the-loop workflows, and native Tulpa tooling where available.

The initial practical implementation should be a **Linux-based operating-system distribution with a custom SephOS desktop and system services**, not a new kernel. This delivers broad hardware support, mature drivers, existing security primitives, and a realistic path to bootable images. A custom kernel can be evaluated later as a separate research track.

## 2. Boot and deployment model

SephOS must have two independent boot/deployment paths that converge on the same verified OS image and userspace.

### A. Conventional local boot

- x86_64 UEFI boot as the first supported PC target.
- GPT partitioning and an EFI System Partition.
- Signed EFI bootloader and signed kernel/initramfs.
- Secure Boot support where platform firmware permits enrollment of the SephOS signing key.
- A/B or otherwise atomic system updates with rollback.
- Recovery environment and USB installer/live image.
- ARM64 UEFI/SBC support as a subsequent hardware target.
- Hardware discovery and driver selection at install/first boot; no claim of universal hardware compatibility without a tested device matrix.

### B. ICP-assisted network boot and image delivery

“Boot from ICP” should mean that the Internet Computer (ICP) network hosts authenticated release metadata and OS image artifacts, and a small local boot environment retrieves and verifies them. ICP is not itself a PC firmware, CPU, block device, or replacement for UEFI.

Proposed flow:

1. Firmware starts a locally installed UEFI network-capable loader or a USB bootstrap image.
2. The bootstrap obtains network configuration and locates the configured SephOS release canister.
3. It fetches a release manifest and artifact chunks from the canister's certified HTTP interface.
4. The bootstrap verifies the manifest's release signature against a public key pinned locally or enrolled by the administrator.
5. It verifies each downloaded artifact/chunk against cryptographic hashes in the manifest.
6. It boots the verified kernel/initramfs or installs the verified image to local storage.
7. The system records the release identity and verification result.

**Critical trust rule:** ICP certification proves properties of canister-served data; it does not replace SephOS release signing. A compromised release key, compromised build pipeline, or maliciously approved release remains a supply-chain risk. Keep signing keys offline or in a controlled HSM, publish reproducible build attestations, and support key rotation/revocation.

**Availability rule:** local boot must work without ICP, DNS, or internet access. Cache verified releases locally and provide signed USB recovery media. Never make a live blockchain query a prerequisite for every normal boot.

**Security rule:** never execute an image merely because a canister returned it. Verify signatures, hashes, version policy, rollback policy, and hardware compatibility before installation or boot.

### C. Release manifest

A release manifest should include at minimum:

- product and channel (stable, testing, recovery)
- semantic version and monotonically increasing release sequence
- supported architecture and minimum hardware requirements
- kernel, initramfs, root filesystem and installer artifact names
- SHA-256 or stronger artifact digests
- signing-key identifier and detached signature
- build provenance / source commit / reproducible-build attestation references
- minimum permitted version and rollback policy
- release notes and revocation status

Use content-addressed artifacts and chunked downloads so interrupted network delivery can resume safely.

## 3. System architecture

Recommended initial stack:

| Layer | Initial implementation |
|---|---|
| Firmware interface | UEFI |
| Bootloader | systemd-boot or GRUB, signed for Secure Boot |
| Kernel | Supported Linux LTS kernel |
| Initramfs | Dracut or mkinitcpio, with measured and verified boot integration |
| Base system | Immutable or image-based Linux root with atomic updates |
| Service manager | systemd |
| Desktop | Wayland compositor and a custom SephOS shell; KDE Plasma is a practical starting desktop |
| System control plane | Rust services with narrow, authenticated IPC |
| Package/build layer | Reproducible package recipes, signed repositories, Flatpak/OCI for applications |
| ICP integration | Rust release client plus canister interface and certified artifact delivery |
| Installer | UEFI-aware installer with disk encryption and recovery provisioning |

The desktop should be modular: shell, settings, notifications, app launcher, workspace manager, and hardware dashboard. Avoid coupling privileged system services to the graphical shell.

## 4. Specialized workspaces

### Security workspace

- Full-disk encryption (LUKS2) and secure key handling.
- Secure Boot and measured-boot status reporting.
- Least-privilege service model, mandatory access control (SELinux or AppArmor), and firewall defaults.
- Sandboxed analysis environments and disposable virtual machines.
- Vulnerability and configuration assessment tools with explicit authorization boundaries.
- Tamper-evident local audit logs and exportable incident bundles.
- Secret storage backed by OS keyring and hardware security modules/TPM where available.

Security tools must be isolated from the host by default. Offensive testing functions should require explicit scope and authorization; they must not silently scan external systems.

### Development workspace

- Rust, C/C++, Python, JavaScript/TypeScript and common build systems.
- Git and SSH agent integration with protected key storage.
- OCI containers and virtual machines with resource limits.
- Reproducible build environment and signed software provenance.
- SDK manager, terminal, debugger, profiling, serial console and device log viewer.
- APIs for system services, IPC and desktop extensions.

### Robotics workspace

- USB, serial, Bluetooth, Ethernet, CAN and supported GPIO device discovery.
- Permission broker for device access; no blanket root access for robotics applications.
- ROS 2 support through distro packages and tested middleware configurations.
- Visualization, telemetry, bag recording/playback and diagnostics.
- Simulation integration (e.g. Gazebo) as optional installable components.
- Hardware-in-the-loop test runner with explicit device and actuator safety interlocks.
- Tulpa language/runtime integration as an optional first-party SDK, not a hard dependency of the OS.

Robotics safety: default to simulation or disconnected-actuator mode. Physical actuation requires an explicit operator enable, device identity checks, emergency-stop handling, and application-level limits.

## 5. Security and update invariants

1. No unsigned kernel, initramfs, base image, or privileged system extension is accepted in the production channel.
2. User applications do not receive ambient root privileges.
3. Updates are atomic, verified before activation, and recoverable by rollback.
4. ICP availability is not a security boundary or an availability dependency for local boot.
5. Secrets and release-signing private keys are never embedded in the OS image or public canisters.
6. All network-delivered artifacts are authenticated and hash-verified before use.
7. System services expose narrow, versioned IPC interfaces and validate every request.
8. Security and robotics audit events include timestamps, component identity, and relevant release/device identifiers.

## 6. Repository evolution

The current repository contains a Rust package named `sephOS` (version 0.1.0) whose manifest describes an AI-driven interaction layer and declares workspace members for kernel, IPC, memory management, scheduler, and interaction. The manifest alone does not establish that these components are implemented or that the project is currently a bootable OS.

Recommended target layout (introduce incrementally; do not create empty pretend-kernel components):

```text
Seph-OS/
├── docs/
│   ├── ARCHITECTURE.md
│   ├── BOOT_AND_ICP.md
│   ├── SECURITY_MODEL.md
│   ├── ROBOTICS_PLATFORM.md
│   └── ROADMAP.md
├── distro/
│   ├── image/                 # image build definitions
│   ├── installer/             # installer and recovery media
│   └── packages/              # SephOS packages and desktop shell
├── boot/
│   ├── uefi/                  # signed bootstrap / network image client
│   └── manifests/             # manifest schema and examples
├── canisters/
│   └── release_registry/      # ICP release metadata and artifact service
├── crates/
│   ├── sephos-core/           # unprivileged shared types and APIs
│   ├── sephos-ipc/            # authenticated IPC client/server
│   ├── sephos-update/         # verified atomic update orchestration
│   ├── sephos-icp/            # ICP release and artifact client
│   ├── sephos-security/       # security status and policy interfaces
│   └── sephos-robotics/       # device discovery and robotics adapters
├── desktop/
│   └── shell/                 # graphical shell and workspace UX
├── tests/
│   ├── boot/
│   ├── update/
│   └── hardware/
└── Cargo.toml
```

Preserve existing code and migrate one subsystem at a time. Do not rename or delete existing crates until their contents and dependencies have been audited.

## 7. Phased implementation roadmap

### Phase 0 — repository and hardware audit
- Inventory all tracked files, crate boundaries, build scripts, licenses, and current CI.
- Establish the actual implemented status of the declared kernel/IPC/memory/scheduler components.
- Define supported hardware: initially x86_64 UEFI virtual machines and a small set of physical reference PCs.
- Produce threat model, boot flow, update model, and acceptance tests.

### Phase 1 — bootable baseline
- Build a reproducible x86_64 live/install image.
- Boot in QEMU/OVMF and on reference UEFI hardware.
- Add disk encryption, signed boot chain, networking, persistent storage, desktop session, and recovery mode.
- Publish checksums and signed release metadata.

### Phase 2 — graphical OS and system services
- Build the SephOS shell and system settings.
- Implement authenticated Rust system services and privilege boundaries.
- Add atomic updates, rollback, diagnostics, and app installation.
- Add security workspace baseline.

### Phase 3 — developer and robotics environments
- Ship curated development toolchains and container/VM support.
- Add hardware discovery and permission brokering.
- Integrate ROS 2, simulation and hardware-in-the-loop test workflows.
- Add Tulpa SDK/runtime integration where compatible.

### Phase 4 — ICP release infrastructure
- Implement release-registry and artifact canisters.
- Publish signed manifests and content-addressed image chunks.
- Implement UEFI/USB bootstrap retrieval, signature verification, resumable downloads and local cache.
- Test hostile network, unavailable canister, corrupted chunks, stale manifests, revoked keys and rollback attempts.

### Phase 5 — broader hardware support
- Expand the hardware compatibility matrix.
- Add ARM64 UEFI and selected SBC targets.
- Validate Secure Boot enrollment, suspend/resume, graphics, Wi-Fi, Bluetooth, audio, storage and robotics peripherals.

## 8. Definition of done

SephOS should not be called a general-purpose bootable OS until it can:

- boot from a signed USB installer and local UEFI disk on documented hardware;
- install and recover without an ICP connection;
- optionally retrieve a release through ICP and verify it before boot/install;
- provide a stable graphical desktop and ordinary application workflow;
- enforce disk encryption, privilege separation and signed updates;
- run documented developer workflows;
- discover and safely broker supported robotics devices;
- pass automated VM boot, update, rollback, recovery and security tests.

## 9. Immediate engineering decision

Build the first release as a **Linux-based, image-oriented x86_64 UEFI distribution** with a custom SephOS graphical shell and Rust control-plane services. Treat ICP as a certified, content-addressed release and network-boot distribution layer—not as a replacement for firmware, a CPU, or the local boot chain. This is the shortest credible path to the requested product while preserving a later path toward deeper kernel ownership.
