"""SephOS operator CLI.

Repairs relative to the original prototype:

* The CLI no longer dlopen()s ``sephoslib.so`` at import time for four C symbols that no Rust
  code ever exported; importing the module could only crash. The Rust services are reached
  through the PyO3 extension ``sephos_kernel`` (src/rust/Kernel/Kernel.rs) when it is built,
  and the CLI reports clearly when it is not.
* ``kernel`` was referenced by every command but never created; it is now created lazily.
* System actions (shutdown, network restart, time sync) go through systemd on Track A and are
  refused elsewhere instead of pretending to succeed. They require ``--yes``.
* ``sephos tulpa ...`` runs the Tulpa toolchain through the SephOS broker (sephos-tulpa).
"""

import json
import logging
import os
import shutil
import subprocess
from datetime import datetime, timezone
from typing import Any, Callable, Dict, List, Optional

log = logging.getLogger("sephos")

BROKER_ENV = "SEPHOS_TULPA_BROKER"


def _load_native() -> Optional[Any]:
    try:
        import sephos_kernel  # type: ignore[import-not-found]
    except ImportError:
        return None
    return sephos_kernel


class SephOSKernel:
    """High-level facade over the Rust services and the host system."""

    def __init__(self, config: Optional[Dict[str, Any]] = None,
                 runner: Callable[..., subprocess.CompletedProcess] = subprocess.run) -> None:
        self.status = "Ready"
        self.config = config if config is not None else self.load_config()
        self._run = runner
        native = _load_native()
        root = self.config.get("file_root", os.getcwd())
        self.native = native.Kernel(root) if native is not None else None
        log.info("SephOS kernel facade initialised (native=%s)", self.native is not None)

    # ------------------------------------------------------------------ status/config
    @staticmethod
    def load_config() -> Dict[str, Any]:
        path = os.getenv("SEPHOS_CONFIG_PATH", "./config.json")
        if os.path.exists(path):
            with open(path, "r", encoding="utf-8") as f:
                data = json.load(f)
            if not isinstance(data, dict):
                raise ValueError(f"{path}: configuration must be a JSON object")
            return data
        log.warning("config file not found, using defaults")
        return {}

    def get_status(self) -> str:
        return json.dumps({
            "status": self.status,
            "time": datetime.now(timezone.utc).isoformat(),
            "native_services": self.native is not None,
            "systemd": self.has_systemd(),
            "tulpa_broker": self.broker_path(),
        })

    def execute_task(self, task_name: str, *args: Any, **kwargs: Any) -> str:
        method = getattr(self, "task_" + task_name.lower().replace(" ", "_"), None)
        if method is None:
            return json.dumps({"error": f"unknown task '{task_name}'"})
        try:
            return method(*args, **kwargs)
        except Exception as e:  # report, do not crash the operator console
            log.error("task %s failed: %s", task_name, e)
            return json.dumps({"error": str(e)})

    # ------------------------------------------------------------------ host actions
    @staticmethod
    def has_systemd() -> bool:
        return os.path.isdir("/run/systemd/system") and shutil.which("systemctl") is not None

    def _system(self, argv: List[str], confirm: bool) -> str:
        if not confirm:
            return f"refused: '{' '.join(argv)}' changes the running system; pass --yes"
        if not self.has_systemd():
            return "unsupported: this action needs a systemd-based SephOS (Track A) host"
        r = self._run(argv, capture_output=True, text=True)
        return "ok" if r.returncode == 0 else f"failed ({r.returncode}): {r.stderr.strip()}"

    def task_shutdown_system(self, confirm: bool = False) -> str:
        return self._system(["systemctl", "poweroff"], confirm)

    def task_restart_network(self, confirm: bool = False) -> str:
        return self._system(["systemctl", "restart", "NetworkManager.service"], confirm)

    def task_update_system_time(self, confirm: bool = False) -> str:
        return self._system(["timedatectl", "set-ntp", "true"], confirm)

    # ------------------------------------------------------------------ Tulpa
    @staticmethod
    def broker_path() -> Optional[str]:
        return os.environ.get(BROKER_ENV) or shutil.which("sephos-tulpa")

    def tulpa(self, args: List[str], principal: str = "user") -> int:
        broker = self.broker_path()
        if broker is None:
            raise FileNotFoundError("sephos-tulpa broker not found (install it or set SEPHOS_TULPA_BROKER)")
        return self._run([broker, "run", "--as", principal, "--", *args]).returncode


# ---------------------------------------------------------------------- CLI
_kernel: Optional[SephOSKernel] = None


def kernel() -> SephOSKernel:
    global _kernel
    if _kernel is None:
        _kernel = SephOSKernel()
    return _kernel


def build_app():
    import typer

    app = typer.Typer(help="SephOS operator CLI", no_args_is_help=True)
    tulpa_app = typer.Typer(help="Tulpa toolchain through the SephOS broker")
    app.add_typer(tulpa_app, name="tulpa")

    @app.command()
    def status() -> None:
        """Show SephOS status as JSON."""
        typer.echo(kernel().get_status())

    @app.command("shutdown-system")
    def shutdown_system(yes: bool = typer.Option(False, "--yes")) -> None:
        typer.echo(kernel().task_shutdown_system(confirm=yes))

    @app.command("restart-network")
    def restart_network(yes: bool = typer.Option(False, "--yes")) -> None:
        typer.echo(kernel().task_restart_network(confirm=yes))

    @app.command("update-system-time")
    def update_system_time(yes: bool = typer.Option(False, "--yes")) -> None:
        typer.echo(kernel().task_update_system_time(confirm=yes))

    @tulpa_app.command("run", context_settings={"allow_extra_args": True, "ignore_unknown_options": True})
    def tulpa_run(ctx: typer.Context, principal: str = typer.Option("user", "--as")) -> None:
        """Run `tulpa <args>` under policy, e.g. `sephos tulpa run main.rav`."""
        raise typer.Exit(kernel().tulpa(list(ctx.args), principal))

    @tulpa_app.command("doctor")
    def tulpa_doctor() -> None:
        broker = SephOSKernel.broker_path()
        if broker is None:
            typer.echo("sephos-tulpa broker not found")
            raise typer.Exit(69)
        raise typer.Exit(subprocess.run([broker, "doctor"]).returncode)

    return app


def main() -> None:
    logging.basicConfig(level=logging.INFO, format="%(asctime)s - %(levelname)s - %(message)s")
    build_app()()


if __name__ == "__main__":
    main()
