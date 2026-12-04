# SephOS Roadmap

This roadmap preserves the existing Rust/Python, AI, FPGA and ZedBoard foundation while expanding SephOS into a general-purpose graphical OS with security, development, robotics and ICP capabilities. It distinguishes prototype stabilization from new platform implementation.

| Phase | Deliverable | Acceptance evidence | Status (branch `feat/tulpa-first-class-integration`) |
|---|---|---|---|
| 0. Foundation stabilization | Audit and repair Cargo/PyO3/CFFI/API/build/UI mismatches; establish tests and CI | Reproducible build; unit tests for scheduler, IPC, memory and file APIs; no external DB required just to compile | **Done** for the host backends, PyO3, Python layer and CI definitions. Unit tests pass. No DB needed to build. |
| 1. Platform contracts | Define typed service APIs, IPC, permissions, storage and device abstractions; retain host backends | API docs, compatibility tests, bounded/authenticated IPC design | **Partial.** Tulpa capability/policy contract and launcher IPC (SO_PEERCRED + SCM_RIGHTS) implemented. Typed service APIs for storage and devices not started. |
| 2. Bootable PC reference | x86-64 UEFI image using a mature Linux LTS backend; QEMU/OVMF first | Boot, install, offline recovery, networking and persistent storage demonstrated | **Partial.** Track A live ISO (Ubuntu 24.04 LTS, BIOS+UEFI GRUB) boots in QEMU and passes the 14-check self-test. Installer, persistent storage and recovery are still open. |
| 3. SephOS desktop | Production graphical shell, settings, app launcher and system dashboard; migrate current Tkinter UI concepts | Usable graphical session and service integration without privileged UI process | **Not started.** Xfce interim profile (`--desktop`) exists but was not built here. |
| 4. Security and development | Encryption, verified updates, sandboxing, audit, toolchains, containers/VMs and debugger | Automated security tests and documented developer workflows | **Partial.** Tulpa sandboxing, launcher, signed packages, hash-chained append-only audit. Disk encryption, Secure Boot and verified updates are open. |
| 5. Embedded/FPGA | Validate ZedBoard U-Boot path; repair Vivado/Cocotb workflow; add board profiles and ARM64 targets | Hardware boot report, reproducible FPGA project and signed board artifacts | **Partial.** FPGA TCL generation repaired and tested. No hardware or Vivado run. ZedBoard unvalidated. |
| 6. Robotics and AI | Device broker, ROS 2/simulation/HIL; policy-mediated AI assistant | Device compatibility tests, actuator interlocks, AI action authorization/audit tests | **Partial.** Tulpa 3.6 integrated. Interlock daemon and broker watchdog done. Tulpa AI and TulpaTutor restricted principals done. Hardware e-stop validation is open. |
| 7. ICP distribution/boot | Release canisters, signed manifests, content-addressed chunks and PC/embedded bootstrap adapters | Signature/hash/certification verification; offline, tamper, revocation and rollback tests | **Not started** (documented only). |
| 8. Native kernel advancement | Freestanding Rust kernel components and architecture-specific boot/memory/interrupt/scheduler/driver work | Boots on explicitly supported hardware; tests for each kernel subsystem | **Started.** Track B Multiboot2 long-mode kernel reaches early init in QEMU (BIOS/UEFI) and VirtualBox. Interrupts, paging allocator, scheduler and drivers are next. |

## First engineering milestone

Do not throw away the existing kernel prototypes or pretend they already form a bootable kernel. First make the current Rust/Python components coherent and testable. In parallel, establish an x86-64 UEFI reference image using a mature kernel so the graphical OS can become useful on ordinary PCs while the native Rust kernel advances deliberately.

Retain the ZedBoard/U-Boot path as a parallel embedded target. The initial supported hardware matrix should name actual tested devices rather than promise literally every computer.

## Release gates

A milestone is complete only when acceptance evidence is reproducible in CI or documented hardware testing. A successful UI mockup does not establish a bootable OS; an in-memory scheduler does not establish kernel process scheduling; a canister-hosted image does not establish a verified ICP boot path; and a robotics dashboard does not establish safe physical actuation.


## Next milestones (from this branch)

1. **Track A installer and persistence.** An installer onto a GPT/EFI disk, a persistent home
   partition and a recovery entry. QEMU/OVMF and VirtualBox runs gate each release.
2. **Hardware bench validation.** On one named SBC or PC with a GPIO e-stop wired to an
   actuator power relay: verify `sephos-interlockd`, `DeviceAllow` and the broker watchdog, and
   time the stop latency.
3. **Track B.** IDT and exception handlers, then a page-frame allocator that replaces the bump
   allocator, then a timer interrupt, then a cooperative scheduler matching
   `src/rust/Kernel/scheduler.rs` semantics. The host backend tests become the kernel's
   conformance tests.
4. **Signed images.** A release manifest and a signature over the Track A ISO and the Track B
   kernel, with an offline key. Secure Boot enrollment experiments on OVMF.
5. **.RAV IDE packaging** for Track A: an optional desktop package that sets `TULPA_BIN` and
   `SEPHOS_PRINCIPAL=ide` through its desktop entry.
