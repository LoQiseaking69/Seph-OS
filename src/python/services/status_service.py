"""Loopback status service used by the operations console (src/python/ui/UI.py).

The UI called /status, /memory_usage, /read_file and /restart_services, none of which existed.
This implements them with the standard library only:

* binds to 127.0.0.1 only;
* read-only endpoints are unauthenticated; /restart_services requires the per-boot token
  (``X-SephOS-Token``) stored in a 0600 file, compared in constant time;
* /read_file is confined to one root directory (no absolute paths, ``..`` or symlink escapes)
  and capped in size.
"""

from __future__ import annotations

import hmac
import json
import os
import secrets
import subprocess
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Callable, Dict, Optional, Tuple
from urllib.parse import parse_qs, urlparse

MAX_READ = 64 * 1024


def meminfo(path: str = "/proc/meminfo") -> Dict[str, int]:
    values: Dict[str, int] = {}
    try:
        with open(path, "r", encoding="ascii") as f:
            for line in f:
                k, _, rest = line.partition(":")
                values[k] = int(rest.split()[0])
    except (OSError, ValueError, IndexError):
        return {"total": 0, "used": 0}
    total = values.get("MemTotal", 0)
    avail = values.get("MemAvailable", values.get("MemFree", 0))
    return {"total": total, "used": total - avail}


def confined(root: Path, rel: str) -> Path:
    if not rel or "\0" in rel or os.path.isabs(rel) or ".." in Path(rel).parts:
        raise PermissionError("path escapes the service root")
    p = (root / rel).resolve()
    if not p.is_relative_to(root.resolve()):
        raise PermissionError("path resolves outside the service root")
    return p


def make_token(path: Path) -> str:
    token = secrets.token_hex(32)
    path.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write(token)
    return token


def make_handler(root: Path, token: str, restart: Callable[[], Tuple[bool, str]]):
    class Handler(BaseHTTPRequestHandler):
        server_version = "SephOSStatus/0.2"

        def log_message(self, fmt, *args):  # quiet by default
            pass

        def _send(self, code: int, body, ctype: str = "application/json") -> None:
            data = (json.dumps(body) if ctype == "application/json" else body).encode()
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self) -> None:
            u = urlparse(self.path)
            if u.path == "/status":
                self._send(200, {"status": "Ready", "pid": os.getpid()})
            elif u.path == "/memory_usage":
                self._send(200, meminfo())
            elif u.path == "/read_file":
                rel = parse_qs(u.query).get("path", [""])[0]
                try:
                    p = confined(root, rel)
                    with open(p, "rb") as f:
                        data = f.read(MAX_READ + 1)
                    if len(data) > MAX_READ:
                        self._send(413, {"error": "file too large"})
                    else:
                        self._send(200, data.decode("utf-8", "replace"), "text/plain; charset=utf-8")
                except PermissionError as e:
                    self._send(403, {"error": str(e)})
                except FileNotFoundError:
                    self._send(404, {"error": "not found"})
                except IsADirectoryError:
                    self._send(400, {"error": "is a directory"})
            else:
                self._send(404, {"error": "unknown endpoint"})

        def do_POST(self) -> None:
            if urlparse(self.path).path != "/restart_services":
                self._send(404, {"error": "unknown endpoint"})
                return
            given = self.headers.get("X-SephOS-Token", "")
            if not hmac.compare_digest(given.encode(), token.encode()):
                self._send(403, {"error": "missing or invalid token"})
                return
            ok, msg = restart()
            self._send(200 if ok else 500, {"result": msg})

    return Handler


def default_restart() -> Tuple[bool, str]:
    r = subprocess.run(["systemctl", "restart", "sephos-services.target"], capture_output=True, text=True)
    return r.returncode == 0, (r.stderr.strip() or "restarted")


def serve(root: Path, port: int = 3000, token_file: Path = Path("/run/sephos/status.token"),
          restart: Callable[[], Tuple[bool, str]] = default_restart,
          token: Optional[str] = None) -> ThreadingHTTPServer:
    tok = token if token is not None else make_token(token_file)
    return ThreadingHTTPServer(("127.0.0.1", port), make_handler(root, tok, restart))


if __name__ == "__main__":
    import argparse

    ap = argparse.ArgumentParser(description="SephOS loopback status service")
    ap.add_argument("--root", default=os.getcwd())
    ap.add_argument("--port", type=int, default=3000)
    ap.add_argument("--token-file", default=os.environ.get("SEPHOS_STATUS_TOKEN_FILE", "/run/sephos/status.token"))
    a = ap.parse_args()
    srv = serve(Path(a.root), a.port, Path(a.token_file))
    print(f"listening on 127.0.0.1:{a.port}, root {a.root}")
    srv.serve_forever()
