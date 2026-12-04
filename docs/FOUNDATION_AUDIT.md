# SephOS Foundation Audit

**Audit basis.** Repository `loQiseaking69/Seph-OS`, `main` at `e7fd61a`, re-audited on branch
`feat/tulpa-first-class-integration`. The repository has one branch and no open PRs. PR #1 (the
architecture docs) was merged before this work. Uncommitted work: none.

Tulpa was audited at `LoQiSeaking69/Tulpa` `main` `3453f27` (Cargo version 3.6.0, tag `v3.6.0`).
.RAV IDE was audited read-only at `LoQiseaking69/dotRAV_IDE` 2.5.0 (`2a38fae`).
`LoQiseaking69/tulpa-depin-infra` was audited read-only at `76e3712`.

The commands that produced the evidence are in [ENGINEERING_REPORT.md](ENGINEERING_REPORT.md).

## Classification levels

| Level | Meaning |
|---|---|
| **Implemented and verified** | Code exists and an automated test, boot or run exercised it in this audit |
| **Implemented but unverified** | Code exists and looks complete, but this audit did not execute it (hardware, vendor tools or external services required) |
| **Prototype** | Code exists but is incomplete or models behaviour without providing it (for example, host-process stand-ins for kernel services) |
| **Documented only** | Described in docs or marketing; no implementation in the audited repositories |
| **Missing** | Needed by the target architecture; neither implemented nor documented as present |

## 1. Baseline: what `main` contained (`e7fd61a`)

Static review, compile attempts and import attempts gave these results:

| Component | Finding on `main` | Level on `main` |
|---|---|---|
| `Cargo.toml` | Not valid TOML: a multi-line inline `workspace = {…}`, a `[build]` table, `rust-version = "nightly"`. Lists five workspace members that do not exist. `cargo` could not load it, so **no Rust code had ever been built** from this manifest. | Prototype (broken) |
| `src/rust/Kernel/Kernel.rs` (PyO3 facade) | `#[pymethods] impl` nested inside another `impl` (a syntax error). Calls `add_process` with the wrong arity, `Message::new` (doesn't exist), `send_message(message)` (wrong signature) and `allocate` (doesn't exist). Uses `crate::file::FileManager` with no crate root. | Prototype (does not compile) |
| `scheduler.rs` | `Process` is not `Clone` but `.clone()` is called. Changing a priority pushes a duplicate heap entry, so a process could be scheduled twice. Terminated processes stay queued. | Prototype (does not compile) |
| `ipc.rs` | `Message` is private while the facade needs it public. Unbounded channels. Any PID can send. | Prototype |
| `memory_manager.rs` | `offset + size` could overflow. No global quota. | Prototype |
| `file.rs` | Reads, writes and deletes **any host path** with no confinement. | Prototype (unsafe API) |
| `src/rust/device/FPGA.rs` | Empty | Missing |
| `src/build/Build.rs` | Never wired into Cargo. Would run a nested `cargo check` and fail if PostgreSQL on `localhost:5432` was unreachable. | Prototype (unused) |
| `src/python/core/SephOS.py` | `ffi.dlopen("sephoslib.so")` runs at import, and the four C symbols it declares exist nowhere. Every command used an undefined global `kernel`. **Importing the module could only fail.** | Prototype (non-functional) |
| `src/python/ui/UI.py` | Calls `/status`, `/memory_usage`, `/read_file` and `/restart_services` on `127.0.0.1:3000`. No such service existed. Puts the path straight into the query string. | Prototype (no backend) |
| `src/python/core/FPGAdev.py` | `write_bitstream` wrote a literal `{self.project_name}`. Paths not quoted. Part hardcoded. The module wouldn't import without `myhdl` and `pyverilog`, which it never used. | Prototype |
| `docs/uboot_setup.md` (ZedBoard) | Procedure only. No image, no hardware evidence. | Documented only |
| Tests, CI, packaging | None | Missing |
| Boot images (any track) | None | Missing |
| Tulpa integration | Listed as an optional future adapter | Documented only |

## 2. Current state on this branch

### SephOS

