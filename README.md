<p align="center">
  <img src="docs/screenshots/desktop.jpg" alt="SephOS desktop: raven wallpaper with .RAV IDE on the dock" width="100%">
</p>

# SephOS

<p align="center"><b>HermiTech Holdings · Powered by Tulpa</b><br><i>Build. Automate. Secure.</i></p>

**SephOS is an experimental Rust/Python operating-system project evolving into a general-purpose graphical OS** with first-class security, development, AI-assisted operations, robotics and FPGA/embedded capabilities.

The direction preserves the existing hybrid Rust/Python foundation and the Zynq-7000/ZedBoard work while expanding toward conventional x86-64 PCs, ARM systems and an optional ICP-backed boot and distribution path.

> **Status:** experimental. SephOS has:
>
> * a building, tested Rust/Python service foundation;
> * first-class integration of the **Tulpa 3.6** toolchain behind a policy broker;
> * a **Track A** live ISO (Ubuntu 24.04 LTS base) that boots and passes its self-test;
> * a **Track A desktop** with a branded boot splash, a graphical HermiTech login, Xfce and
>   **.RAV IDE** preinstalled;
> * a **Track B** freestanding x86-64 kernel that reaches early init in QEMU and VirtualBox.
>
> It is not yet an installable, signed, general-purpose OS. See [the audit](docs/FOUNDATION_AUDIT.md)
> for what is verified and what is not.

## Screenshots

Captured from the Track A desktop ISO running in QEMU and VirtualBox.

<table>
<tr>
<td width="50%"><img src="docs/screenshots/grub-menu.jpg" alt="GRUB boot menu"><br><sub><b>Boot menu</b>: themed GRUB with a countdown bar</sub></td>
<td width="50%"><img src="docs/screenshots/boot.gif" alt="Boot animation"><br><sub><b>Boot animation</b>: the progress bar in the banner fills as the system starts</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/login-raven.jpg" alt="Login screen, raven design"><br><sub><b>Login</b> (default theme <code>sephos</code>): real username/password fields, shutdown and restart</sub></td>
<td><img src="docs/screenshots/login-orbit.jpg" alt="Login screen, orbit design"><br><sub><b>Login</b> (alternative theme <code>sephos-orbit</code>, browser preview)</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/boot-splash.jpg" alt="Boot splash"><br><sub><b>Splash</b>: shown while the desktop loads. The desktop itself (top of this page) uses a dark Xfce theme with .RAV IDE first on the dock</sub></td>
<td><img src="docs/screenshots/ravide.jpg" alt=".RAV IDE"><br><sub><b>.RAV IDE</b>: Tulpa editor, MuJoCo simulator and console; Tulpa runs behind the SephOS broker</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/console.png" alt="Console login in VirtualBox"><br><sub><b>Console</b> (VM profile, VirtualBox): HermiTech palette and banner</sub></td>
<td><img src="docs/screenshots/trackb-kernel.png" alt="Track B kernel in VirtualBox"><br><sub><b>Track B</b>: freestanding Rust kernel reaching early init in VirtualBox</sub></td>
</tr>
</table>

A wrong password shakes the form and shows ACCESS DENIED
([screenshot](docs/screenshots/login-denied.jpg)).
[Branding](docs/BRANDING.md) explains how the concept art becomes the splash, login and wallpaper.

## Quick start

