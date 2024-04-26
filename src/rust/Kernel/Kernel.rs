use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::{Arc, Mutex};

// Include the necessary system components and the new file management module
mod scheduler;
mod ipc;
mod memory_manager;
mod file; // Import the file management module

use crate::file::FileManager; // Use FileManager for file operations

pub struct Kernel {
    scheduler: Arc<Mutex<scheduler::Scheduler>>,
    ipc_manager: Arc<Mutex<ipc::IPCManager>>,
    memory_manager: Arc<Mutex<memory_manager::MemoryManager>>,
}

impl Kernel {
    // Constructor for the Kernel struct
    pub fn new() -> Self {
        Self {
            scheduler: Arc::new(Mutex::new(scheduler::Scheduler::new())),
            ipc_manager: Arc::new(Mutex::new(ipc::IPCManager::new())),
            memory_manager: Arc::new(Mutex::new(memory_manager::MemoryManager::new())),
        }
    }

    #[pymethods]
    impl Kernel {
        #[new]
        fn new_py() -> Self {
            Self::new()
        }

        // Perform system tasks based on Python calls
        fn perform_kernel_task(&self, py: Python, task_name: &str, kwargs: Option<&PyDict>) -> PyResult<String> {
            match task_name {
                "schedule_process" => self.process_schedule(kwargs),
                "send_ipc_message" => self.process_ipc_message(kwargs),
                "allocate_memory" => self.process_memory_allocation(kwargs),
                "read_file" => self.read_file(kwargs),
                "write_file" => self.write_file(kwargs),
                "delete_file" => self.delete_file(kwargs),
                _ => Ok("Unknown task".to_string()),
            }
        }

        fn process_schedule(&self, kwargs: Option<&PyDict>) -> PyResult<String> {
            let pid = extract_arg::<u32>(kwargs, "pid")?;
            let priority = extract_arg::<u32>(kwargs, "priority")?;
            let mut scheduler = self.scheduler.lock().map_err(|_| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("Scheduler lock failed"))?;
            scheduler.add_process(pid, priority)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(&e))
                .map(|_| "Process scheduled successfully".to_string())
        }

        fn process_ipc_message(&self, kwargs: Option<&PyDict>) -> PyResult<String> {
            let sender_pid = extract_arg::<u32>(kwargs, "sender_pid")?;
            let recipient_pid = extract_arg::<u32>(kwargs, "recipient_pid")?;
            let content = extract_arg::<String>(kwargs, "content")?;
            let mut ipc_manager = self.ipc_manager.lock().map_err(|_| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("IPC Manager lock failed"))?;
            let message = ipc::Message::new(sender_pid, recipient_pid, content);
            ipc_manager.send_message(message)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(&e))
                .map(|_| "Message sent successfully".to_string())
        }

        fn process_memory_allocation(&self, kwargs: Option<&PyDict>) -> PyResult<String> {
            let pid = extract_arg::<u32>(kwargs, "pid")?;
            let size = extract_arg::<usize>(kwargs, "size")?;
            let mut memory_manager = self.memory_manager.lock().map_err(|_| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("Memory Manager lock failed"))?;
            memory_manager.allocate(pid, size)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(&e))
                .map(|alloc_size| format!("Allocated {} bytes of memory for process {}", alloc_size, pid))
        }

        // File operations integrated from file.rs
        fn read_file(&self, kwargs: Option<&PyDict>) -> PyResult<String> {
            let path = extract_arg::<String>(kwargs, "path")?;
            FileManager::read_file(&path)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to read file: {}", e)))
        }

        fn write_file(&self, kwargs: Option<&PyDict>) -> PyResult<()> {
            let path = extract_arg::<String>(kwargs, "path")?;
            let data = extract_arg::<String>(kwargs, "data")?;
            FileManager::write_file(&path, &data)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to write file: {}", e)))
        }

        fn delete_file(&self, kwargs: Option<&PyDict>) -> PyResult<()> {
            let path = extract_arg::<String>(kwargs, "path")?;
            FileManager::delete_file(&path)
                .map_err(|e| PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("Failed to delete file: {}", e)))
        }
    }
}

// Helper function to extract arguments from kwargs
fn extract_arg<T: Clone + for<'a> FromPyObject<'a>>(kwargs: Option<&PyDict>, key: &str) -> PyResult<T> {
    kwargs
        .and_then(|kw| kw.get_item(key))
        .ok_or_else(|| PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Missing '{}' argument", key)))
        .and_then(|value| value.extract().map_err(|_| PyErr::new::<pyo3::exceptions::PyTypeError, _>(format!("Failed to extract '{}' as the required type", key))))
}

#[pymodule]
fn sephos_kernel(py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<Kernel>()?;
    Ok(())
}
