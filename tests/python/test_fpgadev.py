import pytest

from sephos.core.FPGAdev import BOARDS, FPGADeveloper, tcl_quote


def test_bitstream_name_is_interpolated(tmp_path):
    dev = FPGADeveloper("SephOS_FPGA", tmp_path, [tmp_path / "top.vhd"])
    tcl = dev.vivado_tcl("main_module")
    assert "{self.project_name}" not in tcl
    assert f"write_bitstream -force -bin_file {{{tmp_path / 'SephOS_FPGA.bit'}}}" in tcl
    assert f"-part {BOARDS['zedboard'].part}" in tcl
    assert "set_property top main_module" in tcl


def test_board_profiles_select_part(tmp_path):
    tcl = FPGADeveloper("p", tmp_path, ["a.vhd"], board="pynq-z2").vivado_tcl("top")
    assert "-part xc7z020clg400-1" in tcl
    with pytest.raises(ValueError):
        FPGADeveloper("p", tmp_path, ["a.vhd"], board="nonexistent")


def test_paths_with_spaces_are_quoted_and_injection_rejected(tmp_path):
    d = tmp_path / "my projects"
    tcl = FPGADeveloper("p", d, [d / "top level.vhd"]).vivado_tcl("top")
    assert f"add_files {{{d / 'top level.vhd'}}}" in tcl
    with pytest.raises(ValueError):
        tcl_quote("x} ; exec rm -rf / ;{")
    with pytest.raises(ValueError):
        FPGADeveloper("bad name", tmp_path, ["a.vhd"])
    with pytest.raises(ValueError):
        FPGADeveloper("p", tmp_path, ["a.vhd"]).vivado_tcl("top; exec")


def test_script_written_and_missing_vivado_reported(tmp_path, monkeypatch):
    dev = FPGADeveloper("p", tmp_path / "proj", ["a.vhd"])
    path = dev.generate_vivado_tcl_script("top")
    assert path.read_text().endswith("exit\n")
    monkeypatch.setenv("PATH", str(tmp_path))
    assert dev.run_vivado_script() is False
