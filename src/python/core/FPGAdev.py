"""Vivado / Cocotb automation for the SephOS FPGA workspace.

Repairs relative to the original prototype: the bitstream command interpolated nothing (it
contained a literal ``{self.project_name}``), paths were unquoted in TCL, the part was hardcoded
and unused heavy imports (myhdl, pyverilog, cocotb) made the module unimportable on machines
without them. Board profiles now select the part; vendor tools stay optional.
"""

from __future__ import annotations

import logging
import re
import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Sequence

log = logging.getLogger("sephos.fpga")


@dataclass(frozen=True)
class BoardProfile:
    name: str
    part: str
    language: str = "VHDL"


BOARDS: Dict[str, BoardProfile] = {
    "zedboard": BoardProfile("zedboard", "xc7z020clg484-1"),
    "zybo-z7-20": BoardProfile("zybo-z7-20", "xc7z020clg400-1"),
    "pynq-z2": BoardProfile("pynq-z2", "xc7z020clg400-1"),
}

_IDENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")


def tcl_quote(value: str) -> str:
    """Brace-quote a TCL word; reject characters that could break out of the braces."""
    if any(c in value for c in "{}\\\n\r"):
        raise ValueError(f"unsafe characters for TCL: {value!r}")
    return "{" + value + "}"


class FPGADeveloper:
    def __init__(self, project_name: str, project_dir: str | Path, sources: Sequence[str | Path],
                 board: str = "zedboard", jobs: int = 8) -> None:
        if not _IDENT.match(project_name):
            raise ValueError(f"project name must be an identifier: {project_name!r}")
        if board not in BOARDS:
            raise ValueError(f"unknown board {board!r}; known: {', '.join(sorted(BOARDS))}")
        if not sources:
            raise ValueError("at least one HDL source is required")
        self.project_name = project_name
        self.project_dir = Path(project_dir)
        self.sources = [Path(s) for s in sources]
        self.board = BOARDS[board]
        self.jobs = max(1, int(jobs))
        self.tcl_script_path = self.project_dir / f"{project_name}.tcl"

    def vivado_tcl(self, top_module: str) -> str:
        if not _IDENT.match(top_module):
            raise ValueError(f"top module must be an identifier: {top_module!r}")
        bit = self.project_dir / f"{self.project_name}.bit"
        lines: List[str] = [
            f"create_project -force {self.project_name} {tcl_quote(str(self.project_dir))} -part {self.board.part}",
            f"set_property target_language {self.board.language} [current_project]",
            *[f"add_files {tcl_quote(str(s))}" for s in self.sources],
            f"set_property top {top_module} [current_fileset]",
            f"launch_runs synth_1 -jobs {self.jobs}",
            "wait_on_run synth_1",
            f"launch_runs impl_1 -to_step write_bitstream -jobs {self.jobs}",
            "wait_on_run impl_1",
            'if {[get_property PROGRESS [get_runs impl_1]] != "100%"} { error "implementation failed" }',
            "open_run impl_1",
            f"write_bitstream -force -bin_file {tcl_quote(str(bit))}",
            "exit",
        ]
        return "\n".join(lines) + "\n"

    def generate_vivado_tcl_script(self, top_module: str) -> Path:
        self.project_dir.mkdir(parents=True, exist_ok=True)
        self.tcl_script_path.write_text(self.vivado_tcl(top_module), encoding="utf-8")
        log.info("TCL script generated at %s", self.tcl_script_path)
        return self.tcl_script_path

    def run_vivado_script(self) -> bool:
        vivado = shutil.which("vivado")
        if vivado is None:
            log.error("Vivado not found on PATH; install Vivado or source settings64.sh")
            return False
        r = subprocess.run([vivado, "-mode", "batch", "-source", str(self.tcl_script_path)], cwd=self.project_dir)
        bit = self.project_dir / f"{self.project_name}.bit"
        if r.returncode != 0 or not bit.exists():
            log.error("Vivado run failed (exit %s, bitstream present: %s)", r.returncode, bit.exists())
            return False
        return True

    def verify_design_with_cocotb(self, test_module: str, simulator: str = "questa",
                                  test_dir: str | Path | None = None) -> bool:
        if shutil.which("make") is None:
            log.error("make not found")
            return False
        r = subprocess.run(["make", f"SIM={simulator}", f"MODULE={test_module}"], cwd=test_dir or self.project_dir)
        return r.returncode == 0
