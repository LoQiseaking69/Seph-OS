# SephOS Roadmap

This roadmap supersedes the earlier ZedBoard/AI-centric outline. FPGA and ZedBoard support may remain a research target, but the primary product is a general-purpose graphical OS for conventional PCs with security, development, robotics and optional ICP-assisted deployment.

| Phase | Deliverable | Acceptance evidence |
|---|---|---|
| 0. Audit | Inventory current code, build state, licensing, dependencies and hardware targets | Audited repository map, threat model, CI baseline |
| 1. Bootable baseline | Reproducible x86_64 UEFI live/install image | Boots in QEMU/OVMF and documented reference PCs; offline recovery works |
| 2. Desktop/control plane | Graphical SephOS shell, settings, Rust system services, IPC and atomic updates | Functional desktop, privilege tests, signed update and rollback tests |
| 3. Security workspace | Encryption, policy enforcement, sandboxed analysis environments and audit tooling | Automated security tests and documented controls |
| 4. Development workspace | Toolchains, containers/VMs, Git, debugger and reproducible builds | Demonstrated developer workflows and signed build provenance |
| 5. Robotics workspace | Device broker, ROS 2, simulation and HIL runner | Tested device matrix, explicit actuator interlocks and fault handling |
| 6. ICP delivery | Canisters, signed release manifests, content-addressed artifacts and bootstrap client | Valid signature/hash verification; offline, tamper and rollback tests |
| 7. Hardware expansion | ARM64 UEFI, selected SBCs and optional FPGA targets | Published compatibility matrix and hardware test reports |

## First engineering milestone

Do not begin with a custom kernel or a blockchain-dependent root filesystem. First produce a bootable x86_64 UEFI image based on a supported Linux LTS kernel. Validate it in QEMU/OVMF, then on a small set of physical PCs. Build the custom shell and system services on top of that stable base.

## Release gates

A milestone is complete only when its acceptance evidence is reproducible in CI or documented hardware testing. Feature checklists alone do not establish bootability, security, compatibility or functional safety.
