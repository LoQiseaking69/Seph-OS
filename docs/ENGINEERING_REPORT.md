# Engineering Report: First-Class Tulpa Integration

| | |
|---|---|
| **Branch** | `feat/tulpa-first-class-integration` on `loQiseaking69/Seph-OS`, based on `main` `e7fd61a`. Not merged. |
| **Date** | 2026-12-03/04 |
| **Inputs** | Tulpa `3453f27` (3.6.0); .RAV IDE `2a38fae` (2.5.0, read-only); tulpa-depin-infra `76e3712` (read-only) |
| **Build host** | Ubuntu 24.04 container, Rust 1.97.0, Python 3.13, QEMU 8.2.2 (TCG, no KVM), GRUB 2.12 |
| **VirtualBox host** | the owner's Windows PC, VirtualBox 7.2.6r172322 |

## 1. Summary

| Result | Evidence |
|---|---|
| Tulpa 3.6.0 builds and its suite passes: 21 test binaries, 214 tests | `cargo build --release && cargo test --release` in the Tulpa checkout |
| SephOS Rust workspace (it could not load at all before): 14 + 24 + 1 unit tests and 8 integration tests against the real Tulpa binary | `cargo test --workspace` with `SEPHOS_TULPA_BIN` set; `clippy -D warnings` clean; `fmt --check` clean |
| PyO3 extension builds and imports | `cargo rustc -p sephos-core --features python-extension --crate-type cdylib`, then a Python smoke test |
| Python layer: 23 pytest cases | `python -m pytest -q`; ruff (E, F, W, B) clean |
| **Track B** kernel boots to `SEPHOS-TRACKB-BOOT-OK` in QEMU (SeaBIOS and OVMF) and **VirtualBox (BIOS and EFI)** | `docs/evidence/qemu/trackb-*`, `docs/evidence/virtualbox/trackb-*` |
| **Track A** live ISO boots and passes all 14 self-test checks in QEMU and **VirtualBox (BIOS)** | `docs/evidence/qemu/tracka-run2-serial.log`, `docs/evidence/virtualbox/tracka-bios-*` |
| Live testing found four defects; all are fixed in this branch | §5 |

## 2. Audit findings

See [FOUNDATION_AUDIT.md](FOUNDATION_AUDIT.md) for the per-subsystem classification before and
after this branch, and [TULPA_INTEGRATION.md §1](TULPA_INTEGRATION.md) for the Tulpa audit.

The main findings on `main`:

* **No Rust code had ever been buildable.** The manifest was not valid TOML, and the PyO3 facade
  had a syntax error and called APIs that don't exist.
* **The Python CLI couldn't be imported.** It dlopen()ed symbols that don't exist and used an
  undefined `kernel` global.
* The UI called endpoints that nothing served, and the file API accepted arbitrary host paths.
* There were no tests, CI or boot images, and Tulpa integration existed only as a sentence in
  the docs.

Tulpa itself is substantially real. The language core, VM, units, contracts/prove, state
machines, Link, packages and the simulator all passed their tests. Some areas could not be
checked here:

| Area | Status |
|---|---|
| Native/firmware codegen, MuJoCo | unverified here (need clang board SDKs or MuJoCo) |
| Real-hardware I/O | unverified (no hardware attached) |
| ONNX import | not found in source |
| Tulpa AI and TulpaTutor | no code in the Tulpa repo |

## 3. Architectural decisions

1. **One toolchain, no forks.** SephOS runs upstream `tulpa` and pins it in CI (`TULPA_REF`).
   The broker is the only SephOS code between callers and Tulpa.
2. **Capabilities derived from the CLI.** Every `tulpa` invocation is classified (simulate,
   native, hardware, deploy, network, network-listen, packages, keys). Simulation is the
   default and the floor.
3. **Principals for products.** `user`, `ide`, `ai-agent` and `tutor`. The two assistants can
   never hold physical or key capabilities, whatever the policy file says. Tulpa AI and
   TulpaTutor are optional and are not shipped.
4. **The privileged launcher replaces polkit.** The first Track A boot test (§5, D1) showed that
   polkit can't scope transient units by name. The root launcher identifies callers by
   `SO_PEERCRED`, resolves their groups itself, re-decides policy and runs the session as the
   caller under systemd, wiring in the caller's stdio through `SCM_RIGHTS`.
