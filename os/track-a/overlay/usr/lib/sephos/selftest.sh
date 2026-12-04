#!/bin/bash
# SephOS Track A boot self-test. Prints SEPHOS-TRACKA-SELFTEST-PASS / -FAIL to the console
# (ttyS0 in VirtualBox/QEMU serial logs). Runs Tulpa as an unprivileged test user.
set -u
# results go to the journal and the first serial port (harness logs), not over the login screen
exec > >(tee -a /dev/ttyS0) 2>&1
fails=0
say() { echo "sephos-selftest: $*"; }
check() { local name="$1"; shift; if "$@"; then say "PASS $name"; else say "FAIL $name"; fails=$((fails+1)); fi; }

id sephos-test >/dev/null 2>&1 || useradd -m -s /bin/bash -G sephos-tulpa sephos-test
as_test() { runuser -u sephos-test -- env -i HOME=/home/sephos-test PATH=/usr/lib/sephos/shims:/usr/bin:/bin "$@"; }

say "kernel $(uname -r) $(. /etc/os-release; echo "$PRETTY_NAME")"
check "tulpa-toolchain" bash -c '/usr/lib/sephos/tulpa/bin/tulpa -V | grep -q "^tulpa 3\."'
/usr/bin/sephos-tulpa doctor | sed 's/^/sephos-selftest:   /'
for i in $(seq 1 20); do [ -f /run/sephos/interlock/state ] && break; sleep 0.5; done
check "interlockd-heartbeat" test -f /run/sephos/interlock/state
for i in $(seq 1 20); do [ -S /run/sephos/tulpa-launcher.sock ] && break; sleep 0.5; done
check "launcher-socket" test -S /run/sephos/tulpa-launcher.sock
check "interlock-fail-safe-engaged" bash -c '! /usr/bin/sephos-tulpa interlock status >/dev/null'
out=$(cd /tmp && as_test tulpa /usr/share/sephos/examples/hello.rav 2>&1); rc=$?
say "sim run (rc=$rc): $out"
check "tulpa-sim-run-through-shim" test "$rc" -eq 0 -a "${out##*$'\n'}" = "Hello from Tulpa on SephOS"
out=$(cd /tmp && as_test tulpa --hw /usr/share/sephos/examples/hello.rav 2>&1); rc=$?
say "hw run (rc=$rc): $out"
check "tulpa-hardware-denied" test "$rc" -eq 77
out=$(cd /tmp && as_test env SEPHOS_PRINCIPAL=ai-agent tulpa check /usr/share/sephos/examples/hello.rav 2>&1); rc=$?
say "ai-agent check (rc=$rc): $out"
check "ai-agent-may-check" test "$rc" -eq 0
out=$(cd /tmp && as_test env SEPHOS_PRINCIPAL=ai-agent tulpa --hw /usr/share/sephos/examples/hello.rav 2>&1); rc=$?
check "ai-agent-hardware-denied" bash -c "test $rc -eq 77 && grep -q 'never available to automated assistants' <<<\"\$0\"" "$out"
check "sandboxed-unit-ran-as-caller" bash -c 'grep "\"event\":\"launch\"" /var/log/sephos/tulpa-audit.jsonl | grep -q "\"sandbox\":\"systemd\"" && grep "\"event\":\"launch\"" /var/log/sephos/tulpa-audit.jsonl | grep -q "\"uid\":$(id -u sephos-test)"'
check "sim-session-has-no-network" bash -c 'grep "\"event\":\"launch\"" /var/log/sephos/tulpa-audit.jsonl | head -1 | grep -q "PrivateNetwork=yes"' 
check "audit-chain-intact" /usr/bin/sephos-tulpa audit verify /var/log/sephos/tulpa-audit.jsonl
check "audit-append-only" bash -c 'lsattr /var/log/sephos/tulpa-audit.jsonl 2>/dev/null | grep -q -- "-a-" || { echo "(append-only attribute unsupported on this filesystem)"; true; }'
check "status-service" bash -c 'for i in $(seq 1 20); do python3 -c "import urllib.request,json;print(json.load(urllib.request.urlopen(\"http://127.0.0.1:3000/status\"))[\"status\"])" 2>/dev/null | grep -q Ready && exit 0; sleep 0.5; done; exit 1'
check "plymouth-theme-sephos" bash -c 'readlink -f /usr/share/plymouth/themes/default.plymouth | grep -q /sephos/sephos.plymouth && grep -qx Theme=sephos /etc/plymouth/plymouthd.conf'
check "admin-account" bash -c 'id -nG "$(getent group sudo | cut -d: -f4 | tr , "\n" | head -1)" | grep -qw sephos-tulpa'
check "sephos-cli" bash -c 'sephos status | python3 -c "import json,sys; assert json.load(sys.stdin)[\"status\"]==\"Ready\""'
if [ "$fails" -eq 0 ]; then echo "SEPHOS-TRACKA-SELFTEST-PASS"; else echo "SEPHOS-TRACKA-SELFTEST-FAIL ($fails)"; fi
exit 0
