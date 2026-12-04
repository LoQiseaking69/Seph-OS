import json
import subprocess

from sephos.core import SephOS


class FakeRun:
    def __init__(self, code=0):
        self.calls = []
        self.code = code

    def __call__(self, argv, **kw):
        self.calls.append(argv)
        return subprocess.CompletedProcess(argv, self.code, "", "")


def test_import_does_not_require_native_library():
    k = SephOS.SephOSKernel(config={}, runner=FakeRun())
    s = json.loads(k.get_status())
    assert s["status"] == "Ready" and "native_services" in s


def test_system_actions_need_confirmation(monkeypatch):
    run = FakeRun()
    k = SephOS.SephOSKernel(config={}, runner=run)
    assert k.task_shutdown_system().startswith("refused")
    monkeypatch.setattr(SephOS.SephOSKernel, "has_systemd", staticmethod(lambda: False))
    assert k.task_shutdown_system(confirm=True).startswith("unsupported")
    monkeypatch.setattr(SephOS.SephOSKernel, "has_systemd", staticmethod(lambda: True))
    assert k.task_restart_network(confirm=True) == "ok"
    assert run.calls == [["systemctl", "restart", "NetworkManager.service"]]


def test_unknown_task_is_an_error():
    k = SephOS.SephOSKernel(config={}, runner=FakeRun())
    assert "unknown task" in k.execute_task("format disk")


def test_tulpa_goes_through_the_broker(monkeypatch):
    run = FakeRun(code=77)
    monkeypatch.setenv("SEPHOS_TULPA_BROKER", "/usr/bin/sephos-tulpa")
    k = SephOS.SephOSKernel(config={}, runner=run)
    assert k.tulpa(["--hw", "main.rav"], principal="ai-agent") == 77
    assert run.calls == [["/usr/bin/sephos-tulpa", "run", "--as", "ai-agent", "--", "--hw", "main.rav"]]


def test_cli_status_command():
    from typer.testing import CliRunner

    r = CliRunner().invoke(SephOS.build_app(), ["status"])
    assert r.exit_code == 0 and json.loads(r.output)["status"] == "Ready"
