import json
import logging
import os
import subprocess
from datetime import datetime
from typer import Typer, echo
from cffi import FFI  # Using CFFI to interface with Rust

app = Typer()

# Configure logging
logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')

ffi = FFI()

# Define Rust functions in the shared library
ffi.cdef("""
void initialize_hardware_interfaces();
void perform_system_shutdown();
int update_system_time();
void restart_network_service();
""")

# Load the shared library with Rust functions
rust_lib = ffi.dlopen("sephoslib.so")

class SephOSKernel:
    def __init__(self):
        self.status = "Ready"
        self.config = self.load_config()
        rust_lib.initialize_hardware_interfaces()  # Initialize hardware interfaces
        logging.info("SephOS Kernel Initialized")

    def get_status(self):
        logging.info("Status request received")
        return json.dumps({"status": self.status, "time": datetime.now().isoformat()})

    def execute_task(self, task_name, *args, **kwargs):
        method_name = f'task_{task_name.lower().replace(" ", "_")}'
        task_method = getattr(self, method_name, self.unknown_task)
        try:
            return task_method(*args, **kwargs)
        except Exception as e:
            logging.error(f"Error executing task '{task_name}': {e}")
            return json.dumps({"error": str(e)})

    def load_config(self):
        config_path = os.getenv('SEPHOS_CONFIG_PATH', './config.json')
        if os.path.exists(config_path):
            with open(config_path, 'r') as config_file:
                return json.load(config_file)
        else:
            logging.warning("Config file not found, using default configuration.")
            return {}

    def unknown_task(self, *args, **kwargs):
        logging.warning("Unknown task requested")
        return "Unknown task."

    def task_shutdown_system(self):
        logging.info("Initiating system shutdown")
        rust_lib.perform_system_shutdown()
        return "System shutdown initiated."

    def task_update_system_time(self):
        logging.info("Updating system time")
        result = rust_lib.update_system_time()
        if result == 0:
            return "System time updated successfully."
        else:
            return "Failed to update system time."

    def task_restart_network(self):
        logging.info("Restarting network services")
        rust_lib.restart_network_service()
        return "Network services restarted successfully."

# Registering commands in the CLI app
@app.command()
def status():
    """Displays the current status of SephOS."""
    echo(kernel.get_status())

@app.command()
def shutdown_system():
    """Initiates a system shutdown."""
    echo(kernel.task_shutdown_system())

@app.command()
def update_system_time():
    """Updates the system time."""
    echo(kernel.task_update_system_time())

@app.command()
def restart_network():
    """Restarts network services."""
    echo(kernel.task_restart_network())

# Main entry point for the Typer application
def main():
    app()

if __name__ == "__main__":
    main()
