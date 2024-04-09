use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;

fn call_python_kernel_task(task_name: &str, args: &[&str]) -> PyResult<String> {
    Python::with_gil(|py| {
        let sys = PyModule::import(py, "sys")?;
        let python_script_path = env::var("SEPHOS_PATH").expect("SEPHOS_PATH environment variable not set.");
        sys.getattr("path")?.call_method1("append", (python_script_path,))?;

        let seph_os = PyModule::import(py, "SephOS")?;
        let kwargs = PyDict::new(py);
        for (i, arg) in args.iter().enumerate() {
            kwargs.set_item(PyString::new(py, &format!("arg{}", i)), arg)?;
        }
        let result: String = seph_os
            .getattr("perform_kernel_task")?
            .call((task_name,), Some(kwargs))?
            .extract()?;

        Ok(result)
    })
}

fn init_logging() -> io::Result<()> {
    let log_file = PathBuf::from(env::var("KERNEL_LOG_PATH").unwrap_or_else(|_| "kernel.log".to_string()));
    let file = File::create(log_file)?;
    let logger = simple_logger::SimpleLogger::new().with_level(log::LevelFilter::Info).with_writer(file);
    logger.init()?;
    Ok(())
}

fn main() {
    if let Err(e) = init_logging() {
        eprintln!("Failed to initialize logging: {}", e);
        return;
    }

    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        log::error!("Usage: kernel <task_name> [args]");
        return;
    }

    let task_name = &args[1];
    let task_args: Vec<&str> = args[2..].iter().map(String::as_str).collect();

    match call_python_kernel_task(task_name, &task_args) {
        Ok(result) => log::info!("Result from Python: {}", result),
        Err(e) => log::error!("An error occurred: {:?}", e),
    }
}