5. **Defence in depth for actuation**, in this order: hardware e-stop, then the root interlock
   mirror, then broker refusal plus a 50 ms watchdog, then the kernel cgroup device policy, then
   Tulpa's in-language safety envelopes. Every unknown state reads as engaged.
6. **Local trust only.** Signed packages, the audit chain and rollback protection need no
   network, chain or ICP. ICP and Solana stay out of the boot and trust path.
7. **Tracks kept separate.**
   * Track A is an Ubuntu 24.04 LTS (kernel 6.8) live ISO.
   * Track B is a freestanding Multiboot2 kernel.
   * Embedded U-Boot/Zynq and FPGA bitstream flows are documented separately and were not built.
8. **Existing code repaired in place.** The `src/rust/Kernel/*.rs` files keep their paths and
   are compiled through `crates/sephos-core`. Nothing was deleted except the polkit rule this
   branch had added itself. `src/build/Build.rs` is kept but is not wired into Cargo.

## 4. Exact commands

```bash
# audit inputs
git clone --depth 1 https://github.com/loQiseaking69/Seph-OS && git -C Seph-OS checkout -b feat/tulpa-first-class-integration
git clone --depth 1 https://github.com/LoQiSeaking69/Tulpa tulpa
cd tulpa && cargo build --release && cargo test --release && ./target/release/tulpa examples/hello_world/main.rav

# SephOS
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
SEPHOS_TULPA_BIN=$PWD/../tulpa/target/release/tulpa SEPHOS_REQUIRE_TULPA=1 cargo test --workspace
cargo rustc -p sephos-core --release --features python-extension --lib --crate-type cdylib
python -m pytest -q && ruff check --select E,F,W,B --ignore E501 src/python tests/python

# Track B
tools/trackb/build-iso.sh                                         # → build/trackb/sephos-trackb.iso
tools/trackb/qemu-smoke.sh build/trackb/sephos-trackb.iso build/trackb/logs

# Track A (root)
SEPHOS_SELFTEST_DEFAULT=1 TULPA_BIN_SRC=$PWD/../tulpa/target/release/tulpa \
  tools/tracka/build-image.sh --profile vm build/tracka/sephos-tracka-vm-selftest.iso
tools/tracka/qemu-smoke.sh build/tracka/sephos-tracka-vm-selftest.iso build/tracka/logs 2400

# VirtualBox, on the Windows host (from the folder holding the ISOs and the harness)
powershell -ExecutionPolicy Bypass -File SephOS-VBox.ps1 inspect
powershell -ExecutionPolicy Bypass -File SephOS-VBox.ps1 run -Track b -Iso sephos-trackb.iso -Firmware bios
powershell -ExecutionPolicy Bypass -File SephOS-VBox.ps1 run -Track b -Iso sephos-trackb.iso -Firmware efi
powershell -ExecutionPolicy Bypass -File SephOS-VBox.ps1 run -Track a -Iso sephos-tracka-vm-selftest.iso -Timeout 1500
```

Under the hood the harness runs these VBoxManage commands:

* `createvm`, `modifyvm --uart1 0x3F8 4 --uartmode1 file <log>` and `storagectl` /
  `storageattach`;
* `snapshot take baseline` on the first run, and `snapshot restore baseline` before every later
  run;
* `startvm --type headless`;
* `controlvm screenshotpng`, `controlvm acpipowerbutton`, then `poweroff` if needed;
* re-attaching `emptydrive`.

It only touches VMs named `SephOS-*`. The host's existing VMs (`purp`, which was running, and
`parrot`) were listed and left alone.

## 5. Defects found by live testing, and fixes

| # | Found by | Defect | Fix |
|---|---|---|---|
| D1 | Track A QEMU boot #1 (`docs/evidence/qemu/tracka-run1-polkit-fail-serial.log`): 2 of 10 checks failed | Unprivileged `systemd-run` failed with "Interactive authentication required". The polkit rule matched `action.lookup("unit")`, which transient units don't provide. Broadening the rule would allow arbitrary root units. | The root `sephos-tulpa launcherd` (§3.4) replaced the polkit rule. Boot #2 passed all 14 checks. |
| D2 | Harness tests against a fake VBoxManage | `VBoxManage … \| grep -q` under `set -o pipefail` reports failure when grep exits early (SIGPIPE), so the harness recreated an existing VM | Capture the output before matching |
| D3 | First VirtualBox run (`run-trackb-attempt1.log`) | Windows PowerShell 5.1 turns VBoxManage progress on stderr into a terminating error under `ErrorActionPreference=Stop` | Judge VBoxManage by its exit code only |
| D4 | VirtualBox Track B BIOS run (`trackb-bios-serial-loopback-fail.log`) | VirtualBox's BIOS-mode 16550 has no loopback mode, so the kernel's loopback probe treated serial as broken even though output reached the host | The probe is now diagnostic only. VirtualBox EFI and QEMU support loopback; VirtualBox BIOS does not. |

