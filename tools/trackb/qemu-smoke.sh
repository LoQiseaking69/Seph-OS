#!/usr/bin/env bash
# Boot the Track B ISO in QEMU (BIOS, and UEFI when OVMF is present) and require the
# SEPHOS-TRACKB-BOOT-OK marker on the serial console.
#   tools/trackb/qemu-smoke.sh build/trackb/sephos-trackb.iso [logdir]
set -euo pipefail
iso="$1"; logdir="${2:-$(dirname "$iso")}"
mkdir -p "$logdir"
run() {
  local name="$1"; shift
  local log="$logdir/serial-$name.log"
  rm -f "$log"
  timeout 60 qemu-system-x86_64 -m 256 -nographic -no-reboot -serial "file:$log" -monitor none \
      -display none -cdrom "$iso" "$@" &
  local pid=$!
  for _ in $(seq 1 120); do
    if grep -q "SEPHOS-TRACKB-BOOT-OK\|SEPHOS-TRACKB-BOOT-FAILED\|KERNEL PANIC" "$log" 2>/dev/null; then break; fi
    sleep 0.5
  done
  kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true
  if grep -q "SEPHOS-TRACKB-BOOT-OK" "$log"; then
    echo "PASS $name"; grep -aoE 'SephOS Track B kernel [0-9][^[:cntrl:]]*|early-init:[^[:cntrl:]]*|SEPHOS-TRACKB-BOOT-OK' "$log" | tr -d '\r' | sed 's/^/    /'
  else
    echo "FAIL $name"; tail -c 2000 "$log" || true; return 1
  fi
}
run bios
ovmf=""
for c in /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_CODE.fd /usr/share/ovmf/OVMF.fd; do
  [[ -f "$c" ]] && { ovmf="$c"; break; }
done
if [[ -n "$ovmf" ]]; then
  run uefi -drive "if=pflash,format=raw,readonly=on,file=$ovmf"
else
  echo "SKIP uefi (no OVMF firmware found)"
fi
