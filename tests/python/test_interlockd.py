import importlib.machinery
import importlib.util
import json
import subprocess
from pathlib import Path

PATH = Path(__file__).resolve().parents[2] / "os/track-a/overlay/usr/lib/sephos/sephos-interlockd"
loader = importlib.machinery.SourceFileLoader("sephos_interlockd", str(PATH))
spec = importlib.util.spec_from_loader("sephos_interlockd", loader)
d = importlib.util.module_from_spec(spec)
loader.exec_module(d)


def fake(stdout, code=0):
    return lambda argv, **kw: subprocess.CompletedProcess(argv, code, stdout, "")


GPIO = {"estop": {"type": "gpio", "chip": "/dev/gpiochip0", "line": 17}}


def test_operator_flag_required():
    assert d.compute_state(GPIO, None, False)[0] == "engaged"
    assert d.compute_state(GPIO, "disable", False)[0] == "engaged"
    assert d.compute_state(GPIO, "enable\n", False)[0] == "released"


def test_estop_states_fail_safe():
    assert d.compute_state(GPIO, "enable", True)[0] == "engaged"
    assert d.compute_state(GPIO, "enable", None)[0] == "engaged"
    assert d.compute_state({"estop": {"type": "none"}}, "enable", None)[0] == "engaged"
    assert d.compute_state({"estop": {"type": "none"}, "allow_without_estop": True}, "enable", None)[0] == "released"
    assert d.compute_state({"estop": {"type": "none"}, "allow_without_estop": "yes"}, "enable", None)[0] == "engaged"


def test_gpio_parsing():
    spec = GPIO["estop"]
    assert d.read_gpio(spec, fake('"17"=active\n')) is False  # circuit closed => not pressed
    assert d.read_gpio(spec, fake('"17"=inactive\n')) is True
    assert d.read_gpio(dict(spec, pressed_when_active=True), fake("1\n")) is True
    assert d.read_gpio(spec, fake("garbage")) is None
    assert d.read_gpio(spec, fake("", code=1)) is None


def test_tick_writes_heartbeat(tmp_path):
    op = tmp_path / "operator"
    state = tmp_path / "state"
    cfg = {"estop": {"type": "none"}, "allow_without_estop": True, "operator_file": str(op), "state_file": str(state)}
    cfgf = tmp_path / "c.json"
    cfgf.write_text(json.dumps(cfg))
    assert d.main(["--config", str(cfgf), "--once"]) == 0
    assert state.read_text().strip() == "engaged"
    op.write_text("enable")
    assert d.main(["--config", str(cfgf), "--once"]) == 0
    assert state.read_text().strip() == "released"


def test_invalid_config_holds_engaged(tmp_path):
    assert d.tick({"estop": {"type": "invalid"}, "operator_file": str(tmp_path / "x")})[0] == "engaged"
