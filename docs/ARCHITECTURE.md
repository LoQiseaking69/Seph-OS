# SephOS Integrated Platform Architecture

**Status:** Target architecture grounded in the current repository audit. Branch
`feat/tulpa-first-class-integration` implements the parts marked *(implemented)* below. The
per-component evidence is in [FOUNDATION_AUDIT.md](FOUNDATION_AUDIT.md).

## 0. Components and tracks as built

```text
                ┌──────────────────────── user space (Track A: Ubuntu 24.04 LTS base) ─────────────────────────┐
 people ──────► │ shell / Xfce (interim) · sephos CLI · Tkinter ops console · .RAV IDE · VS Code · Tulpa AI*  │
                │         │ tulpa (shim)                      │ HTTP 127.0.0.1:3000                               │
                │         ▼                                   ▼                                                   │
                │ sephos-tulpa launcherd (root) ── policy ── sephos-status (user sephos-status)                  │
                │   │  audit (append-only)    sephos-interlockd (root) ◄── e-stop GPIO / operator flag            │
                │   ▼                                                                                            │
                │ systemd transient unit (as caller): real Tulpa 3.6 toolchain, sandboxed                       │
                └────────────────────────────────────────────────────────────────────────────────────────────────┘
 Track A kernel: Linux LTS (6.8)        Track B kernel: kernel/ (freestanding Rust, early init)
 Boot: GRUB BIOS/UEFI (x86-64)          Boot: GRUB Multiboot2 (x86-64)      Embedded: U-Boot/Zynq (documented)
                                                            * optional, separate products; never physical access
```

* **Products.** .RAV IDE is the current IDE (HermiSim is its former name). Tulpa AI and
  TulpaTutor are independent and optional, and each gets its own restricted principal. SephOS
  ships none of them and runs none of them by default.
* **Tulpa** is integrated as the real upstream toolchain behind a policy broker. It is never
  forked or reimplemented ([TULPA_INTEGRATION.md](TULPA_INTEGRATION.md)) *(implemented)*.
* **Track A and Track B** share contracts and tests, not binaries. The host backends in
  `src/rust/Kernel` are the reference semantics that Track B must reproduce.

## 1. Preserve the project's identity

SephOS began as a hybrid Rust/Python, AI-oriented systems project with Rust kernel-subsystem prototypes, a Python orchestration layer, a Tkinter operations UI and a Zynq-7000/ZedBoard FPGA target. The new direction expands this foundation; it does not erase it.

The target is a general-purpose operating system that can run on ordinary PCs and selected embedded systems, with one coherent desktop/service model and specialized workspaces:

- **General desktop:** files, applications, networking, user/session management, settings, accessibility and updates.
- **Security:** verified boot, encryption, policy enforcement, sandboxing, key management, auditing and isolated testing environments.
- **Development:** native toolchains, Git, debuggers, reproducible builds, containers/VMs and hardware-development tools.
- **Robotics:** device discovery, serial/USB/CAN, ROS 2, simulation, telemetry, HIL and actuator-safety controls.
- **AI-assisted operations:** local or remote model integration for diagnostics, help, development and workflow assistance, mediated through explicit permissions and auditable APIs.
- **FPGA/embedded:** Zynq-7000/ZedBoard, U-Boot, Vivado and FPGA workflows remain first-class alongside general PCs.
- **ICP distribution:** certified release metadata and content-addressed OS artifacts, verified by a local bootstrap.

## 2. What the existing code actually provides

The repository is a prototype foundation, not a bootable OS kernel. The current Rust modules use the standard library, heap collections, channels and host file APIs. They are useful for prototyping service semantics but do not yet implement CPU context switching, page tables, interrupt handling, device drivers, a VFS, process isolation or a freestanding boot path.

