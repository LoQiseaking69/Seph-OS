# SephOS Robotics Platform

## Purpose

Provide a safe, first-class robotics workstation environment without turning the general-purpose desktop into a privileged device-control process.

## Capabilities

- Discover supported USB, serial, Bluetooth, Ethernet, CAN and GPIO devices.
- Present device identity, interface, permissions and health in a graphical hardware dashboard.
- Broker device access through narrow system services and per-application grants.
- Provide serial terminal, telemetry viewer, log capture and diagnostics.
- Package ROS 2 distributions and tested middleware configurations.
- Support visualization, bag recording/playback and optional simulation tools.
- Offer hardware-in-the-loop orchestration with test plans, result capture and device interlocks.
- Provide optional Tulpa SDK/runtime integration through versioned adapters.

## Safety architecture

- Start robotics applications in simulation or hardware-disconnected mode.
- Require explicit operator authorization before actuator access.
- Verify device identity and expected firmware/interface before enabling control.
- Expose emergency-stop state and fail-safe state to applications.
- Enforce application-level velocity, torque, position and workspace limits where device capabilities permit.
- Log actuator enable/disable, configuration changes, faults and emergency-stop events.
- Treat loss of heartbeat, communications or safety interlock as a fault; define safe behavior per robot.
- Do not claim functional safety certification based on OS-level safeguards alone.

## Integration layers

1. Kernel drivers and standard Linux device interfaces.
2. Device discovery and permission broker.
3. ROS 2 and middleware packages.
4. Simulation and visualization.
5. Hardware-in-the-loop runner and test report service.
6. Application SDKs, including optional Tulpa integration.

Each supported robot/device family needs a compatibility record, permission policy, tested firmware range and documented emergency-stop behavior.
