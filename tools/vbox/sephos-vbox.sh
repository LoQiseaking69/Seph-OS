#!/usr/bin/env bash
# SephOS VirtualBox verification harness (Linux/macOS hosts; Windows: SephOS-VBox.ps1).
#
#   sephos-vbox.sh inspect
#   sephos-vbox.sh run  --track a|b --iso PATH [--vm NAME] [--firmware bios|efi] [--timeout SECS] [--gui]
#   sephos-vbox.sh restore --vm NAME
#
# Only VMs whose names start with "SephOS-" are created, modified, snapshotted, started or
# powered off; anything else on the host is left untouched. `run` reuses the VM if it exists,
# otherwise creates it, takes a clean "baseline" snapshot before the first boot, restores that
# snapshot before every run, attaches the ISO, boots with COM1 logged to a file, waits for the
# track's marker on the serial log, takes a screenshot, powers off and writes results to
# build/vbox/<vm>/<timestamp>/.
set -euo pipefail
VBM="${VBOXMANAGE:-VBoxManage}"
here="$(cd "$(dirname "$0")/../.." && pwd)"

die() { echo "sephos-vbox: $*" >&2; exit 2; }
guard() { [[ "$1" == SephOS-* ]] || die "refusing to touch VM '$1': harness VMs must be named SephOS-*"; }
# Capture output before matching: `VBoxManage ... | grep -q` under pipefail fails when grep
# exits early and VBoxManage gets SIGPIPE.
vm_exists() { local l; l="$("$VBM" list vms)"; grep -q "^\"$1\" " <<<"$l"; }
vm_running() { local l; l="$("$VBM" list runningvms)"; grep -q "^\"$1\" " <<<"$l"; }
has_snapshot() { local l; l="$("$VBM" snapshot "$1" list --machinereadable 2>/dev/null || true)"; grep -q "=\"$2\"$" <<<"$l"; }

inspect() {
  echo "== VBoxManage --version"; "$VBM" --version
  echo "== list vms"; "$VBM" list vms
  echo "== list runningvms"; "$VBM" list runningvms
  "$VBM" list vms | sed -n 's/^"\(SephOS-[^"]*\)".*/\1/p' | while read -r vm; do
    echo "== showvminfo $vm"; "$VBM" showvminfo "$vm" --machinereadable | grep -E '^(name|ostype|memory|cpus|firmware|VMState|uart1|uartmode1|SATA)' || true
  done
}

create_vm() {
  local vm="$1" track="$2" fw="$3"
  local os=Other_64 mem=256 cpus=1
  [[ "$track" == a ]] && { os=Ubuntu_64; mem=3072; cpus=2; }
  "$VBM" createvm --name "$vm" --ostype "$os" --register
  "$VBM" modifyvm "$vm" --memory "$mem" --cpus "$cpus" --firmware "$fw" --ioapic on \
      --graphicscontroller vmsvga --vram 32 --audio-driver none --usb off \
      --nic1 nat --boot1 dvd --boot2 disk --boot3 none --boot4 none
  "$VBM" storagectl "$vm" --name SATA --add sata --controller IntelAhci --portcount 2
  "$VBM" storageattach "$vm" --storagectl SATA --port 1 --device 0 --type dvddrive --medium emptydrive
}

run() {
  local track="" iso="" vm="" fw=bios timeout=900 gui=0
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --track) track="$2"; shift 2 ;;
      --iso) iso="$2"; shift 2 ;;
      --vm) vm="$2"; shift 2 ;;
      --firmware) fw="$2"; shift 2 ;;
      --timeout) timeout="$2"; shift 2 ;;
      --gui) gui=1; shift ;;
      *) die "unknown option $1" ;;
    esac
  done
  [[ "$track" == a || "$track" == b ]] || die "--track a|b required"
  [[ -f "$iso" ]] || die "--iso must name an existing ISO"
  [[ "$fw" == bios || "$fw" == efi ]] || die "--firmware bios|efi"
  vm="${vm:-SephOS-Track$(echo "$track" | tr ab AB)-Test}"
  guard "$vm"
  local marker_ok="SEPHOS-TRACKB-BOOT-OK" marker_fail="SEPHOS-TRACKB-BOOT-FAILED|KERNEL PANIC"
  [[ "$track" == a ]] && { marker_ok="SEPHOS-TRACKA-SELFTEST-PASS"; marker_fail="SEPHOS-TRACKA-SELFTEST-FAIL|Kernel panic"; }

  local ts; ts="$(date -u +%Y%m%dT%H%M%SZ)"
  local out="$here/build/vbox/$vm/$ts"; mkdir -p "$out"
  local serial="$out/serial.log" iso_abs; iso_abs="$(cd "$(dirname "$iso")" && pwd)/$(basename "$iso")"
  {
    echo "vm=$vm track=$track firmware=$fw iso=$iso_abs"
    command -v sha256sum >/dev/null && sha256sum "$iso_abs"
    "$VBM" --version
  } > "$out/run.txt"

  vm_running "$vm" && die "$vm is running; power it off first"
  if ! vm_exists "$vm"; then
    create_vm "$vm" "$track" "$fw"
  fi
  if ! has_snapshot "$vm" baseline; then
    "$VBM" snapshot "$vm" take baseline --description "SephOS harness: clean VM, no ISO booted yet"
  else
    "$VBM" snapshot "$vm" restore baseline
  fi
  "$VBM" modifyvm "$vm" --firmware "$fw" --uart1 0x3F8 4 --uartmode1 file "$serial"
  "$VBM" storageattach "$vm" --storagectl SATA --port 1 --device 0 --type dvddrive --medium "$iso_abs"
  "$VBM" showvminfo "$vm" --machinereadable > "$out/vminfo.txt"

  local type=headless; [[ $gui -eq 1 ]] && type=gui
  "$VBM" startvm "$vm" --type "$type"
  local result=TIMEOUT deadline=$((SECONDS + timeout))
  while (( SECONDS < deadline )); do
    if [[ -f "$serial" ]] && grep -aqE "$marker_ok" "$serial"; then result=PASS; break; fi
    if [[ -f "$serial" ]] && grep -aqE "$marker_fail" "$serial"; then result=FAIL; break; fi
    sleep 2
  done
  "$VBM" controlvm "$vm" screenshotpng "$out/screen.png" || true
  if [[ "$track" == a ]]; then
    "$VBM" controlvm "$vm" acpipowerbutton || true
    for _ in $(seq 1 30); do vm_running "$vm" || break; sleep 2; done
  fi
  vm_running "$vm" && "$VBM" controlvm "$vm" poweroff || true
  "$VBM" storageattach "$vm" --storagectl SATA --port 1 --device 0 --type dvddrive --medium emptydrive || true
  echo "result=$result" >> "$out/run.txt"
  echo "$result $vm (track $track, $fw) — logs in $out"
  [[ "$result" == PASS ]]
}

restore() {
  [[ "${1:-}" == --vm ]] || die "restore --vm NAME"
  guard "$2"
  vm_running "$2" && "$VBM" controlvm "$2" poweroff
  "$VBM" snapshot "$2" restore baseline
}

cmd="${1:-}"; shift || true
case "$cmd" in
  inspect) inspect ;;
  run) run "$@" ;;
  restore) restore "$@" ;;
  *) sed -n '2,16p' "$0"; exit 2 ;;
esac