| Existing component | Current function | Evolution |
|---|---|---|
| src/rust/Kernel/Kernel.rs | PyO3-facing task dispatcher for scheduling, IPC, memory and file operations | Stabilize as Rust service facade; later split host backend from freestanding interfaces |
| scheduler.rs | In-memory priority queue and process records | Validate state/queue semantics; later implement scheduler abstraction and architecture-specific context switching |
| ipc.rs | In-process channels keyed by numeric process IDs | Define typed, bounded IPC protocol; host transport first, kernel IPC later |
| memory_manager.rs | Per-ID Vec<u8> allocations in a map | Keep as test backend; define allocator interfaces before physical/virtual page allocation |
| file.rs | Host filesystem read/write/delete wrappers | Evolve into VFS/storage service API with mount roots and path permissions |
| src/python/core/SephOS.py | Typer CLI, configuration, logging and CFFI declarations | Preserve Python for high-level operator/automation layer; standardize Rust binding |
| src/python/ui/UI.py | Tkinter operations screen calling localhost HTTP endpoints | Evolve into system dashboard prototype; move privileged calls to authenticated local IPC |
| src/python/core/FPGAdev.py | Vivado TCL generation and Cocotb workflow invocation | Preserve as FPGA developer-workspace automation; repair generation and test flows |
| docs/uboot_setup.md | Zynq/ZedBoard U-Boot and SD-card boot instructions | Retain as embedded boot path and integrate with signed release/update model |
| src/rust/device/FPGA.rs | Empty placeholder | Implement only after hardware abstraction and board/device API are defined |

### Integration gaps found on `main` (all resolved on this branch; see FOUNDATION_AUDIT.md §2)

Static inspection of `main` found these issues:

- The PyO3 facade's calls/signatures do not consistently match the visible scheduler, IPC and memory-manager APIs.
- The Python CFFI layer expects native symbols for hardware initialization, shutdown and service control that are not implemented in the inspected Rust module.
- The Python UI expects HTTP routes that are not present in the inspected source.
- Cargo declares workspace members absent from the inspected tree, and build-script configuration does not cleanly align with src/build/Build.rs.
- The build script invokes nested Cargo checks and probes localhost PostgreSQL; ordinary compilation should not require an external database.
- The Rust scheduler, memory and IPC prototypes use host facilities; they are not kernel process scheduling, virtual memory or cross-process IPC.
- FPGA TCL generation has a literal project-name placeholder in the bitstream command and hardcodes a Zynq-7000 part.

These are static-review observations. No successful build or hardware test is asserted. See FOUNDATION_AUDIT.md for detail.

## 3. Two execution tracks, one OS product

### Track A — deployable general-purpose system

Build a bootable, reproducible reference image using a mature Linux LTS kernel and existing hardware drivers. This is the first route to a useful graphical OS on ordinary PCs.

SephOS owns the desktop experience, Rust service APIs, security policy integration, AI orchestration, development/robotics/FPGA workspaces, package profile and ICP distribution tooling. Existing Rust/Python prototypes are adapted into these services rather than discarded.

### Track B — native SephOS kernel research

Continue the Rust kernel direction as a real freestanding systems project. First define kernel-facing traits and hardware-independent data structures; then add target-specific boot, memory, interrupt, scheduling, IPC and driver implementations.

The existing host-side Rust modules become reference implementations and test doubles. They are not copied wholesale into a no_std kernel: std synchronization, heap collections, host filesystem APIs and PyO3 cannot simply be assumed in a freestanding environment.

The long-term product can offer a SephOS-native kernel on validated hardware while retaining a Linux-based compatibility/deployment edition where broad device support is more important. This preserves kernel ambition without making a usable PC OS dependent on writing every driver first.

## 4. Hardware and boot topology

### x86-64 PC
- UEFI firmware and GPT/EFI System Partition.
- Signed boot manager and verified kernel/base image.
- Initial validation: QEMU/OVMF, then a documented set of physical PCs.
- ACPI, PCIe, NVMe/SATA, USB, graphics, audio, networking, Wi-Fi and power management against a hardware matrix.
- Secure Boot enrollment, disk encryption, recovery and atomic update/rollback.

