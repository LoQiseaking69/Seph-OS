# SephOS

**SephOS is being developed toward a general-purpose graphical operating system** with integrated security, software-development, and robotics environments.

The target is a bootable desktop OS that supports conventional UEFI PCs and an optional ICP-assisted network boot / image-delivery path.

> **Development status:** The repository currently contains a Rust package named `sephOS` (0.1.0). The architecture described here is the target design, not a claim that a complete bootable operating system, desktop, or ICP boot chain already exists.

## Product direction

- **General desktop:** graphical shell, files, settings, networking, applications, accessibility and updates.
- **Security:** encrypted storage, verified boot, least privilege, sandboxing, audit trails and isolated security workspaces.
- **Development:** native toolchains, containers/VMs, Git, debugging, reproducible builds and SDK integrations.
- **Robotics:** device discovery, serial/CAN/USB access, ROS 2 interoperability, simulation, telemetry and hardware-in-the-loop workflows.
- **ICP integration:** signed release manifests and content-addressed OS artifacts served through Internet Computer canisters.

## Two boot paths

1. **Traditional boot:** UEFI firmware → signed local bootloader → verified kernel/initramfs → SephOS.
2. **ICP-assisted boot:** UEFI network bootstrap or USB recovery environment → fetch release manifest/artifacts from ICP → verify release signature and hashes locally → boot or install the verified image.

ICP is an artifact-distribution and release-registry layer. It does not replace motherboard firmware or local cryptographic verification. Traditional offline boot and recovery remain supported.

## Architecture and roadmap

- [Architecture and implementation roadmap](docs/ARCHITECTURE.md)
- [Boot and ICP trust model](docs/BOOT_AND_ICP.md)
- [Security model](docs/SECURITY_MODEL.md)
- [Robotics platform](docs/ROBOTICS_PLATFORM.md)

## Initial technical strategy

Start with a Linux LTS kernel and a reproducible, image-based x86_64 UEFI distribution. Build the SephOS shell and privileged control-plane services in Rust. This reuses mature hardware drivers and security infrastructure while allowing SephOS to own its user experience and specialized subsystems.

A custom kernel is a separate long-term research track, not a prerequisite for delivering a usable OS.

## Status

The project is in architecture and foundation work. Bootability, supported hardware, ICP retrieval, desktop functionality and security properties must be demonstrated by builds and tests before they are advertised as implemented.
