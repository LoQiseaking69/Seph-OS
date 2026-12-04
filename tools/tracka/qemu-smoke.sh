#!/usr/bin/env bash
# Boot a Track A self-test ISO in QEMU and wait for SEPHOS-TRACKA-SELFTEST-PASS on the serial
# console. Uses KVM when /dev/kvm is available, otherwise TCG (slow: allow up to ~40 minutes).
#   tools/tracka/qemu-smoke.sh build/tracka/sephos-tracka.iso [logdir] [timeout-secs]
set -euo pipefail
iso="$1"; logdir="${2:-$(dirname "$iso")/logs}"; limit="${3:-2400}"
mkdir -p "$logdir"; log="$logdir/serial-tracka.log"; rm -f "$log"
accel=(-accel tcg); [[ -w /dev/kvm ]] && accel=(-accel kvm -cpu host)
qemu-system-x86_64 "${accel[@]}" -m 3072 -smp 2 -display none -monitor none -no-reboot \
  -serial "file:$log" -cdrom "$iso" -nic user,model=virtio-net-pci &
pid=$!
trap 'kill $pid 2>/dev/null || true' EXIT
start=$SECONDS; result=TIMEOUT
while (( SECONDS - start < limit )); do
  kill -0 $pid 2>/dev/null || { result=EXITED; break; }
  if grep -aq "SEPHOS-TRACKA-SELFTEST-PASS" "$log" 2>/dev/null; then result=PASS; break; fi
  if grep -aq "SEPHOS-TRACKA-SELFTEST-FAIL\|Kernel panic" "$log" 2>/dev/null; then result=FAIL; break; fi
  sleep 5
done
echo "Track A QEMU self-test: $result after $((SECONDS - start))s (${accel[*]})"
grep -a "sephos-selftest:\|SEPHOS-TRACKA" "$log" | sed 's/^/    /' || true
[[ "$result" == PASS ]]