### ARM64 and embedded
- Preserve the existing Zynq-7000/ZedBoard/U-Boot target.
- Add ARM64 UEFI and/or U-Boot board ports according to hardware.
- Board-specific device trees, firmware, boot media and peripheral support.
- Keep FPGA bitstreams and programmable-logic designs as signed, versioned artifacts associated with compatible board profiles.
- Share service contracts and user-facing workspaces where platform capabilities allow.

### ICP-assisted boot and deployment

The local bootstrap retrieves and verifies release metadata and images. ICP is a decentralized release/artifact distribution substrate, not the machine's CPU, motherboard firmware or execution environment for a bare-metal PC.

1. UEFI or U-Boot starts a local signed bootstrap; USB recovery is always available.
2. Bootstrap retrieves a certified release manifest and content-addressed chunks from an ICP canister.
3. Bootstrap verifies ICP response certification as appropriate to the canister interface.
4. It independently verifies the SephOS release signature using a locally pinned trust root.
5. It checks architecture/board profile, version sequence, rollback policy, revocation and artifact hashes.
6. Only verified compatible images are installed or booted.
7. The bootstrap caches verified artifacts for disconnected operation.

For PCs, network retrieval can use UEFI HTTP/PXE-capable firmware or a small local bootstrap environment. For ZedBoard, U-Boot can load locally staged artifacts or use a network-capable retrieval path; do not assume a stock U-Boot build implements ICP-specific certification or HTTPS behavior. A capable local retrieval agent may stage verified artifacts for U-Boot.

## 5. Software layers

| Layer | Responsibilities | Foundation / strategy |
|---|---|---|
| Firmware/boot | UEFI, U-Boot, board initialization, signed boot artifacts | Extend docs/uboot_setup.md; add x86-64 UEFI path |
| Kernel/hardware | CPU, memory, interrupts, scheduling, drivers, VFS | Mature Linux backend first; freestanding Rust kernel track in parallel |
| Rust system core | Typed APIs, IPC contracts, device broker, update and policy services | Evolve current Rust modules behind stable interfaces |
| Python orchestration | CLI, automation, FPGA workflows, diagnostics and AI workflows | Preserve Python; privileged operations stay in Rust services |
| Graphical shell | Desktop, launcher, files, settings, system dashboard | Tkinter remains prototype; select production Wayland toolkit/shell |
| Specialized workspaces | Security, development, robotics and FPGA environments | Modular applications/services with explicit permissions |
| ICP delivery | Release registry, signed manifests, artifact chunks and bootstrap client | Dedicated canister and Rust client components |
| Tulpa runtime/toolchain | Robotics/embedded language, simulator, compiler, LSP | Upstream Tulpa 3.6 behind `sephos-tulpa` (broker, launcher, shim) *(implemented)* |

The production UI should not depend on the current Tkinter window being the final desktop. Tkinter is useful as a proof-of-concept operations console; a full desktop needs a Wayland-native shell or established desktop foundation with SephOS-owned integration.

## 6. AI system layer

Retain the original AI-driven system objective:
- Local assistant for system help, diagnostics, log interpretation and user workflows.
- Developer assistant for code navigation, build/test explanations and tool orchestration.
- Robotics assistant for telemetry interpretation, simulation setup and test-plan generation.
- FPGA assistant for project setup, synthesis/verification reports and hardware workflow automation.
- Optional local and remote model backends, with offline operation for core OS functions.

AI agents run unprivileged. Privileged actions are requested through typed system APIs, policy checks, user confirmation where appropriate and audit events. Model output is never authorization or executable shell input.

## 7. Security and update invariants

