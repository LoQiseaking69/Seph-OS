# Tulpa Integration

SephOS runs the real Tulpa toolchain (`LoQiSeaking69/Tulpa`) as a first-class platform
component. SephOS ships no runtime, compiler or interpreter of its own. It adds one thing in
front of Tulpa: the **`sephos-tulpa` broker**. The broker decides per invocation what a Tulpa
program may touch, then launches the real `tulpa` binary under those limits.

**Supported version:** Tulpa **3.6.0**. The CI pin is `TULPA_REF=v3.6.0` in
`.github/workflows/ci.yml`. The broker refuses anything older than 3.6.0
(`toolchain::MIN_VERSION`).

## 1. What was verified in Tulpa

This audit checked out Tulpa at `main` `3453f27` (Cargo version `3.6.0`, tag `v3.6.0` =
`efa23bd`). It built the toolchain in release mode and ran its whole test suite: 21 test binaries
and 214 tests, all passing, on Ubuntu 24.04 with Rust 1.97. It also ran the examples through the
CLI. Classifications use the five audit levels from [FOUNDATION_AUDIT.md](FOUNDATION_AUDIT.md).

| Area | Evidence in the repo | Classification |
|---|---|---|
| Lexer, parser, AST, interpreter | `src/lexer.rs`, `parser.rs`, `ast.rs`, `interp.rs`. Unit and integration tests pass. Examples run. | Implemented and verified |
| Bytecode VM tier | `src/vm.rs`, `lower.rs`. Upstream CI runs the tests with and without `TULPA_NO_VM`. | Implemented and verified (VM tier tested here; no-VM tier in upstream CI) |
| Units and dimensional analysis | `src/units.rs`, `examples/units` | Implemented and verified |
| Contracts, invariants, `tulpa prove` / `verify` | `src/prove.rs`. `prove` runs in upstream CI over `stdlib/drivers`. | Implemented and verified (in upstream CI) |
| State machines, reactive rules, safety envelopes (`machine`, `when`, `always … else`) | Parser and interpreter, plus `examples/device_control` | Implemented and verified |
| Native / LLVM codegen, firmware targets (RP2040, ESP32, Cortex-M, RISC-V) | `src/llvm.rs` (4.8k lines), `runtime/` C HAL. Needs clang and the board SDKs. | Implemented but unverified (by this audit; upstream has a firmware CI job) |
| Device HAL: GPIO, I2C, SPI, UART, PWM, CAN, BLE | `src/devices/{linux,can,ble}.rs`. Uses sysfs GPIO, the gpiochip v2 uAPI, `/dev/i2c-*`, `/dev/spidev*` and termios. Simulator is the default. | Simulator verified. Real-hardware backend unverified (no hardware here). |
| Record/replay tapes, virtual time | `src/devices/tape.rs`, `--record` / `--replay` / `--virtual-time` | Implemented and verified (tests) |
| Tulpa Link middleware (std/link), Noise/TLS | `src/link.rs`, `link_sec.rs`, `tls.rs` | Implemented and verified (tests) |
| Packages and registry | `src/pkg/*`, `registry/` | Implemented and verified (tests) |
| MuJoCo / MJCF, `std/lipm` | `src/mujoco.rs` (behind `--features mujoco`), `stdlib/lipm.rav`, `examples/mujoco` | Implemented but unverified (by this audit; needs MuJoCo) |
| ONNX / neural networks | `src/nn.rs` (in-language `nn::`). No ONNX runtime found in the source. | `nn::` implemented. **ONNX import: not found.** |
| e-stop / safety constraints | In-language: `always … else` envelopes and `on estop` machine events. No OS-level e-stop. | Language-level implemented. OS-level was missing; SephOS now provides it (§5). |
| HIL, FPGA/RTL | `stdlib/rtl.rav`, `stdlib/emu.rav`, VCD output | Prototype (simulation-side) |
| LSP (`tulpa lsp`), VS Code extension (`editors/vscode`, v3.6.0) | `src/lsp.rs`, `lsp_robot.rs` | Implemented (LSP tests pass). Extension not exercised. |
| DePIN SDK (`crates/tulpa-depin`) | Chain-agnostic envelopes and settlement maths | Implemented and verified (tests) |
| Tulpa AI | `website/src/docs/ai.md` says it is a private preview hosted on HermiTech servers. No code in this repo. | Documented only (from this repo's point of view) |
| TulpaTutor | Website docs say it is a WASM build of the runtime. No code in this repo. | Documented only (from this repo's point of view) |
| .RAV IDE | Separate repo `LoQiseaking69/dotRAV_IDE` 2.5.0 (`2a38fae`, read-only audit). PySide6 app. Finds `tulpa` through `TULPA_BIN`, then `PATH` (`tulpa_bridge/toolchain.py`). Uses `tulpa lsp`, the REPL and co-simulation. | Implemented. SephOS integration verified at the `TULPA_BIN` contract (§4). |

## 2. Architecture

```text
 .RAV IDE ─┐   TULPA_BIN=/usr/lib/sephos/shims/tulpa (principal "ide")
 VS Code  ─┤
 shell    ─┼──► tulpa (shim = sephos-tulpa, unprivileged)
 Tulpa AI ─┤        │  request {args, cwd, principal, allow-listed env} + stdin/out/err fds (SCM_RIGHTS)
 TulpaTutor┘        ▼
        /run/sephos/tulpa-launcher.sock (0660 root:sephos-tulpa)
        sephos-tulpa launcherd (root)
          · caller = SO_PEERCRED uid/gid/pid; groups from /etc/passwd + /etc/group
          · classify argv → policy decision (own interlock read) → audit (root, append-only)
          · systemd-run --uid=<caller> --gid=<caller> --pipe  (unit sephos-tulpa-<principal>-<n>)
              PrivateNetwork / PrivateDevices or DevicePolicy=closed + DeviceAllow, ProtectSystem=strict …
          · watchdog: interlock engaged → kill unit (75); caller hung up → stop unit
                         │
        real toolchain: /usr/lib/sephos/tulpa/bin/tulpa  (stdio = the caller's terminal/pipes)
```

The launcher exists because an unprivileged process can't start system transient units, and
polkit can't limit `manage-units` to a name prefix for transient units. The Track A boot test
proved this: the first image, which used a polkit rule, failed. Granting `manage-units` broadly
would let any member start arbitrary root services. With the launcher, the privileged process
decides policy for itself; it never trusts the client's own decision.

Without the launcher socket (a developer machine, CI), the broker runs in-process. As root it
uses systemd directly. As an ordinary user it runs simulation-only requests with a scrubbed
environment and refuses anything physical.

* **Toolchain discovery** (`toolchain.rs`). The broker looks in this order:
  `SEPHOS_TULPA_BIN`, `TULPA_BIN`, `/usr/lib/sephos/tulpa/bin/tulpa`, `/opt/tulpa/bin/tulpa`,
  then `PATH`. It skips any candidate that is the broker itself, so the shim never calls itself.
  If a configured path is broken, the broker reports an error instead of falling through to
  another binary. It runs `tulpa -V` on the chosen binary and requires version 3.6.0 or later.
* **Shim.** `/usr/lib/sephos/shims/tulpa` is a symlink to the broker. Called as `tulpa`, the
  broker passes every argument through unchanged, so existing tools keep working.
* **Capability classification** (`capability.rs`) maps the Tulpa 3.6 CLI onto capabilities:

| `tulpa` invocation | Capabilities |
|---|---|
| `file.rav`, `run`, `test`, `repl`, `check`, `prove`, `verify`, `graph`, `ast`, `bytecode`, `lsp`, `targets` | simulate |
| any of the above with `--hw` | + hardware |
| `build`, `runtime`, `new`, `bundle`, `emit-llvm` | + native (write build outputs) |
| `deploy` | + native, deploy, hardware (`--dry-run`: native only; `--host`: + network) |
| `link graph/echo` | + network |
| `link bridge` | + network, hardware |
| `link id/trust/revoke/rotate`, `depin …` | + keys |
| `pkg install/add/update/publish/search` | + packages, network |
| `registry serve` | + network-listen, network |

## 3. Policy and principals

Policy lives in `/etc/sephos/tulpa-policy.json`. Set `SEPHOS_TULPA_POLICY` to use another file.
Unknown keys are rejected, and a broken file denies everything instead of failing open. Run
`sephos-tulpa policy default` to print the built-in policy, and `policy check --as P -- <args>`
to see the decision without running anything.

| Principal | Who | Default grant |
|---|---|---|
| `user` | a person at a shell | simulate, native (the image also grants network and packages) |
| `ide` | .RAV IDE and editors (`SEPHOS_PRINCIPAL=ide`) | simulate, native |
| `ai-agent` | Tulpa AI agent mode | simulate |
| `tutor` | TulpaTutor | simulate |

Some rules are built into the code and can't be changed by policy:

* `ai-agent` and `tutor` never hold `hardware`, `deploy` or `keys`, even when the policy file
  grants them. Tulpa AI and TulpaTutor stay optional and independent: neither is needed to use
  Tulpa on SephOS, and neither can actuate hardware.
* `hardware` and `deploy` need all four of these:
  1. the interlock is released;
  2. the caller is in the `sephos-hw` group;
  3. the systemd sandbox is available (`hardware.allow_unsandboxed: true` overrides this, and
     is meant for bench machines only);
  4. at least one device node is listed in `hardware.devices`.
* A principal can name itself through `SEPHOS_PRINCIPAL`, but naming yourself can only take
  rights away. The rights that matter are tied to Unix groups (`sephos-hw`, `sephos-tulpa`) and
  to device-node ownership (`70-sephos-hw.rules`), and the kernel enforces both.

## 4. .RAV IDE, editors and the CLI

* The Track A image sets `TULPA_BIN=/usr/lib/sephos/shims/tulpa` in `/etc/profile.d/sephos.sh`
  and puts the shim first on `PATH`. .RAV IDE's `tulpa_bridge.toolchain.find()` reads
  `TULPA_BIN`, so the IDE runs Tulpa under SephOS policy without code changes. Its LSP, REPL,
  Run, Test, Prove and Bytecode actions all fall under `simulate`. Its Deploy and Link Bridge
  actions need the hardware grant and are refused until an operator grants it.
* `sephos-tulpa ide-env` prints the environment to set for an IDE launched outside a login
  shell.
* `sephos tulpa run [--as P] <args>` and `sephos tulpa doctor` (Python CLI) call the broker.
* Signed Tulpa packages (`sephos-tulpa pkg keygen|sign|verify|install`) use a manifest with
  SHA-256 file digests and an Ed25519 signature over the exact manifest bytes. Install checks
  the signature against a local keyring (`/etc/sephos/keys/packages/*.pub`), refuses unsafe
  paths, and keeps a per-package monotonic sequence for rollback protection. Verification is
  fully local: no registry, chain or network has to be trusted.

## 5. Hardware safety layering

1. **Hardware e-stop.** A physical circuit removes actuator power. It is the authority. The
   software layers below assume it exists and never replace it.
2. **`sephos-interlockd`** (root, systemd). It mirrors the e-stop input (a GPIO line read with
   libgpiod) and the operator's enable flag (root-only) into `/run/sephos/interlock/state` once
   a second. Any error writes `engaged`. With no e-stop input configured, the state stays
   engaged unless `allow_without_estop` is set to `true` explicitly.
3. **The broker.** It refuses physical capabilities unless that file says exactly `released`,
   is no more than 5 s old, is owned by root and is not group- or world-writable. While a
   hardware session runs, it polls the state every 50 ms. If the state stops being `released`,
   it stops the whole transient unit (`systemctl kill`, then `stop`) and exits with 75.
4. **The kernel.** The cgroup device controller (`DevicePolicy=closed` plus `DeviceAllow`)
   limits the session to the device nodes listed in policy. `PrivateNetwork` and
   `ProtectSystem` hold even against a hostile Tulpa program.
5. **The language.** Tulpa's own `always … else` envelopes and `on estop` transitions run
   inside the program.

None of this is a functional-safety certification.

## 6. Exit codes and audit

| Exit code | Meaning |
|---|---|
| 77 | denied by policy |
| 69 | toolchain unavailable |
| 75 | stopped by the interlock |
| other | the toolchain's own status |

Every decision is appended to `/var/log/sephos/tulpa-audit.jsonl` as hash-chained JSON. The file
is append-only (`chattr +a`, set by tmpfiles). `sephos-tulpa audit verify` checks the chain. A
hardware session is refused if the system audit log can't be written. Simulation requests fall
back to `~/.local/state/sephos/` and are marked `audit_fallback`.

## 7. Tests

| Test | What it proves |
|---|---|
| `crates/sephos-tulpa` unit tests (24) | classification, policy, sandbox plans, interlock parsing, audit chain, package signing and rollback, `SCM_RIGHTS` / `SO_PEERCRED` plumbing, group resolution |
| `crates/sephos-tulpa/tests/tulpa_integration.rs` (8) | Runs against the real Tulpa 3.6 binary. Simulated run works. The launcher re-checks policy, passes the caller's stdio and refuses unsandboxed hardware. Hardware is denied by default and for assistants. A missing interlock file reads as engaged. Engaging the interlock stops a running session in under 5 s. The shim is a drop-in `tulpa` and doesn't call itself. A missing toolchain reports exit 69. |
| Track A boot self-test (`os/track-a/overlay/usr/lib/sephos/selftest.sh`, 14 checks) | The same checks inside a booted image, run as an unprivileged user through the shim → launcher → systemd sandbox. Results are in ENGINEERING_REPORT.md. |
