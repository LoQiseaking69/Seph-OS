import logging
from pathlib import Path
import subprocess
from myhdl import *
import cocotb
from pyverilog.vparser.parser import parse
from pyverilog.ast_code_generator.codegen import ASTCodeGenerator

logging.basicConfig(level=logging.INFO, format='%(asctime)s - %(levelname)s - %(message)s')

class FPGADeveloper:
    def __init__(self, project_name, project_dir, vhdl_files):
        self.project_name = project_name
        self.project_dir = Path(project_dir)
        self.vhdl_files = vhdl_files
        self.tcl_script_path = self.project_dir / f"{self.project_name}.tcl"

    def generate_vivado_tcl_script(self, top_module):
        """
        Generate a TCL script for creating a Vivado project, synthesizing it, and generating the programming file.
        """
        tcl_commands = [
            f"create_project {self.project_name} {self.project_dir} -part xc7z020clg484-1",
            "set_property target_language VHDL [current_project]",
            *[f"add_files {file}" for file in self.vhdl_files],
            f"set_property top {top_module} [current_fileset]",
            "launch_runs synth_1 -jobs 8",
            "wait_on_run synth_1",
            "launch_runs impl_1 -jobs 8",
            "wait_on_run impl_1",
            "write_bitstream -force -bin_file {self.project_name}.bit",
            "exit"
        ]
        with self.tcl_script_path.open('w') as script_file:
            script_file.write("\n".join(tcl_commands))
        logging.info(f"TCL script generated at: {self.tcl_script_path}")

    def run_vivado_script(self):
        """
        Execute a Vivado TCL script using the Vivado command line in batch mode.
        """
        try:
            logging.info(f"Executing Vivado script at: {self.tcl_script_path}")
            subprocess.run(["vivado", "-mode", "batch", "-source", str(self.tcl_script_path)], check=True)
            logging.info("Vivado script executed successfully.")
            return True
        except subprocess.CalledProcessError as e:
            logging.error(f"Vivado script execution failed: {e}")
        except FileNotFoundError:
            logging.error("Vivado executable not found. Ensure Vivado is properly installed and in PATH.")
        return False

    def verify_design_with_cocotb(self, test_module):
        """
        Use Cocotb for simulating and verifying VHDL or Verilog designs.
        """
        # Assuming cocotb and simulator are setup correctly in the environment
        try:
            subprocess.run(["make", f"SIM=questa", f"MODULE={test_module}"], check=True)
            logging.info("Cocotb verification completed successfully.")
            return True
        except subprocess.CalledProcessError as e:
            logging.error(f"Cocotb verification failed: {e}")
        return False

# Example usage
if __name__ == "__main__":
    fpga_dev = FPGADeveloper("SephOS_FPGA_Project", "/path/to/fpga_projects", ["/path/to/design1.vhdl", "/path/to/design2.vhdl"])
    fpga_dev.generate_vivado_tcl_script("main_module")
    if fpga_dev.run_vivado_script():
        logging.info("FPGA programming completed successfully.")
    else:
        logging.error("Failed to program FPGA.")

    # Example Cocotb test module name
    if fpga_dev.verify_design_with_cocotb("test_main_module"):
        logging.info("Design verification successful.")
    else:
        logging.error("Design verification failed.")
