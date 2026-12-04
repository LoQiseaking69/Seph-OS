"""Expose src/python as the importable package `sephos` without installing it."""

import importlib.util
import sys
from pathlib import Path

SRC = Path(__file__).resolve().parents[2] / "src" / "python"

if "sephos" not in sys.modules:
    spec = importlib.util.spec_from_file_location("sephos", SRC / "__init__.py", submodule_search_locations=[str(SRC)])
    mod = importlib.util.module_from_spec(spec)
    sys.modules["sephos"] = mod
    spec.loader.exec_module(mod)
