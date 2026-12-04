"""Drive tools/vbox/sephos-vbox.sh against a fake VBoxManage that records every call."""

import os
import stat
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "tools/vbox/sephos-vbox.sh"

FAKE = r"""#!/usr/bin/env bash
state="$FAKE_STATE"
echo "$*" >> "$state/calls"
case "$1" in
  --version) echo 7.1.4r165100 ;;
  list)
    if [[ "$2" == vms ]]; then cat "$state/vms" 2>/dev/null; echo '"Other-Unrelated-VM" {1111}'; fi
    if [[ "$2" == runningvms ]]; then cat "$state/running" 2>/dev/null; fi ;;
  createvm) echo "\"$3\" {2222}" >> "$state/vms" ;;
  snapshot)
    if [[ "$3" == list ]]; then cat "$state/snaps" 2>/dev/null || exit 1; fi
    if [[ "$3" == take ]]; then echo "SnapshotName=\"$4\"" >> "$state/snaps"; fi ;;
  modifyvm)
    for ((i=1;i<=$#;i++)); do if [[ "${!i}" == --uartmode1 ]]; then j=$((i+2)); echo "${!j}" > "$state/uart"; fi; done ;;
  startvm)
    echo "\"$2\" {2222}" > "$state/running"
    printf 'SephOS Track B kernel\n%s\n' "$FAKE_MARKER" > "$(cat "$state/uart")" ;;
  controlvm)
    if [[ "$3" == poweroff || "$3" == acpipowerbutton ]]; then : > "$state/running"; fi
    if [[ "$3" == screenshotpng ]]; then echo png > "$4"; fi ;;
esac
exit 0
"""


@pytest.fixture
def fake(tmp_path):
    state = tmp_path / "state"
    state.mkdir()
    vbm = tmp_path / "VBoxManage"
    vbm.write_text(FAKE)
    vbm.chmod(vbm.stat().st_mode | stat.S_IEXEC)
    iso = tmp_path / "k.iso"
    iso.write_bytes(b"iso")
    return state, vbm, iso


def run(fake, *args, marker="SEPHOS-TRACKB-BOOT-OK"):
    state, vbm, _ = fake
    env = dict(os.environ, VBOXMANAGE=str(vbm), FAKE_STATE=str(state), FAKE_MARKER=marker)
    return subprocess.run(["bash", str(SCRIPT), *args], capture_output=True, text=True, env=env, timeout=60)


def calls(fake):
    return (fake[0] / "calls").read_text().splitlines()


def test_track_b_run_creates_snapshots_boots_and_powers_off(fake):
    r = run(fake, "run", "--track", "b", "--iso", str(fake[2]), "--timeout", "20")
    assert r.returncode == 0, r.stdout + r.stderr
    assert "PASS SephOS-TrackB-Test" in r.stdout
    c = calls(fake)
    order = [next(i for i, x in enumerate(c) if x.startswith(p)) for p in
             ("createvm --name SephOS-TrackB-Test", "snapshot SephOS-TrackB-Test take baseline",
              "modifyvm SephOS-TrackB-Test --firmware bios --uart1 0x3F8 4 --uartmode1 file",
              "startvm SephOS-TrackB-Test --type headless", "controlvm SephOS-TrackB-Test screenshotpng",
              "controlvm SephOS-TrackB-Test poweroff")]
    assert order == sorted(order)
    assert not any("Other-Unrelated-VM" in x for x in c if not x.startswith("list"))


def test_second_run_restores_baseline_and_reports_failure(fake):
    assert run(fake, "run", "--track", "b", "--iso", str(fake[2]), "--timeout", "20").returncode == 0
    r = run(fake, "run", "--track", "b", "--iso", str(fake[2]), "--timeout", "20", marker="SEPHOS-TRACKB-BOOT-FAILED")
    assert r.returncode != 0 and "FAIL" in r.stdout
    assert "snapshot SephOS-TrackB-Test restore baseline" in calls(fake)
    assert sum(1 for x in calls(fake) if x.startswith("createvm")) == 1


def test_refuses_unrelated_vms(fake):
    r = run(fake, "run", "--track", "b", "--iso", str(fake[2]), "--vm", "Other-Unrelated-VM")
    assert r.returncode == 2 and "refusing" in r.stderr
    r = run(fake, "restore", "--vm", "Production")
    assert r.returncode == 2


def test_inspect_lists_without_changes(fake):
    r = run(fake, "inspect")
    assert r.returncode == 0 and "7.1.4" in r.stdout
    assert all(x.split()[0] in ("--version", "list") for x in calls(fake))