```bash
# Rust workspace (host backends + Tulpa broker); integration tests use a real Tulpa >= 3.6
cargo test --workspace
SEPHOS_TULPA_BIN=/path/to/tulpa SEPHOS_REQUIRE_TULPA=1 cargo test --workspace

# Python layer
pip install typer requests pytest && python -m pytest -q

# Run Tulpa under SephOS policy (simulation by default; --hw is denied unless granted)
cargo run -p sephos-tulpa -- run -- os/track-a/overlay/usr/share/sephos/examples/hello.rav
cargo run -p sephos-tulpa -- policy check --as ai-agent -- --hw main.rav

# Track B kernel ISO + QEMU BIOS/UEFI smoke test
tools/trackb/build-iso.sh && tools/trackb/qemu-smoke.sh build/trackb/sephos-trackb.iso

# Track A live ISO (root; debootstraps Ubuntu 24.04) + QEMU self-test
sudo TULPA_BIN_SRC=/path/to/tulpa SEPHOS_SELFTEST_DEFAULT=1 tools/tracka/build-image.sh --profile vm
tools/tracka/qemu-smoke.sh build/tracka/sephos-tracka-vm.iso

# Track A desktop ISO: art splash, graphical login (web-greeter), Xfce, .RAV IDE.
# The admin password comes from SEPHOS_ADMIN_PASSWORD, or is generated and written next to the ISO.
sudo TULPA_BIN_SRC=/path/to/tulpa SEPHOS_ADMIN_PASSWORD='choose-one' \
  tools/tracka/build-image.sh --profile vm --desktop build/tracka/sephos-tracka-desktop.iso

# VirtualBox (only touches VMs named SephOS-*): Linux/macOS or Windows
tools/vbox/sephos-vbox.sh run --track b --iso build/trackb/sephos-trackb.iso
powershell -File tools\vbox\SephOS-VBox.ps1 run -Track a -Iso sephos-tracka-vm.iso
powershell -File tools\vbox\SephOS-VBox.ps1 pin  -Track a -Iso sephos-tracka-desktop.iso   # attach + re-baseline
powershell -File tools\vbox\SephOS-VBox.ps1 boot -Track a -Iso sephos-tracka-desktop.iso -Gui
```

## Track A desktop

| Stage | What you get |
|---|---|
| Boot menu | GRUB theme in the HermiTech palette (Orbitron), with entries for the normal boot, boot self-test and verbose (no splash) |
| Splash | The `sephos-art` Plymouth theme fades in the banner, fills its progress bar, pulses the raven's eye and twinkles stars |
| Login | web-greeter 3.5.3 with two HermiTech themes, `sephos` (default) and `sephos-orbit`. The fields and buttons are working HTML controls placed where the concept design drew them. The admin user name is pre-filled; the account list stays hidden |
| Desktop | Xfce with the raven wallpaper, the Adwaita-dark theme, elementary-xfce dark icons, and Orbitron, Rajdhani and Share Tech Mono fonts |
| .RAV IDE | Installed in `/opt/ravide` and launched by `ravide`, which runs Tulpa through the SephOS broker as principal `ide`. Needs a CPU with SSE4.2 and AVX; the launcher explains if they are missing |

In VirtualBox the login switches to 1280×720 to fit the VM window; set `SEPHOS_VM_MODE` in
`/etc/sephos/display.conf` to change it. For a VM, give it at least 4 GB of RAM and the VMSVGA
graphics controller; `SephOS-VBox.ps1 pin` sets both.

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
- A Tkinter system operations UI in `src/python/ui/UI.py`.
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
- [Tulpa integration](docs/TULPA_INTEGRATION.md)
- [Branding (HermiTech theme, boot splash, login themes, wallpaper, default programs)](docs/BRANDING.md)
- [Engineering report for the Tulpa integration branch](docs/ENGINEERING_REPORT.md)
- [Existing ZedBoard U-Boot guide](docs/uboot_setup.md)

## Engineering principle

Do not discard the existing Rust/Python architecture or claim the current modules are already a production kernel. First make the existing prototypes coherent, testable and cleanly separated into hardware-independent interfaces and platform backends. In parallel, establish a reproducible bootable reference platform. Then move selected low-level components toward a genuinely freestanding kernel only where the implementation and hardware requirements justify it.

The target is a unified SephOS product with a common user experience and service/API model across PC and embedded targets, not a forced identical kernel binary on every architecture.
