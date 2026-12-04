#!/usr/bin/env bash
# Build the SephOS Track A live/installer ISO: Ubuntu 24.04 LTS base (Linux LTS kernel),
# systemd, the SephOS service plane and the real Tulpa toolchain behind the sephos-tulpa broker.
#
#   sudo TULPA_BIN_SRC=/path/to/tulpa tools/tracka/build-image.sh [--profile vm|hw] [--desktop] [out.iso]
#
# Profiles: vm = linux-image-virtual (small; VirtualBox/QEMU), hw = linux-image-generic + firmware.
# --desktop adds the Xfce desktop + LightDM (large download). Requires: debootstrap,
# squashfs-tools, grub-pc-bin, grub-efi-amd64-bin, xorriso, mtools, and root.
# SEPHOS_DEV_PASSWORD, if set, creates a 'sephos' admin user for SSH/console testing only.
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
profile=vm; desktop=0; out=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile) profile="$2"; shift 2 ;;
    --desktop) desktop=1; shift ;;
    *) out="$1"; shift ;;
  esac
done
out="${out:-$here/build/tracka/sephos-tracka-$profile.iso}"
work="${SEPHOS_WORK:-$here/build/tracka/work-$profile}"
mirror="${SEPHOS_MIRROR:-http://archive.ubuntu.com/ubuntu}"
suite=noble
[[ $EUID -eq 0 ]] || { echo "run as root" >&2; exit 77; }
: "${TULPA_BIN_SRC:?set TULPA_BIN_SRC to a Tulpa >= 3.6 binary built for x86_64 Linux}"
"$TULPA_BIN_SRC" -V | grep -q '^tulpa 3\.' || { echo "$TULPA_BIN_SRC is not Tulpa 3.x" >&2; exit 1; }

echo ">> building sephos-tulpa"
(cd "$here" && cargo build --release -p sephos-tulpa)
broker="$here/target/release/sephos-tulpa"

root="$work/rootfs"
if [[ ! -x "$root/usr/bin/apt-get" ]]; then
  echo ">> debootstrap $suite"
  mkdir -p "$work"
  debootstrap --variant=minbase --components=main,universe \
    --include=systemd-sysv,udev,dbus,ca-certificates,python3,python3-requests,python3-typer,sudo,openssh-server,iproute2,kmod,less,nano,e2fsprogs,acl,gpiod,i2c-tools \
    "$suite" "$root" "$mirror"
fi

mounts=(proc sys dev dev/pts)
cleanup() { for m in $(printf '%s\n' "${mounts[@]}" | tac); do umount -l "$root/$m" 2>/dev/null || true; done; }
trap cleanup EXIT
mount -t proc proc "$root/proc"; mount -t sysfs sys "$root/sys"
mount --bind /dev "$root/dev"; mount --bind /dev/pts "$root/dev/pts"
cp /etc/resolv.conf "$root/etc/resolv.conf"
cat > "$root/etc/apt/sources.list" <<SRC
deb $mirror $suite main universe
deb $mirror $suite-updates main universe
deb $mirror $suite-security main universe
SRC

kpkgs="linux-image-virtual"
[[ "$profile" == hw ]] && kpkgs="linux-image-generic linux-firmware intel-microcode amd64-microcode"
extra="casper initramfs-tools libpam-systemd polkitd systemd-resolved network-manager"
[[ $desktop -eq 1 ]] && extra="$extra xubuntu-core lightdm"
echo ">> installing kernel and base packages ($profile)"
chroot "$root" /usr/bin/env DEBIAN_FRONTEND=noninteractive bash -c \
  "apt-get update -q && apt-get install -y -q --no-install-recommends $kpkgs $extra && apt-get clean"

