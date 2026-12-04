import json
import threading
import urllib.error
import urllib.request
from urllib.parse import quote

import pytest

from sephos.services.status_service import confined, meminfo, serve


@pytest.fixture
def server(tmp_path):
    root = tmp_path / "root"
    root.mkdir()
    (root / "notes.txt").write_text("hello")
    (tmp_path / "secret.txt").write_text("nope")
    (root / "escape").symlink_to(tmp_path)
    calls = []
    srv = serve(root, port=0, token="t0ken", restart=lambda: (calls.append(1) or True, "restarted"))
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    yield f"http://127.0.0.1:{srv.server_address[1]}", calls
    srv.shutdown()


def get(url, **kw):
    try:
        with urllib.request.urlopen(urllib.request.Request(url, **kw), timeout=5) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def test_status_and_memory(server):
    base, _ = server
    code, body = get(base + "/status")
    assert code == 200 and json.loads(body)["status"] == "Ready"
    code, body = get(base + "/memory_usage")
    m = json.loads(body)
    assert code == 200 and set(m) == {"total", "used"}


def test_read_file_is_confined(server):
    base, _ = server
    assert get(base + "/read_file?path=notes.txt") == (200, "hello")
    for bad in ["../secret.txt", "/etc/passwd", "escape/secret.txt", ""]:
        assert get(base + "/read_file?path=" + quote(bad))[0] == 403, bad
    assert get(base + "/read_file?path=missing.txt")[0] == 404


def test_restart_requires_token(server):
    base, calls = server
    assert get(base + "/restart_services", method="POST")[0] == 403
    assert get(base + "/restart_services", method="POST", headers={"X-SephOS-Token": "wrong"})[0] == 403
    code, body = get(base + "/restart_services", method="POST", headers={"X-SephOS-Token": "t0ken"})
    assert code == 200 and json.loads(body)["result"] == "restarted" and calls == [1]


def test_meminfo_parser(tmp_path):
    f = tmp_path / "meminfo"
    f.write_text("MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 400 kB\n")
    assert meminfo(str(f)) == {"total": 1000, "used": 600}
    assert meminfo(str(tmp_path / "none")) == {"total": 0, "used": 0}


def test_confined_helper(tmp_path):
    assert confined(tmp_path, "a/b.txt") == (tmp_path / "a/b.txt").resolve()
    with pytest.raises(PermissionError):
        confined(tmp_path, "a/../../x")
