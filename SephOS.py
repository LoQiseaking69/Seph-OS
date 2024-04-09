import logging
import sys
from datetime import datetime
import json
import os

class SephOSKernel:
    def __init__(self):
        self.status = "Ready"
        self.config = self.load_config()
        logging.info("SephOS Kernel Initialized")

    def get_status(self):
        logging.info("Status request received")
        return json.dumps({"status": self.status, "time": datetime.now().isoformat()})

    def execute_task(self, task_name, *args, **kwargs):
        try:
            method_name = f'task_{task_name.lower().replace(" ", "_")}'
            task_method = getattr(self, method_name, self.unknown_task)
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
            return {}

    def unknown_task(self, *args, **kwargs):
        logging.warning("Unknown task requested")
        return "Unknown task."

    def task_network_check(self):
        logging.info("Performing network check")
        # Simulated network check logic here
        return "Network check completed successfully."

    def task_system_update(self):
        logging.info("Performing system update")
        # Simulated system update logic here
        return "System updated successfully."

    def task_file_cleanup(self):
        logging.info("Performing file cleanup")
        # Simulated file cleanup logic here
        return "File cleanup completed successfully."

def perform_kernel_task(task_name, *args, **kwargs):
    kernel = SephOSKernel()
    return kernel.execute_task(task_name, *args, **kwargs)

if __name__ == "__main__":
    logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')
    args = sys.argv[1:]
    if not args:
        logging.error("No task specified. Exiting.")
        sys.exit(1)

    task_name = args[0]
    task_args = args[1:]
    result = perform_kernel_task(task_name, *task_args)
    print(result)