## 6. Verification results

| Run | Firmware | Result | Key lines |
|---|---|---|---|
| QEMU Track B | SeaBIOS | PASS | 7 e820 regions, 255 MiB usable, frame self-test ok |
| QEMU Track B | OVMF (UEFI) | PASS | 19 regions, 249 MiB usable |
| VirtualBox Track B | BIOS | PASS | 8 regions, 255 MiB, loopback unsupported (D4); VGA screenshot `trackb-bios-screen.png` |
| VirtualBox Track B | EFI | PASS | 17 regions, 236 MiB |
| QEMU Track A | SeaBIOS, TCG | PASS 14/14 in 125 s | Linux 6.8.0-151-generic, Ubuntu 24.04 LTS |
| VirtualBox Track A | BIOS, 2 vCPU, 3 GiB* | PASS 14/14 | the same; VM shut down by ACPI |

\* The harness copy on the host predated a change from 3 GiB to 2 GiB that is in the repo
version.

The Track A self-test checks, in order:

1. the toolchain is Tulpa 3.x;
2. the interlockd heartbeat exists;
3. the launcher socket exists;
4. the interlock is fail-safe engaged;
5. a simulation run through the shim prints the expected line;
6. `--hw` is denied (77);
7. `ai-agent` can `check`;
8. `ai-agent` `--hw` is denied as an assistant;
9. the session ran as a systemd unit under the caller's uid;
10. the simulation session had `PrivateNetwork`;
11. the audit chain is intact;
12. the audit log is append-only;
13. the status service answers;
14. `sephos status` works.

Artifact hashes:

| Artifact | SHA-256 |
|---|---|
| `sephos-trackb.iso` | `5f683636b8393d052e42815a42cc4ce9b34c3d3000a7690aa3add1d047dd35ce` |
| `sephos-tracka-vm-selftest.iso` | `b17454ad60cf287ab706aad2f415df25cfdc23f91c3a963dd012ecca7a047054` |

Neither ISO is signed or released.

## 7. Blockers and limits

* **No hardware.** GPIO, I2C, SPI, UART, CAN, a physical e-stop, ZedBoard, Vivado and Cocotb
  were not exercised. Robotics safety is verified at the logic and VM level only.
* **CI could not run.** GitHub Actions refused to start every job on this PR: "The job was not
  started because your account is locked due to a billing issue." No step executed, so these
  are not code failures. The same commands passed locally (§4 and §6). Once billing is
  resolved, re-run the `CI` workflow. The `tracka-image` workflow is manual and weekly because
  it takes about 40 minutes or more without KVM.
* **The local Track B build uses the hosted-target fallback.** The build container couldn't
  download the `x86_64-unknown-none` standard library because of its network allowlist. CI uses
  the bare-metal target.
* **Not built:** the Xfce desktop profile, the hw-profile image (firmware), ARM images, an
  installer, Secure Boot, disk encryption and A/B updates.
* **Not built or tested here:** .RAV IDE itself (it needs a GUI and PySide6/MuJoCo) and
  `tulpa-depin-infra` (it needs the Solana and Anchor toolchains). The .RAV IDE integration was
  checked against its documented `TULPA_BIN` contract and its source.

## 8. Next steps

See [ROADMAP.md → Next milestones](ROADMAP.md). In priority order:

1. Bench-validate the hardware path with a real e-stop and relay, and measure stop latency.
2. Track A installer with persistence and recovery; OVMF and VirtualBox EFI gates.
3. Track B interrupts, a frame allocator and a scheduler, using the host backend tests as
   conformance tests.
4. Signed release manifests for both ISOs.
5. A .RAV IDE desktop package for Track A.
