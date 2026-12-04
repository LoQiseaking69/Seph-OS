# SephOS Robotics, Automation and FPGA Platform

## Implementation status (branch `feat/tulpa-first-class-integration`)

* **Tulpa is the robotics language runtime on SephOS.** The real Tulpa 3.6 toolchain runs
  through the `sephos-tulpa` broker ([TULPA_INTEGRATION.md](TULPA_INTEGRATION.md)). Programs
  run on Tulpa's simulator unless the operator grants `hardware`. Deploy and flash need
  `deploy`. `link bridge` needs `hardware` and `network`.
* **E-stop layering.**
  1. A hardware e-stop that cuts actuator power. This is required and is the authority.
  2. `sephos-interlockd`, which mirrors the e-stop GPIO and the root-only operator enable flag
     into a heartbeat file and holds `engaged` on any error.
  3. The broker, which refuses hardware sessions unless that file says `released` and stops a
     running session within one 50 ms poll of it changing.
  4. Kernel device policy, which limits a session to the configured device nodes.
  5. Tulpa's own `always … else` envelopes and `on estop` machine transitions.

  AI assistants (Tulpa AI agent mode, TulpaTutor) can never request physical capabilities.
* **Enabling hardware on a bench**:
  1. Wire the e-stop input and set `estop` in `/etc/sephos/interlock.json`.
  2. List the device nodes in `/etc/sephos/tulpa-policy.json` under `hardware.devices`.
  3. Grant `hardware` to `user`.
  4. Add the operator to `sephos-hw`.
  5. Run `sudo python3 /usr/lib/sephos/sephos-interlockd --operator enable`.
* **Verified:** the interlock logic (pytest), watchdog stop latency (integration test) and the
  fail-safe default in the booted image. **Not verified:** any physical e-stop, GPIO, I2C, SPI,
  CAN or servo. No hardware was attached in this audit. MuJoCo, HIL and ONNX are not exercised
  (see the Tulpa audit table).

## Purpose

Make robotics, automation and programmable logic first-class SephOS capabilities while preserving a general-purpose desktop. This extends the repository's existing FPGA automation and ZedBoard/U-Boot work.

## Existing foundation

- src/python/core/FPGAdev.py sketches Vivado TCL generation, synthesis/implementation execution and Cocotb verification.
- docs/uboot_setup.md documents the Zynq-7000/ZedBoard boot flow with FSBL, U-Boot, SD media and optional FPGA bitstream.
- src/rust/device/FPGA.rs is currently an empty placeholder.
- The current Rust kernel/service prototypes do not yet implement hardware drivers or safe actuator access.

Keep these assets. Repair and test the FPGA workflow before adding new abstractions around it.

## Robotics capabilities

- Discover supported USB, serial, Bluetooth, Ethernet, CAN and GPIO devices.
- Display device identity, firmware, interface, permissions and health in the system dashboard.
- Broker device access through narrow system services and per-application grants.
- Provide serial terminal, telemetry, log capture and diagnostics.
- Package ROS 2 distributions and tested middleware configurations.
- Support visualization, bag recording/playback and optional simulation.
- Provide hardware-in-the-loop orchestration, test plans, result capture and device interlocks.
- Expose Tulpa SDK/runtime integration through versioned adapters where compatible.

## FPGA and embedded development workspace

- Preserve Zynq-7000/ZedBoard as the initial named reference board.
- Manage Vivado project configuration, HDL sources, synthesis/implementation runs and bitstream artifacts.
- Integrate Cocotb and supported simulators for automated verification.
- Track board part, toolchain version, constraints, source revision and bitstream hash.
- Pair FPGA bitstreams with compatible boot images/device trees in signed board release manifests.
- Keep vendor tools optional and discoverable; a machine without Vivado should still use the general desktop and other workspaces.

The current FPGA script needs repair and tests: the generated write_bitstream command currently contains a literal project-name placeholder rather than interpolating it. Validate TCL escaping, paths, tool availability and run completion before reporting programming success.

## Safety architecture

- Start robotics applications in simulation or hardware-disconnected mode.
- Require explicit operator authorization before actuator access.
- Verify device identity and expected firmware/interface before enabling control.
- Expose emergency-stop and fail-safe state to applications.
- Enforce application-level velocity, torque, position and workspace limits where device capabilities permit.
- Treat heartbeat loss, communication loss or safety-interlock failure as a fault.
- Log actuator enable/disable, configuration changes, faults and emergency-stop events.
- Never infer functional-safety certification from OS-level safeguards alone.

## Integration layers

1. Platform drivers and standard device interfaces.
2. Device discovery and permission broker.
3. Robotics middleware and ROS 2 adapters.
4. Simulation, visualization and telemetry.
5. HIL runner and test-report service.
6. FPGA development and board-profile manager.
7. Application SDKs, including optional Tulpa integration.

Every supported device/board family needs a compatibility record, tested firmware/tool versions, permission policy, and documented recovery or emergency-stop behavior.
