//! SephOS host-side reference backends.
//!
//! These modules model kernel responsibilities (scheduling, IPC, memory ownership and file
//! access) as ordinary `std` Rust running in a host process. They are the behavioural
//! reference and test double for the service plane on Track A and for the freestanding kernel
//! on Track B (see `kernel/`). They do not context-switch a CPU, manage page tables or isolate
//! processes; docs/FOUNDATION_AUDIT.md records exactly what they do and do not prove.

pub mod file;
pub mod ipc;
pub mod memory_manager;
pub mod scheduler;

/// The PyO3 facade that exposes the backends to the Python orchestration layer.
#[cfg(feature = "python")]
#[path = "Kernel.rs"]
pub mod python;

/// Process identifier used by the reference backends. A label, not an authenticated identity:
/// production IPC authenticates callers by credentials (see docs/SECURITY_MODEL.md).
pub type Pid = u32;