1. Privileged services are separate from the desktop and Python orchestration processes.
2. IPC is typed, authenticated, bounded and permission-checked; numeric PID labels alone are not authentication.
3. Applications receive explicit device, filesystem, network and secret permissions.
4. Production boot artifacts and releases are signed; network artifacts are hash-verified.
5. ICP certification does not replace release signatures or a locally trusted root key.
6. Updates are atomic, rollback-aware and recoverable from offline media.
7. FPGA bitstreams and firmware updates are signed, board-specific and compatibility-checked.
8. Robotics actuator access is disabled by default and subject to safety interlocks.
9. AI-generated actions are mediated by the same policy system as any other application.
10. Signing private keys are never stored in the public repository, OS image or ICP canister.

## 8. Repository evolution

Do not delete or rename the existing source tree as a first step. Stabilize it, then migrate behind explicit interfaces:

```text
Seph-OS/
├── Cargo.toml
├── src/
│   ├── rust/Kernel/              # current prototype; stabilize and split by backend
│   ├── rust/device/              # hardware abstraction and board adapters
│   ├── python/core/              # CLI, orchestration and FPGA automation
│   └── python/ui/                # current UI prototype
├── boot/
│   ├── uefi/                     # x86-64 bootstrap and image verification
│   ├── uboot/                    # embedded boot integration
│   └── manifests/                # signed release manifest schema
├── crates/
│   ├── sephos-api/               # shared typed service contracts
│   ├── sephos-host/              # host/Linux service backend
│   ├── sephos-kernel-core/       # freestanding-compatible abstractions
│   ├── sephos-ipc/               # bounded, authenticated IPC
│   ├── sephos-storage/           # VFS/storage interfaces and adapters
│   ├── sephos-device/            # device discovery and permission broker
│   ├── sephos-update/            # signed atomic update and rollback
│   └── sephos-icp/               # ICP release/artifact client
├── desktop/shell/                # production graphical shell
├── workspaces/
│   ├── security/
│   ├── development/
│   ├── robotics/
│   └── fpga/
├── canisters/release_registry/
├── docs/
└── tests/
    ├── unit/
    ├── integration/
    ├── boot/
    ├── security/
    └── hardware/
```

This is a target layout, not a request to create empty placeholder crates. Migrate one tested subsystem at a time.

## 9. Engineering sequence

1. Stabilize the foundation: fix Rust/PyO3 API mismatches, Python FFI contract, build metadata and UI service mismatch; add unit tests and reproducible CI.
2. Define interfaces: formalize process, memory, IPC, filesystem, device, logging and permission contracts. Preserve host implementations as testable backends.
3. Boot a reference PC image: x86-64 UEFI, first in QEMU/OVMF, with networking, persistent storage, recovery and a graphical session.
4. Bring the existing UI forward: convert the operations console into a system dashboard prototype; implement production shell and service IPC.
5. Integrate security and development workspaces: signed updates, encryption, sandboxing, toolchains, containers/VMs and debugging.
6. Bring forward embedded/FPGA: validate ZedBoard U-Boot path, repair FPGA automation and establish board profiles; add ARM64 targets.
7. Deliver robotics and AI services: device broker, ROS 2/simulation/HIL and policy-mediated AI assistant.
8. Deliver ICP boot/distribution: canisters, manifest signing, content-addressed chunks, bootstrap retrieval, offline cache and adversarial tests.
9. Advance native kernel: implement freestanding Rust components and architecture-specific hardware support behind validated contracts.

## 10. Definition of done

SephOS is a general-purpose bootable OS only when it can boot and recover on documented PC hardware, install and update offline, provide a stable graphical desktop and ordinary application workflow, enforce privilege and storage protections, and pass repeatable tests.

The ICP path is complete only when a bootstrap can retrieve a release, verify its certification/signature/hashes and boot or install it safely. Embedded support is complete only for board profiles with tested boot, drivers and recovery. Security, robotics and AI features require their own acceptance tests; feature names alone do not establish implementation.
