//! PyO3 facade: exposes the reference backends to the Python orchestration layer
//! (src/python/core/SephOS.py) as `sephos_kernel.Kernel`.
//!
//! The previous version nested `#[pymethods] impl` inside another `impl`, called methods that
//! did not exist on the backends and could not compile. This version calls the real APIs and is
//! compiled in CI with `--features python`.

use crate::file::FileManager;
use crate::ipc::{IPCManager, Message};
use crate::memory_manager::MemoryManager;
use crate::scheduler::Scheduler;
use pyo3::exceptions::{PyIOError, PyPermissionError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

#[pyclass]
pub struct Kernel {
    scheduler: Scheduler,
    ipc: IPCManager,
    memory: MemoryManager,
    files: FileManager,
}

fn arg<'py, T: FromPyObject<'py>>(kw: Option<&Bound<'py, PyDict>>, key: &str) -> PyResult<T> {
    let v = kw
        .and_then(|k| k.get_item(key).ok().flatten())
        .ok_or_else(|| PyValueError::new_err(format!("missing '{key}' argument")))?;
    v.extract()
        .map_err(|_| PyTypeError::new_err(format!("'{key}' has the wrong type")))
}

fn io_err(e: std::io::Error) -> PyErr {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        PyPermissionError::new_err(e.to_string())
    } else {
        PyIOError::new_err(e.to_string())
    }
}

#[pymethods]
impl Kernel {
    /// `Kernel(file_root)` confines file operations to `file_root`.
    #[new]
    #[pyo3(signature = (file_root = "."))]
    fn new(file_root: &str) -> PyResult<Self> {
        Ok(Self {
            scheduler: Scheduler::new(),
            ipc: IPCManager::new(),
            memory: MemoryManager::new(),
            files: FileManager::new(file_root).map_err(io_err)?,
        })
    }

    #[pyo3(signature = (task_name, **kwargs))]
    fn perform_kernel_task(
        &self,
        task_name: &str,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<String> {
        match task_name {
            "schedule_process" => {
                self.scheduler
                    .add_process(arg(kwargs, "pid")?, arg(kwargs, "priority")?)
                    .map_err(PyRuntimeError::new_err)?;
                Ok("process scheduled".into())
            }
            "next_process" => Ok(self
                .scheduler
                .schedule()
                .map(|p| p.to_string())
                .unwrap_or_default()),
            "create_channel" => {
                self.ipc
                    .create_channel(arg(kwargs, "pid")?)
                    .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
                Ok("channel created".into())
            }
            "send_ipc_message" => {
                let m = Message::new(
                    arg(kwargs, "sender_pid")?,
                    arg(kwargs, "recipient_pid")?,
                    arg(kwargs, "content")?,
                );
                self.ipc
                    .send_message(m)
                    .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
                Ok("message sent".into())
            }
            "receive_ipc_message" => Ok(self
                .ipc
                .receive_message(arg(kwargs, "pid")?)
                .map(|m| m.content)
                .unwrap_or_default()),
            "allocate_memory" => {
                let pid: u32 = arg(kwargs, "pid")?;
                let n = self
                    .memory
                    .allocate_memory(pid, arg(kwargs, "size")?)
                    .map_err(PyRuntimeError::new_err)?;
                Ok(format!("allocated {n} bytes for process {pid}"))
            }
            "read_file" => self
                .files
                .read_file(&arg::<String>(kwargs, "path")?)
                .map_err(io_err),
            "write_file" => {
                self.files
                    .write_file(
                        &arg::<String>(kwargs, "path")?,
                        &arg::<String>(kwargs, "data")?,
                    )
                    .map_err(io_err)?;
                Ok("written".into())
            }
            "delete_file" => {
                self.files
                    .delete_file(&arg::<String>(kwargs, "path")?)
                    .map_err(io_err)?;
                Ok("deleted".into())
            }
            other => Err(PyValueError::new_err(format!("unknown task '{other}'"))),
        }
    }

    fn memory_usage(&self) -> (usize, usize) {
        (self.memory.used(), self.memory.total())
    }
}

#[pymodule]
fn sephos_kernel(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Kernel>()
}
