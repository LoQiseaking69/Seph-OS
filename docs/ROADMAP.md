# SephOS Roadmap

This roadmap preserves the existing Rust/Python, AI, FPGA and ZedBoard foundation while expanding SephOS into a general-purpose graphical OS with security, development, robotics and ICP capabilities. It distinguishes prototype stabilization from new platform implementation.

| Phase | Deliverable | Acceptance evidence |
|---|---|---|
| 0. Foundation stabilization | Audit and repair Cargo/PyO3/CFFI/API/build/UI mismatches; establish tests and CI | Reproducible build; unit tests for scheduler, IPC, memory and file APIs; no external DB required just to compile |
| 1. Platform contracts | Define typed service APIs, IPC, permissions, storage and device abstractions; retain host backends | API docs, compatibility tests, bounded/authenticated IPC design |
| 2. Bootable PC reference | x86-64 UEFI image using a mature Linux LTS backend; QEMU/OVMF first | Boot, install, offline recovery, networking and persistent storage demonstrated |
| 3. SephOS desktop | Production graphical shell, settings, app launcher and system dashboard; migrate current Tkinter UI concepts | Usable graphical session and service integration without privileged UI process |
| 4. Security and development | Encryption, verified updates, sandboxing, audit, toolchains, containers/VMs and debugger | Automated security tests and documented developer workflows |
| 5. Embedded/FPGA | Validate ZedBoard U-Boot path; repair Vivado/Cocotb workflow; add board profiles and ARM64 targets | Hardware boot report, reproducible FPGA project and signed board artifacts |
| 6. Robotics and AI | Device broker, ROS 2/simulation/HIL; policy-mediated AI assistant | Device compatibility tests, actuator interlocks, AI action authorization/audit tests |
| 7. ICP distribution/boot | Release canisters, signed manifests, content-addressed chunks and PC/embedded bootstrap adapters | Signature/hash/certification verification; offline, tamper, revocation and rollback tests |
| 8. Native kernel advancement | Freestanding Rust kernel components and architecture-specific boot/memory/interrupt/scheduler/driver work | Boots on explicitly supported hardware; tests for each kernel subsystem |

## First engineering milestone

Do not throw away the existing kernel prototypes or pretend they already form a bootable kernel. First make the current Rust/Python components coherent and testable. In parallel, establish an x86-64 UEFI reference image using a mature kernel so the graphical OS can become useful on ordinary PCs while the native Rust kernel advances deliberately.

Retain the ZedBoard/U-Boot path as a parallel embedded target. The initial supported hardware matrix should name actual tested devices rather than promise literally every computer.

## Release gates

A milestone is complete only when acceptance evidence is reproducible in CI or documented hardware testing. A successful UI mockup does not establish a bootable OS; an in-memory scheduler does not establish kernel process scheduling; a canister-hosted image does not establish a verified ICP boot path; and a robotics dashboard does not establish safe physical actuation.