echo ">> installing SephOS layer"
cp -a "$here/os/track-a/overlay/." "$root/"
install -D -m 0755 "$broker" "$root/usr/lib/sephos/bin/sephos-tulpa"
ln -sf /usr/lib/sephos/bin/sephos-tulpa "$root/usr/bin/sephos-tulpa"
install -d "$root/usr/lib/sephos/shims"
ln -sf /usr/lib/sephos/bin/sephos-tulpa "$root/usr/lib/sephos/shims/tulpa"
install -D -m 0755 "$TULPA_BIN_SRC" "$root/usr/lib/sephos/tulpa/bin/tulpa"
rm -rf "$root/usr/lib/sephos/python/sephos"
install -d "$root/usr/lib/sephos/python"
cp -a "$here/src/python" "$root/usr/lib/sephos/python/sephos"
find "$root/usr/lib/sephos/python" -name __pycache__ -prune -exec rm -rf {} +
cat > "$root/usr/bin/sephos" <<'SH'
#!/bin/sh
PYTHONPATH=/usr/lib/sephos/python exec python3 -m sephos.core.SephOS "$@"
SH
chmod 0755 "$root/usr/bin/sephos"
install -d "$root/usr/share/doc/sephos"
cp "$here"/docs/*.md "$root/usr/share/doc/sephos/"
{
  echo "SEPHOS_TRACK=A"
  echo "SEPHOS_PROFILE=$profile"
  echo "SEPHOS_COMMIT=$(git -C "$here" rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "TULPA_VERSION=$("$TULPA_BIN_SRC" -V | awk '{print $2}')"
  echo "BUILT=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > "$root/etc/sephos/release"
echo sephos > "$root/etc/hostname"
: > "$root/etc/machine-id"
chroot "$root" bash -c '
  set -e
  systemd-sysusers
  systemctl enable sephos-services.target sephos-interlockd.service sephos-status.service sephos-tulpa-launcher.service sephos-selftest.service NetworkManager.service ssh.service
  if [ -n "'"${SEPHOS_DEV_PASSWORD:-}"'" ]; then
    id sephos >/dev/null 2>&1 || useradd -m -s /bin/bash -G sudo,sephos-tulpa,sephos-hw sephos
    echo "sephos:'"${SEPHOS_DEV_PASSWORD:-}"'" | chpasswd
  fi
  update-initramfs -u -k all
'

echo ">> squashfs + ISO"
iso="$work/iso"
rm -rf "$iso"; mkdir -p "$iso/casper" "$iso/boot/grub"
cp "$root"/boot/vmlinuz-* "$iso/casper/vmlinuz"
cp "$root"/boot/initrd.img-* "$iso/casper/initrd"
cleanup; trap - EXIT
rm -f "$root/etc/resolv.conf"
mksquashfs "$root" "$iso/casper/filesystem.squashfs" -noappend -comp xz -e boot -wildcards -e 'var/cache/apt/archives/*.deb' >/dev/null
du -sx --block-size=1 "$root" | cut -f1 > "$iso/casper/filesystem.size"
# SEPHOS_SELFTEST_DEFAULT=1 makes the self-test entry the default (headless VM verification)
cat > "$iso/boot/grub/grub.cfg" <<CFG
set timeout=3
set default=${SEPHOS_SELFTEST_DEFAULT:-0}
serial --unit=0 --speed=115200
terminal_input console serial
terminal_output console serial
menuentry "SephOS Track A (live)" {
    linux /casper/vmlinuz boot=casper username=sephos-live hostname=sephos console=tty0 console=ttyS0,115200
    initrd /casper/initrd
}
menuentry "SephOS Track A (live, boot self-test)" {
    linux /casper/vmlinuz boot=casper username=sephos-live hostname=sephos console=tty0 console=ttyS0,115200 sephos.selftest=1
    initrd /casper/initrd
}
CFG
mkdir -p "$(dirname "$out")"
grub-mkrescue -o "$out" "$iso" -- -volid SEPHOS_TRACKA >/dev/null 2>&1
sha256sum "$out" | tee "$out.sha256"
