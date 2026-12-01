# SephOS Robotics, Automation and FPGA Platform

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
