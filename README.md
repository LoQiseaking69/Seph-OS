# SephOS

**SephOS is an experimental Rust/Python operating-system project evolving into a general-purpose graphical OS** with first-class security, development, AI-assisted operations, robotics and FPGA/embedded capabilities.

The direction preserves the existing hybrid Rust/Python foundation and the Zynq-7000/ZedBoard work while expanding toward conventional x86-64 PCs, ARM systems and an optional ICP-backed boot and distribution path.

> **Status:** This repository contains early kernel-subsystem prototypes, a Python control/CLI layer, a Tkinter operations UI, FPGA development automation and U-Boot/ZedBoard documentation. It is not yet a bootable general-purpose OS. The architecture and milestones distinguish existing code from planned capabilities.

## Product identity

SephOS is intended to be a systems platform, not merely a themed Linux desktop and not merely an FPGA controller.

- **General graphical computing:** desktop shell, files, applications, networking, settings, users, accessibility and system administration.
- **Security-native operation:** secure boot, encrypted storage, privilege separation, sandboxing, key management, audit and isolated security workspaces.
- **Development-native operation:** Rust/C/C++/Python toolchains, Git, debugging, containers/VMs, reproducible builds and hardware development.
- **Robotics and automation:** device discovery, serial/USB/CAN, ROS 2 interoperability, simulation, telemetry, hardware-in-the-loop and safe actuator controls.
- **AI-assisted system layer:** retain the original AI-driven ambition for local assistance, system diagnostics, workflow orchestration and developer/robotics support. AI remains a policy-constrained user-space service, not an implicit authority over privileged operations.
- **FPGA and embedded systems:** preserve Zynq-7000/ZedBoard, U-Boot, Vivado and FPGA workflows as a first-class target alongside general PCs.
- **ICP integration:** decentralized release registry and content-addressed OS image delivery, with local cryptographic verification.

## Existing foundation

The current source tree already establishes useful prototypes:

- Rust kernel-oriented modules for scheduling, IPC, memory-block management and file operations under src/rust/Kernel/.
- A PyO3-facing Rust Kernel API intended to expose those services to Python.
- Python system orchestration and CLI code in src/python/core/SephOS.py.
- A Tkinter system operations UI in src/python/ui/UI.py.
- FPGA project automation using Vivado TCL and Cocotb in src/python/core/FPGAdev.py.
- Zynq/ZedBoard U-Boot setup documentation in docs/uboot_setup.md.

These are prototypes, not yet a hardware-independent kernel or a verified bootable OS. See [Foundation audit](docs/FOUNDATION_AUDIT.md) for what exists, what is incomplete and how each component evolves.

## Boot and hardware strategy

SephOS must support both conventional local boot and optional ICP-assisted boot/image delivery.

1. **PC path:** UEFI on x86-64 → signed SephOS boot stage → selected kernel/base-system image → SephOS graphical environment.
2. **Embedded path:** retain U-Boot and the existing Zynq-7000/ZedBoard target; add ARM64 board support through board-specific boot adapters.
3. **ICP path:** local UEFI/U-Boot-capable bootstrap or USB recovery → fetch certified release metadata and image chunks from ICP → verify the SephOS release signature and artifact hashes locally → boot or install.

ICP does not replace motherboard firmware, a bootloader or local cryptographic trust. Offline local boot and recovery remain mandatory. “Any computer” is the compatibility objective; actual support is established by a published hardware/firmware test matrix, not assumed.

## Architecture and engineering documents

- [Foundation audit and code-to-roadmap mapping](docs/FOUNDATION_AUDIT.md)
- [Integrated platform architecture](docs/ARCHITECTURE.md)
- [Conventional, embedded and ICP boot design](docs/BOOT_AND_ICP.md)
- [Security model](docs/SECURITY_MODEL.md)
- [Robotics and hardware platform](docs/ROBOTICS_PLATFORM.md)
- [Phased roadmap](docs/ROADMAP.md)
- [Existing ZedBoard U-Boot guide](docs/uboot_setup.md)

## Engineering principle

Do not discard the existing Rust/Python architecture or claim the current modules are already a production kernel. First make the existing prototypes coherent, testable and cleanly separated into hardware-independent interfaces and platform backends. In parallel, establish a reproducible bootable reference platform. Then move selected low-level components toward a genuinely freestanding kernel only where the implementation and hardware requirements justify it.

The target is a unified SephOS product with a common user experience and service/API model across PC and embedded targets, not a forced identical kernel binary on every architecture.
