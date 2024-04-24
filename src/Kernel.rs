use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::{Arc, Mutex};

mod scheduler;
mod ipc;
mod memory_manager;

struct Kernel {
    scheduler: Arc<Mutex<scheduler::Scheduler>>,
    ipc_manager: Arc<Mutex<ipc::IPCManager>>,
    memory_manager: Arc<Mutex<memory_manager::MemoryManager>>,
}

impl Kernel {
    pub fn new() -> Self {
        Self {
            scheduler: Arc::new(Mutex::new(scheduler::Scheduler::new())),
            ipc_manager: Arc::new(Mutex::new(ipc::IPCManager::new())),
            memory_manager: Arc::new(Mutex::new(memory_manager::MemoryManager::new())),
        }
    }

    pub fn schedule_process(&self, pid: u32, priority: u32) -> Result<(), String> {
        let mut scheduler = self.scheduler.lock().map_err(|_| "Scheduler lock failed".to_string())?;
        scheduler.add_process(pid, priority)
    }

    pub fn send_ipc_message(&self, sender_pid: u32, recipient_pid: u32, content: String) -> Result<(), String> {
        let mut ipc_manager = self.ipc_manager.lock().map_err(|_| "IPC Manager lock failed".to_string())?;
        let message = ipc::Message::new(sender_pid, recipient_pid, content);
        ipc_manager.send_message(message)
    }

    pub fn allocate_memory(&self, pid: u32, size: usize) -> Result<usize, String> {
        let mut memory_manager = self.memory_manager.lock().map_err(|_| "Memory Manager lock failed".to_string())?;
        memory_manager.allocate(pid, size)
    }
}

#[pymethods]
impl Kernel {
    #[new]
    fn new_py() -> Self {
        Self::new()
    }

    fn perform_kernel_task(&self, py: Python, task_name: String, kwargs: Option<&PyDict>) -> PyResult<String> {
        match task_name.as_str() {
            "schedule_process" => {
                let pid = kwargs.and_then(|kw| kw.get_item("pid").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'pid' argument")
                })?;
                let priority = kwargs.and_then(|kw| kw.get_item("priority").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'priority' argument")
                })?;
                match self.schedule_process(pid, priority) {
                    Ok(_) => Ok("Process scheduled successfully".to_string()),
                    Err(e) => Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e)),
                }
            },
            "send_ipc_message" => {
                let sender_pid = kwargs.and_then(|kw| kw.get_item("sender_pid").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'sender_pid' argument")
                })?;
                let recipient_pid = kwargs.and_then(|kw| kw.get_item("recipient_pid").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'recipient_pid' argument")
                })?;
                let content = kwargs.and_then(|kw| kw.get_item("content").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'content' argument")
                })?;
                match self.send_ipc_message(sender_pid, recipient_pid, content) {
                    Ok(_) => Ok("Message sent successfully".to_string()),
                    Err(e) => Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e)),
                }
            },
            "allocate_memory" => {
                let pid = kwargs.and_then(|kw| kw.get_item("pid").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'pid' argument")
                })?;
                let size = kwargs.and_then(|kw| kw.get_item("size").and_then(|v| v.extract().ok())).ok_or_else(|| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>("Missing 'size' argument")
                })?;
                match self.allocate_memory(pid, size) {
                    Ok(alloc_size) => Ok(format!("Allocated {} bytes of memory for process {}", alloc_size, pid)),
                    Err(e) => Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e)),
                }
            },
            _ => Ok("Unknown task".to_string()),
        }
    }
}

#[pymodule]
fn sephos_kernel(py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<Kernel>()?;
    Ok(())
}