| Subsystem | Implementation | Evidence | Level now |
|---|---|---|---|
| Cargo workspace | Virtual workspace: `crates/sephos-core`, `crates/sephos-tulpa`; `kernel/` excluded | `cargo build/test/clippy -D warnings`, `cargo fmt --check` | Implemented and verified |
| Scheduler (host reference) | Priority + FIFO; generation counters drop stale entries; block, runnable and terminate states | 4 unit tests | Implemented and verified *(host reference backend, not CPU scheduling)* |
| IPC (host reference) | Bounded queues; sender must be registered; size cap; broadcast skips full queues | 4 unit tests | Implemented and verified *(in-process; not authenticated cross-process IPC)* |
| Memory (host reference) | Per-PID regions, global quota, overflow-safe bounds | 3 unit tests | Implemented and verified *(heap buffers; no paging)* |
| File service | Root-confined: no absolute paths or `..`, symlink escapes refused, atomic writes | 3 unit tests incl. symlink escape | Implemented and verified |
| PyO3 facade `sephos_kernel` | Compiles under `--features python`. Callable from Python. | Built as a cdylib and imported from Python; scheduling, file confinement and memory calls exercised | Implemented and verified |
| Tulpa broker `sephos-tulpa` | See [TULPA_INTEGRATION.md](TULPA_INTEGRATION.md) | 24 unit + 8 integration tests against real Tulpa 3.6.0 | Implemented and verified |
| systemd sandbox for Tulpa sessions | Transient units as the caller with device, network and filesystem restrictions; polkit rule | Unit tests of the generated properties; Track A boot self-test | See [ENGINEERING_REPORT.md §5](ENGINEERING_REPORT.md) for the in-VM result |
| Interlock daemon | `sephos-interlockd`: operator flag + GPIO e-stop, fail-safe heartbeat | 5 pytest cases (fake gpioget) | Implemented and verified (logic). Unverified against a physical e-stop. |
| Audit log | SHA-256 hash chain, verify command, append-only via tmpfiles `+a` | Tamper, delete and reorder tests | Implemented and verified |
| Signed Tulpa packages | Ed25519 manifest signature, digests, path checks, rollback sequence | Tamper, untrusted-key and rollback tests | Implemented and verified |
| Python operator CLI | Imports without native code; `status`; confirmed systemd actions; `sephos tulpa` | 5 pytest cases | Implemented and verified |
| Loopback status service | The UI's four endpoints; token-gated restart; confined reads | 5 pytest cases (real HTTP on an ephemeral port) | Implemented and verified |
| Tkinter operations UI | Repaired client: timeouts, encoded params, token header | No GUI test | Prototype (operations console, not a desktop shell) |
| FPGA automation | Board profiles, quoted TCL, real bitstream name, progress check | 4 pytest cases (TCL generation) | Generation verified. Vivado/Cocotb runs unverified (no vendor tools). |
| Track A image | Ubuntu 24.04 LTS live ISO (casper), linux-image-virtual/generic, SephOS service plane, boot self-test | ISO built here; QEMU boot result in the engineering report | See [ENGINEERING_REPORT.md](ENGINEERING_REPORT.md) |
| Track A desktop | `--desktop` adds Xfce + LightDM | Not built in this audit | Implemented but unverified |
| Track B kernel | Freestanding x86-64: Multiboot2, long mode, COM1 + VGA, memory map, frame allocator self-test | Boots to `SEPHOS-TRACKB-BOOT-OK` in QEMU, BIOS and OVMF UEFI | Implemented and verified *(early-init only)* |
| Track B interrupts, scheduler, drivers, userspace | — | — | Missing |
| VirtualBox harness | bash + PowerShell. Only touches `SephOS-*` VMs. Baseline snapshot and restore. | 4 pytest cases against a fake VBoxManage (these found and fixed a pipefail/SIGPIPE bug) | Implemented and verified (logic). Live VirtualBox run: see the engineering report. |
| ZedBoard / U-Boot / bitstream flow | Unchanged guide | — | Documented only |
| ICP release distribution / bootstrap | Design in BOOT_AND_ICP.md | — | Documented only |
| Secure Boot, disk encryption, A/B updates | Design | — | Missing |
| Desktop shell (production) | — | — | Missing (Track A uses Xfce as an interim desktop) |
| CI | `.github/workflows/ci.yml`: Rust, Python, PyO3 and Track B QEMU. `tracka-image.yml`: manual and weekly. | Workflow files only; first run happens on the PR | Implemented but unverified (until CI runs) |

### Decentralized components

| Component | Finding | Level |
|---|---|---|
| `tulpa-depin-infra` | Solana-only (Anchor 0.31.1, Token-2022 programs `tlp_token`, `tlp_rewards`, `tlp_vesting`), Rust `depin-api`, TypeScript settler, Tauri and Capacitor apps. README states devnet stage and that no TLP token exists on any network. **No ICP code.** | Implemented but unverified (by this audit; not built) |
| Tulpa `crates/tulpa-depin` | Chain-agnostic envelopes and settlement maths | Implemented and verified (Tulpa tests) |
| ICP canister, release registry | None in any audited repo | Documented only |

**Separation rules this branch enforces:**

* SephOS boot, signing, hash verification, rollback protection and recovery do not depend on
  Solana, ICP or TLP.
* Signed Tulpa packages are verified against a local keyring.
* ICP stays a proposed artifact-distribution channel and nothing more: not a bootloader, not a
  CPU runtime and not a trust root.
* Tulpa stays usable without TLP or any chain, as the Tulpa project requires.

### Products and naming

* **.RAV IDE** is the current IDE. HermiSim is its former name; existing HermiSim projects still
  open. SephOS integrates .RAV IDE through `TULPA_BIN`. Neither repository's code was changed for
  this.
* **Tulpa AI** and **TulpaTutor** are separate, optional products. Neither has code in the Tulpa
  repo. SephOS gives each its own restricted principal; neither is needed to use Tulpa.

## 3. Claims policy

Describe SephOS today as: *an experimental OS project with a working Rust/Python service
foundation, a policy-bounded integration of the Tulpa 3.6 toolchain, a buildable Ubuntu-LTS-based
live image (Track A) and a freestanding x86-64 kernel that reaches early init (Track B).*

Do not claim any of the following:

* a production kernel
* hardware-validated robotics safety
* functional-safety certification
* Secure Boot
* ICP boot
* a SephOS-native desktop shell
* support for "any computer"
* validated ZedBoard boot
